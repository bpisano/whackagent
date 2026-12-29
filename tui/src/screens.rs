//! Screens: assemble components and map keys to messages. No style here.

mod board;
mod conversation;
mod help;
mod import_project;
mod inbox;
mod move_tasks;
mod project_details;
mod prompt;
mod search;
mod workspace_timeline;

pub use board::Board;
pub use conversation::Conversation;
pub use help::Help;
pub use import_project::ImportProject;
pub use inbox::{Inbox, PanelKey};
pub use move_tasks::MoveTasks;
pub use project_details::ProjectDetails;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Margin, Position, Rect, Size},
    widgets::{StatefulWidget, Widget},
};

use crate::{
    app::{App, Focus, Mode, Msg},
    components::{PlacedLink, Scroll, TabScroll},
    theme::spacing,
};

/// What the screens keep from one frame to the next: where each list is scrolled, and the links
/// of the last frame for the terminal to print again as hyperlinks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenState {
    /// Links placed on the last frame: empty them before drawing the next.
    pub links: Vec<PlacedLink>,
    tabs: TabScroll,
    tasks: Scroll,
    sessions: Scroll,
    panel: Scroll,
    import: Scroll,
}

/// The screen the app's mode asks for.
///
/// Drawn as a [`StatefulWidget`] over a [`ScreenState`] kept between frames.
#[derive(Debug, Clone, Copy)]
pub struct ActiveScreen<'a> {
    app: &'a App,
    terminal: Option<&'a vt100::Screen>,
}

impl<'a> ActiveScreen<'a> {
    /// The screen for `app` as it is now.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self {
            app,
            terminal: None,
        }
    }

    /// Draws the conversation from `terminal`, its `claude attach` screen.
    #[must_use]
    pub const fn with_terminal(self, terminal: &'a vt100::Screen) -> Self {
        Self {
            terminal: Some(terminal),
            ..self
        }
    }

    /// Where the conversation's terminal goes in a window of `window`.
    #[must_use]
    pub fn conversation_area(&self, window: Rect) -> Rect {
        Conversation::new(self.app, None).terminal_area(screen_area(window))
    }

    /// The conversation's terminal size in a window of `window`: never under one cell, which
    /// a terminal can't have.
    #[must_use]
    pub fn conversation_size(&self, window: Size) -> Size {
        let area = self.conversation_area(Rect::from((Position::ORIGIN, window)));
        Size::new(area.width.max(1), area.height.max(1))
    }

    /// The message `key` asks for on this screen. `^C` quits from anywhere, a conversation,
    /// a field or a confirm included. A search open takes the keys it needs first.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(Msg::Quit);
        }
        if let search::SearchKey::Taken(msg) = search::on_key(self.app, key) {
            return msg;
        }
        match self.app.mode() {
            Mode::Conversation => Conversation::new(self.app, self.terminal).on_key(key),
            Mode::Board if self.app.field().is_some() => Board::on_field_key(key),
            Mode::Board => match self.app.focus() {
                Focus::Board => Board::new(self.app).on_key(key),
                Focus::Sessions => match Inbox::new(self.app).on_key(key) {
                    PanelKey::Taken(msg) => msg,
                    PanelKey::Passed => Board::new(self.app).on_key(key),
                },
                Focus::Projects => Board::new(self.app).on_tabs_key(key),
            },
            Mode::Import => ImportProject::new(self.app).on_key(key),
            Mode::Help => Help.on_key(key),
            Mode::ProjectDetails => ProjectDetails::new(self.app).on_key(key),
            Mode::MoveTasks => MoveTasks::new(self.app).on_key(key),
        }
    }
}

impl StatefulWidget for ActiveScreen<'_> {
    type State = ScreenState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let area = screen_area(area);
        if self.app.mode() == Mode::Conversation {
            Conversation::new(self.app, self.terminal).render(area, buf, &mut state.panel);
            state.links.clear();
            return;
        }
        if self.app.mode() == Mode::Import {
            ImportProject::new(self.app).render(area, buf, &mut state.import);
            state.links.clear();
            return;
        }
        Board::new(self.app).render(area, buf, state);
        match self.app.mode() {
            Mode::Board | Mode::Conversation | Mode::Import => {}
            Mode::Help => {
                Help.render(above_toolbar(area), buf);
                state.links.clear();
            }
            Mode::ProjectDetails => {
                ProjectDetails::new(self.app).render(above_toolbar(area), buf);
                state.links.clear();
            }
            Mode::MoveTasks => {
                MoveTasks::new(self.app).render(above_toolbar(area), buf);
                state.links.clear();
            }
        }
    }
}

/// `area` but its last row, where the board's toolbar stays in sight.
fn above_toolbar(area: Rect) -> Rect {
    let [above, _] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    above
}

/// The window inside its margin.
fn screen_area(window: Rect) -> Rect {
    window.inner(Margin::new(spacing::SCREEN_MARGIN, spacing::SCREEN_MARGIN))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Flow, PanelRow, Side, update},
        components::{Link, Panel},
        domain::{
            Backend, PrState, Project, PullRequest, SessionId, SessionTarget, Task, TaskId, TaskKey, TaskState,
            WorkspaceId, Workspaces,
        },
    };
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn control_c_quits_from_the_legend() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Quit));
    }

    #[test]
    fn the_legend_hides_the_board_links() -> anyhow::Result<()> {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        let mut terminal = Terminal::new(TestBackend::new(80, 24))?;
        let mut state = ScreenState {
            links: vec![Link::new("#195", "u195").placed_at(Position::new(0, 0))],
            ..ScreenState::default()
        };
        terminal.draw(|frame| {
            frame.render_stateful_widget(ActiveScreen::new(&app), frame.area(), &mut state);
        })?;
        assert_eq!(state.links, Vec::new());
        Ok(())
    }

    #[test]
    fn the_conversation_keeps_the_screen_margin() {
        let app = App::new(Vec::new());
        assert_eq!(
            ActiveScreen::new(&app).conversation_area(Rect::new(0, 0, 120, 40)),
            Rect::new(1, 3, 118 - spacing::PANEL_GAP - Panel::width(118), 36)
        );
    }

    /// A GitHub project with task #12 to do, the inbox shown and focused.
    fn panel_focused_on_github() -> App {
        let mut project = Project::new("/repo");
        project.backend = Backend::Github;
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(12)),
            "Ajouter la connexion",
            TaskState::Todo,
        )];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        app
    }

    #[test]
    fn p_shows_the_project_details_from_the_board_and_the_tabs_not_the_panel() {
        let mut app = panel_focused_on_github();
        let p = KeyEvent::from(KeyCode::Char('p'));
        assert_eq!(ActiveScreen::new(&app).on_key(p), None);
        for focus in [Focus::Board, Focus::Projects] {
            update(&mut app, Msg::Focus(focus));
            assert_eq!(
                ActiveScreen::new(&app).on_key(p),
                Some(Msg::ShowProjectDetails)
            );
        }
        update(&mut app, Msg::ShowProjectDetails);
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Right)),
            Some(Msg::ShiftHue(Side::Right))
        );
    }

    #[test]
    fn n_in_the_inbox_starts_a_request() {
        let app = panel_focused_on_github();
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Char('n'))),
            Some(Msg::NewConversation)
        );
    }

    #[test]
    fn the_field_opened_from_the_panel_gets_every_key() {
        let mut app = panel_focused_on_github();
        let journal = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"claim","ws":"W1","task":12}"#;
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        let on_12 = PanelRow::Task("/repo".into(), TaskKey::Number(TaskId(12)));
        update(&mut app, Msg::SelectPanel(on_12));
        let press = |app: &mut App, code: KeyCode| {
            let msg = ActiveScreen::new(app).on_key(KeyEvent::from(code));
            if let Some(msg) = msg.clone() {
                update(app, msg);
            }
            msg
        };
        press(&mut app, KeyCode::Char('s'));
        "hello".chars().for_each(|letter| {
            press(&mut app, KeyCode::Char(letter));
        });
        assert_eq!(
            app.field().map(|field| field.input().value().to_owned()),
            Some("hello".to_owned())
        );
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Enter)),
            Some(Msg::SubmitField)
        );
    }

    /// A GitHub project `root` with task #7 in `state`, held by the workspace `ws`, and the
    /// journal lines telling it.
    fn holding_7(root: &str, ws: &str, state: TaskState) -> (Project, String) {
        let mut project = Project::new(root);
        project.backend = Backend::Github;
        project.tasks = vec![Task::new(TaskKey::Number(TaskId(7)), "Add login", state)];
        let journal = format!(
            "{{\"event\":\"launch\",\"ws\":\"{ws}\",\"project\":\"{root}\"}}\n\
             {{\"event\":\"claim\",\"ws\":\"{ws}\",\"task\":7}}\n"
        );
        (project, journal)
    }

    /// `/a` open with its #7 to do in W1, `/b` with its #7 to test in W2, the inbox focused.
    fn two_sevens() -> App {
        let (a, in_a) = holding_7("/a", "W1", TaskState::Todo);
        let (b, in_b) = holding_7("/b", "W2", TaskState::ToTest);
        let mut app = App::new(vec![a, b]);
        update(&mut app, Msg::Workspaces(Workspaces::fold(&(in_a + &in_b))));
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        app
    }

    fn seven_of(root: &str) -> (std::path::PathBuf, TaskKey) {
        (root.into(), TaskKey::Number(TaskId(7)))
    }

    fn on_seven_of(root: &str) -> Msg {
        let (root, key) = seven_of(root);
        Msg::SelectPanel(PanelRow::Task(root, key))
    }

    fn asked(app: &App, code: KeyCode) -> Option<Msg> {
        ActiveScreen::new(app).on_key(KeyEvent::from(code))
    }

    /// The bottom line of the screen of `app`.
    fn hint_bar(app: &App) -> anyhow::Result<String> {
        let mut terminal = Terminal::new(TestBackend::new(160, 20))?;
        terminal.draw(|frame| {
            let area = frame.area();
            frame.render_stateful_widget(ActiveScreen::new(app), area, &mut ScreenState::default());
        })?;
        let buffer = terminal.backend().buffer();
        let line = |y: u16| -> String { (0..160).map(|x| buffer[(x, y)].symbol()).collect() };
        Ok((0..20).rev().map(line).find(|line| !line.trim().is_empty()).unwrap_or_default())
    }

    #[test]
    fn tab_in_the_inbox_runs_the_step_of_its_cursor_in_its_own_project() -> anyhow::Result<()> {
        let mut app = two_sevens();
        update(&mut app, on_seven_of("/b"));
        assert!(hint_bar(&app)?.contains("close"), "{}", hint_bar(&app)?);
        let msg = asked(&app, KeyCode::Tab).ok_or_else(|| anyhow::anyhow!("no step"))?;
        let Flow::Act(request) = update(&mut app, msg) else {
            panic!("a step starts");
        };
        assert_eq!(request.root, std::path::Path::new("/b"));
        let states = app.projects().iter().map(|project| project.tasks[0].is_in_progress());
        assert_eq!(states.collect::<Vec<_>>(), [false, true]);
        Ok(())
    }

    #[test]
    fn on_a_workspace_of_the_inbox_the_task_keys_do_nothing() -> anyhow::Result<()> {
        let mut app = two_sevens();
        update(&mut app, Msg::SelectPanel(row("W2")));
        for key in [KeyCode::Tab, KeyCode::Char('s'), KeyCode::Char('o'), KeyCode::Char('R')] {
            assert_eq!(asked(&app, key), None, "{key}");
        }
        let hints = hint_bar(&app)?;
        assert!(hints.contains("archiver"), "{hints}");
        assert!(!hints.contains("annuler") && !hints.contains("sprint"), "{hints}");
        for key in [KeyCode::Char('n'), KeyCode::Char('?'), KeyCode::Char('/'), KeyCode::Char('q')] {
            assert!(asked(&app, key).is_some(), "{key}");
        }
        Ok(())
    }

    #[test]
    fn the_inbox_offers_to_cancel_a_task_and_picked_ones() -> anyhow::Result<()> {
        let mut app = two_sevens();
        update(&mut app, on_seven_of("/b"));
        assert!(hint_bar(&app)?.contains("x annuler"), "{}", hint_bar(&app)?);
        let (root, key) = seven_of("/b");
        update(&mut app, Msg::ToggleTaskSelection(root, key));
        update(&mut app, Msg::SelectPanel(row("W1")));
        assert!(hint_bar(&app)?.contains("x annuler"), "{}", hint_bar(&app)?);
        Ok(())
    }

    #[test]
    fn tasks_picked_in_two_projects_neither_move_nor_start() {
        let mut app = two_sevens();
        for root in ["/a", "/b"] {
            let (root, key) = seven_of(root);
            update(&mut app, Msg::ToggleTaskSelection(root, key));
        }
        for key in [KeyCode::Char('m'), KeyCode::Tab, KeyCode::Char('s')] {
            let msg = asked(&app, key);
            assert_eq!(msg.map(|msg| update(&mut app, msg)), Some(Flow::Continue));
            assert_eq!(app.notice(), Some("sélection : un seul projet à la fois"));
            assert_eq!((app.mode(), app.move_dialog()), (Mode::Board, None));
        }
        let (root, key) = seven_of("/a");
        update(&mut app, Msg::ToggleTaskSelection(root, key));
        assert_eq!(app.notice(), None);
    }

    #[test]
    fn a_merge_asked_from_the_inbox_merges_in_its_own_project() {
        let mut app = two_sevens();
        let mut projects = app.projects().to_vec();
        projects[1].tasks[0].state = TaskState::ToClose;
        projects[1].tasks[0].pr = Some(PullRequest {
            number: 57,
            state: PrState::Open,
            url: String::new(),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        });
        update(&mut app, Msg::Projects(projects));
        update(&mut app, on_seven_of("/b"));
        let msg = asked(&app, KeyCode::Tab);
        assert_eq!(msg.map(|msg| update(&mut app, msg)), Some(Flow::Continue));
        let Flow::Act(request) = update(&mut app, Msg::SubmitField) else {
            panic!("the merge runs");
        };
        assert_eq!(request.root, std::path::Path::new("/b"));
    }

    #[test]
    fn enter_in_the_inbox_without_a_session_opens_the_task_or_says_so() {
        let mut app = two_sevens();
        let mut projects = app.projects().to_vec();
        let start = SessionTarget::Start {
            cwd: "/b".into(),
            prompt: None,
        };
        projects[1].tasks[0].target = Some(start.clone());
        update(&mut app, Msg::Projects(projects));
        update(&mut app, Msg::SelectPanel(row("W2")));
        let msg = asked(&app, KeyCode::Enter);
        msg.map(|msg| update(&mut app, msg));
        assert_eq!(app.notice(), Some("Aucune session connue"));
        update(&mut app, on_seven_of("/b"));
        let msg = asked(&app, KeyCode::Enter);
        assert_eq!(msg.map(|msg| update(&mut app, msg)), Some(Flow::Open(start)));
        assert_eq!(app.mode(), Mode::Conversation);
        let shown = app.conversation().map(|(project, _)| project.name().to_owned());
        assert_eq!(shown.as_deref(), Some("b"));
    }

    /// Workspaces `W1`, `W2` and `W3` of one project, the newest first in the panel, on a
    /// terminal `width` columns wide.
    fn three_workspaces(width: u16) -> App {
        let journal = [1, 2, 3].map(|number| {
            format!(
                "{{\"event\":\"launch\",\"ws\":\"W{number}\",\"command\":\"/wa-code\",\"project\":\"/repo\"}}"
            )
        });
        let mut app = App::new(vec![Project::new("/repo")]);
        update(
            &mut app,
            Msg::Workspaces(Workspaces::fold(&journal.join("\n"))),
        );
        update(&mut app, Msg::Resize(width));
        app
    }

    fn row(ws: &str) -> PanelRow {
        PanelRow::Workspace(WorkspaceId(ws.to_owned()))
    }

    /// Presses `0` in `app` and applies what it asks.
    fn press_zero(app: &mut App) -> Option<Msg> {
        let msg = ActiveScreen::new(app).on_key(KeyEvent::from(KeyCode::Char('0')));
        if let Some(msg) = msg.clone() {
            update(app, msg);
        }
        msg
    }

    fn assert_on_top_workspace(app: &App) {
        assert_eq!(app.focus(), Focus::Sessions);
        assert_eq!(app.panel_cursor(), Some(&row("W3")));
    }

    #[test]
    fn zero_on_the_board_focuses_the_top_workspace() {
        let mut app = three_workspaces(spacing::PANEL_MIN_SCREEN_WIDTH);
        press_zero(&mut app);
        assert_on_top_workspace(&app);
    }

    #[test]
    fn zero_on_the_project_tabs_focuses_the_top_workspace() {
        let mut app = three_workspaces(spacing::PANEL_MIN_SCREEN_WIDTH);
        update(&mut app, Msg::Focus(Focus::Projects));
        press_zero(&mut app);
        assert_on_top_workspace(&app);
    }

    #[test]
    fn zero_in_the_panel_puts_the_cursor_back_on_top() {
        let mut app = three_workspaces(spacing::PANEL_MIN_SCREEN_WIDTH);
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::SelectPanel(row("W1")));
        press_zero(&mut app);
        assert_on_top_workspace(&app);
    }

    #[test]
    fn zero_does_nothing_while_the_panel_hides() {
        let mut app = three_workspaces(spacing::PANEL_MIN_SCREEN_WIDTH - 1);
        assert_eq!(press_zero(&mut app), None);
        assert_eq!(app.focus(), Focus::Board);
        assert_eq!(app.panel_cursor(), None);
    }

    #[test]
    fn zero_does_nothing_without_a_workspace() {
        let mut app = App::new(vec![Project::new("/repo")]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        assert_eq!(press_zero(&mut app), None);
        assert_eq!(app.focus(), Focus::Board);
        assert_eq!(app.panel_cursor(), None);
    }

    #[test]
    fn a_window_too_short_still_gives_the_conversation_a_row() {
        let app = App::new(Vec::new());
        assert_eq!(
            ActiveScreen::new(&app).conversation_size(Size::new(120, 0)),
            Size::new(1, 1)
        );
    }

    #[test]
    fn up_on_the_first_task_focuses_the_tabs_where_right_opens_the_next_project() {
        let mut first = Project::new("/repo/whackagent");
        first.tasks = vec![Task::new(
            TaskKey::Number(TaskId(42)),
            "Add workspaces",
            TaskState::Todo,
        )];
        let mut app = App::new(vec![first, Project::new("/repo/weathr")]);
        update(
            &mut app,
            Msg::Select(crate::app::BoardRow::Task(TaskKey::Number(TaskId(42)))),
        );
        let press = |app: &mut App, code: KeyCode| {
            let msg = ActiveScreen::new(app).on_key(KeyEvent::from(code));
            if let Some(msg) = msg.clone() {
                update(app, msg);
            }
            msg
        };
        assert_eq!(press(&mut app, KeyCode::Up), Some(Msg::Focus(Focus::Projects)));
        assert_eq!(app.focus(), Focus::Projects);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.open(), Some(1));
        assert_eq!(press(&mut app, KeyCode::Down), Some(Msg::Focus(Focus::Board)));
    }

    #[test]
    fn control_c_quits_from_the_merge_confirm() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task {
            pr: Some(crate::domain::PullRequest {
                number: 57,
                state: crate::domain::PrState::Open,
                url: String::new(),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..Task::new(TaskKey::Number(TaskId(41)), "Merge me", TaskState::ToClose)
        }];
        let mut app = App::new(vec![project]);
        let step = crate::domain::NextStep::of(&app.projects()[0].tasks);
        let Some(step) = step.filter(|step| !step.merges().is_empty()) else {
            panic!("#41 to close has its PR merged");
        };
        update(&mut app, Msg::OpenField(crate::app::Purpose::Next(step)));
        assert!(app.field().is_some(), "the merge confirm shows");
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Quit));
    }

    #[test]
    fn control_c_quits_from_the_conversation() {
        let mut project = Project::new("/repo");
        let task_key = TaskKey::Number(TaskId(16));
        project.tasks = vec![Task {
            target: Some(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job(),
            }),
            ..Task::new(task_key.clone(), "Embed conversations", TaskState::Coding)
        }];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Open(task_key));
        assert_eq!(app.mode(), Mode::Conversation);
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Quit));
    }

    #[test]
    fn the_keys_the_panel_leaves_go_to_the_board() {
        let app = panel_focused_on_github();
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Char(')'))),
            Some(Msg::MoveTab(Side::Right))
        );
    }
}
