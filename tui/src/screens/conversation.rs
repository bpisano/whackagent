use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::Color,
    text::Span,
    widgets::{StatefulWidget, Widget},
};
use tui_term::widget::PseudoTerminal;

mod below;
mod task_line;

use below::Below;
use task_line::{Marks, TaskLine};

use super::{
    board::{
        self, BROWSE_SHORTCUTS, CLEAR_SELECTION, OPEN, PICK, SEARCH_SHORTCUTS, TYPE_AGAIN,
        next_label,
    },
    prompt::Prompt,
    search,
    workspace_timeline::TimelineLine,
};
use crate::{
    app::{App, ConversationFocus, Msg, Search, Subject, TasksCursor},
    components::{Badge, Found, List, ListLine, ListMove, NavBar, Panel, Scroll, Shortcut},
    domain::{NextStep, Task, TaskKey},
    theme::{Tone, glyphs, spacing},
};

const DETACH: Shortcut = Shortcut::new(glyphs::CONTROL_Z, "quitter");
const TO_TASKS: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "tâches");
const TO_CLAUDE: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "claude");
const TO_INBOX: Shortcut = Shortcut::new("esc", "inbox");
const WALK_ENTRIES: Shortcut = Shortcut::new(glyphs::UP_DOWN, "historique");
const STARTING: &str = "démarrage de la session…";
const NEW: &str = "nouvelle conversation";
const SETUP: &str = "configuration";
const NO_TASKS: &str = "Aucune tâche";
/// Blank lines between a workspace's tasks and its timeline.
const TIMELINE_GAP: u16 = 2 * spacing::SECTION_GAP;
/// The screen a workspace is under, in its breadcrumb.
const INBOX: &str = "Inbox";

/// A conversation: the nav bar, then its `claude attach` screen, its workspace's tasks beside it
/// in a side panel, the workspace's timeline under them.
#[derive(Clone, Copy)]
pub struct Conversation<'a> {
    app: &'a App,
    terminal: Option<&'a vt100::Screen>,
}

impl<'a> Conversation<'a> {
    /// The conversation `app` shows, drawn from `terminal` once it runs.
    #[must_use]
    pub const fn new(app: &'a App, terminal: Option<&'a vt100::Screen>) -> Self {
        Self { app, terminal }
    }

    /// Where the conversation's screen goes in a window of `area`: left of its workspace's tasks.
    #[must_use]
    pub fn terminal_area(&self, area: Rect) -> Rect {
        let [_, _, body] = Self::layout(area);
        let [terminal, _] = Self::columns(body);
        terminal
    }

    /// The message `key` asks for: `ctrl+z` leaves from both sides, `shift+tab` moves the keys
    /// between Claude and the workspace's tasks, never reaching Claude. Claude gets every other
    /// key; the tasks take `esc`, which empties the selection then leaves, and `↑↓` walking the
    /// tasks then the timeline. On a task, the board's `espace`, `⇥` and `↵`; on an entry, `↵`
    /// opens its conversation.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Char('z') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(Msg::Detach);
        }
        if key.code == KeyCode::BackTab {
            return self
                .app
                .shows_tasks_panel()
                .then_some(Msg::ToggleConversationFocus);
        }
        match self.app.conversation_focus() {
            ConversationFocus::Conversation => Some(Msg::Input(key)),
            ConversationFocus::Tasks => self.on_tasks_key(key),
        }
    }

    fn on_tasks_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Esc {
            return Some(
                self.app
                    .selection()
                    .map_or(Msg::Back, |_| Msg::ClearSelection),
            );
        }
        let below = Below::of(self.app);
        let cursor = self.cursor(&below)?;
        if let Some(to) = ListMove::from_key(key) {
            let tasks = TaskLine::listing(&self.app.workspace_tasks());
            // The keys walk rows, never a question's lines: how they wrap doesn't matter.
            let list = list(&tasks, &below.lines(u16::MAX));
            let moved = match to {
                ListMove::Up | ListMove::Down => list.moved(&cursor, to).or(Some(&cursor)),
                ListMove::SectionUp | ListMove::SectionDown => list.moved(&cursor, to),
            };
            return moved.cloned().map(Msg::SelectTasksCursor);
        }
        match (key.code, &cursor) {
            (KeyCode::Char(' '), TasksCursor::Task(key)) => board::pick(self.task(key)),
            (KeyCode::Tab, TasksCursor::Task(key)) => self.next_step(key).map(board::run_next),
            (KeyCode::Enter, TasksCursor::Task(key)) => Some(self.open_task(key)),
            (KeyCode::Char('x'), TasksCursor::Task(key)) => self.cancel(key),
            (KeyCode::Enter, row @ TasksCursor::Entry(_)) => {
                let entry = below.session(row)?;
                let on_screen = self
                    .app
                    .conversation_session()
                    .is_some_and(|(_, session)| session.id == entry.id);
                Some(if on_screen {
                    Msg::ToggleConversationFocus
                } else {
                    Msg::OpenSession(entry.id.clone())
                })
            }
            _ => board::shared_key(key),
        }
    }

    /// The row of the panel under the cursor, among its tasks then the entries `below` them:
    /// on the first row when its task or its timeline entry left the panel.
    fn cursor(&self, below: &Below) -> Option<TasksCursor> {
        let rows: Vec<TasksCursor> = self
            .app
            .workspace_tasks()
            .into_iter()
            .map(|task| TasksCursor::Task(task.key.clone()))
            .chain(below.rows())
            .collect();
        let cursor = self.app.tasks_cursor();
        rows.iter()
            .find(|row| Some(*row) == cursor)
            .or_else(|| rows.first())
            .cloned()
    }

    /// The rows of the panel in reading order, its tasks then the entries under them, each
    /// with whether `search` finds it.
    pub(super) fn search_rows(&self, search: &Search) -> Vec<(TasksCursor, bool)> {
        self.app
            .workspace_tasks()
            .into_iter()
            .map(|task| (TasksCursor::Task(task.key.clone()), search.finds_task(task)))
            .chain(Below::of(self.app).search_rows(search))
            .collect()
    }

    /// The row of the panel on screen under the cursor.
    pub(super) fn cursor_row(&self) -> Option<TasksCursor> {
        self.cursor(&Below::of(self.app))
    }

    /// `↵`: opens the conversation of the task `key`, or gives it the keys when it is already on
    /// screen.
    fn open_task(&self, key: &TaskKey) -> Msg {
        let on_screen = self
            .app
            .target(key)
            .is_some_and(|target| self.app.shows(&target));
        if on_screen {
            Msg::ToggleConversationFocus
        } else {
            Msg::Open(key.clone())
        }
    }

    /// `x`: cancels the tasks picked in the panel's project, else the task `key`: those that
    /// project can change.
    fn cancel(&self, key: &TaskKey) -> Option<Msg> {
        let project = self.app.open_project()?;
        let mut tasks: Vec<TaskKey> = match self.app.selection() {
            Some(selection) => selection.tasks().cloned().collect(),
            None => vec![key.clone()],
        };
        tasks.retain(|task| board::can_change(project, task));
        let root = project.root();
        (!tasks.is_empty()).then(|| {
            let tasks = tasks.into_iter().map(|task| (root.to_path_buf(), task));
            Msg::Cancel(tasks.collect())
        })
    }

    /// The task `key` of the open project: the workspace's, once its tasks took the keys.
    fn task(&self, key: &TaskKey) -> Option<&'a Task> {
        self.app
            .open_project()?
            .tasks
            .iter()
            .find(|task| task.key == *key)
    }

    /// What ⇥ runs from the task `key`, as on the board, without its merges: their confirm
    /// shows on the board only.
    fn next_step(&self, key: &TaskKey) -> Option<NextStep> {
        board::next_step(self.app, self.task(key)).and_then(NextStep::without_merges)
    }

    /// The terminal column, and the workspace's tasks at the right end.
    fn columns(body: Rect) -> [Rect; 2] {
        let [terminal, _, tasks] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_GAP),
            Constraint::Length(Panel::width(body.width)),
        ])
        .areas(body);
        [terminal, tasks]
    }

    /// The shortcuts of the side that has the keys: on a task under `cursor`, the board's keys
    /// and ⇥ labelled `next`; on an entry, the timeline's.
    fn shortcuts<'b>(
        &self,
        cursor: Option<&TasksCursor>,
        next: Option<&'b str>,
    ) -> Vec<Shortcut<'b>> {
        if !self.app.shows_tasks_panel() {
            return vec![DETACH];
        }
        if self.app.conversation_focus() == ConversationFocus::Conversation {
            return vec![TO_TASKS, DETACH];
        }
        match self.app.search() {
            Some(search) if !search.is_browsing() => return SEARCH_SHORTCUTS.to_vec(),
            Some(_) => {
                let walk = BROWSE_SHORTCUTS.into_iter();
                return walk.chain([OPEN, TYPE_AGAIN, DETACH]).collect();
            }
            None => {}
        }
        let leave = if self.app.selection().is_some() {
            CLEAR_SELECTION
        } else {
            TO_INBOX
        };
        if let Some(TasksCursor::Task(_)) = cursor {
            let next = next.map(|label| Shortcut::new(glyphs::TAB, label));
            return [
                Some(PICK),
                next,
                Some(OPEN),
                Some(TO_CLAUDE),
                Some(leave),
                Some(DETACH),
            ]
            .into_iter()
            .flatten()
            .collect();
        }
        vec![WALK_ENTRIES, OPEN, TO_CLAUDE, leave, DETACH]
    }

    /// The workspace's tasks, then its timeline under them while it has any, scrolled as one
    /// from where `scroll` was to keep `cursor` clear of the edges, marked while they have the
    /// keys. Neither, or no workspace → `Aucune tâche`.
    fn render_tasks(
        &self,
        cursor: Option<&TasksCursor>,
        area: Rect,
        buf: &mut Buffer,
        scroll: &mut Scroll,
    ) {
        let panel = Panel::untitled();
        panel.render(area, buf);
        let content = panel.inner(area);
        let tasks = TaskLine::listing(&self.app.workspace_tasks());
        let below = Below::of(self.app);
        if tasks.is_empty() && below.len() == 0 {
            Span::styled(NO_TASKS, Tone::Dim).render(content, buf);
            return;
        }
        let below_lines = below.lines(content.width);
        let list = list(&tasks, &below_lines);
        let gap = timeline_gap(&tasks);
        let mut page = list.page(content);
        let mut rows = page.area.rows();
        let on_tasks = self.app.conversation_focus() == ConversationFocus::Tasks;
        let marks = Marks {
            cursor: match cursor {
                Some(TasksCursor::Task(key)) if on_tasks => Some(key),
                _ => None,
            },
            selection: self.app.selection(),
        };
        for (line, row) in tasks.into_iter().zip(&mut rows) {
            line.render(row, self.app.frame(), marks, &mut page);
        }
        let marked = match cursor {
            Some(TasksCursor::Entry(id)) if on_tasks => Some(*id),
            _ => None,
        };
        let below_gap = rows.skip(usize::from(gap));
        for (line, row) in below_lines.into_iter().zip(below_gap) {
            line.render(row, marked, &mut page);
        }
        list.viewport(page, Vec::new(), cursor)
            .show(content, buf, scroll);
        if let Some(search) = self.app.search().filter(|search| !search.query().is_empty()) {
            Found::new(search.query()).render(content, buf);
        }
    }

    fn layout(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(area)
    }
}

impl StatefulWidget for Conversation<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        let [nav, _, body] = Self::layout(area);
        let conversation = self.app.conversation();
        let title = conversation.map_or("", |(project, _)| project.name());
        let hue = conversation.map_or(Color::Reset, |(project, _)| self.app.hue(project).color());
        let subtitle = conversation.map(|(_, subject)| match subject {
            Subject::Task(task) => format!("{} {}", task.key, task.title),
            Subject::Session(session) => session.title.clone(),
            Subject::New => NEW.to_owned(),
            Subject::Setup => SETUP.to_owned(),
        });
        let cursor = self.cursor_row();
        let next = match &cursor {
            Some(TasksCursor::Task(key)) => self.next_step(key).map(|step| next_label(&step)),
            _ => None,
        };
        let shortcuts = self.shortcuts(cursor.as_ref(), next.as_deref());
        let workspace = self.app.workspace_view();
        let mut nav_bar = match &workspace {
            Some(view) => NavBar::in_project(&view.title, self.app.hue(view.project).color())
                .under(INBOX),
            None => NavBar::in_project(title, hue),
        }
        .with_shortcuts(&shortcuts);
        if let Some(subtitle) = subtitle.as_ref().filter(|_| workspace.is_none()) {
            nav_bar = nav_bar.with_subtitle(subtitle);
        }
        let failure = self
            .app
            .attach_failed()
            .map(|code| format!("claude attach s'est arrêté (code {code})"));
        if let Some(failure) = failure.as_deref().or_else(|| self.app.notice()) {
            nav_bar = nav_bar.with_notice(Badge::new(failure, Tone::Danger));
        } else if self.app.is_starting() {
            nav_bar = nav_bar.with_notice(Badge::new(STARTING, Tone::Dim));
        }
        nav_bar.render(nav, buf);
        let [terminal_area, tasks_area] = Self::columns(body);
        if let Some(terminal) = self.terminal {
            PseudoTerminal::new(terminal).render(terminal_area, buf);
        }
        // The panel's own toolbar: the terminal keeps its size while a search shows.
        let prompt = self.app.search().map(|search| Prompt::Search {
            search,
            found: search::found(self.app, search),
        });
        let [tasks_area, bar] = match &prompt {
            Some(_) => Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(tasks_area),
            None => [tasks_area, Rect::default()],
        };
        self.render_tasks(cursor.as_ref(), tasks_area, buf, scroll);
        if let Some(prompt) = &prompt {
            prompt.render(bar, buf);
        }
    }
}

/// Blank lines above the entries: none while there is no task to part them from.
const fn timeline_gap(tasks: &[TaskLine]) -> u16 {
    if tasks.is_empty() { 0 } else { TIMELINE_GAP }
}

/// The panel line by line: its `tasks`, then the entries `below` them under a gap while it has
/// any. Its sections: the tasks, then each entry.
fn list(tasks: &[TaskLine], below: &[TimelineLine]) -> List<TasksCursor> {
    let above = timeline_gap(tasks);
    let tasks = tasks.iter().map(|line| match line {
        TaskLine::Task(task) => ListLine::Row(TasksCursor::Task(task.key.clone())),
        TaskLine::Step(..) => ListLine::Text,
    });
    let gap = (0..above)
        .filter(|_| !below.is_empty())
        .map(|_| ListLine::Blank);
    let below = below.iter().map(below::list_line);
    List::new(tasks.chain(gap).chain(below).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    use crate::{
        actions::Action,
        app::{Flow, Focus, Mode, ReleaseMsg, update},
        components::snapshot,
        domain::{
            AskedQuestion, AutopilotProgress, Backend, EntryId, Plan, PlanStep, PrState, Project,
            PullRequest, Selection, Session, SessionId, SessionTarget, Task, TaskId, TaskKey,
            TaskState, Workspaces,
        },
        theme::styles,
    };
    use ratatui::{
        Terminal,
        backend::TestBackend,
        layout::Size,
        style::{Modifier, Style},
    };

    fn in_conversation() -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![Task {
            target: Some(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job(),
            }),
            ..Task::new(
                TaskKey::Number(TaskId(16)),
                "Embed conversations",
                TaskState::Coding,
            )
        }];
        let mut app = App::new(vec![project]);
        if let Flow::Open(target) = update(&mut app, Msg::Open(TaskKey::Number(TaskId(16)))) {
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: SessionId("110c2922".to_owned()).job(),
                },
            );
        }
        app
    }

    #[test]
    fn a_conversation_says_it_starts_until_its_job_runs() -> anyhow::Result<()> {
        let mut app = App::new(in_conversation().projects().to_vec());
        update(&mut app, Msg::Open(TaskKey::Number(TaskId(16))));
        let mut terminal = Terminal::new(TestBackend::new(90, 3))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn shows_the_conversation_under_the_nav_bar() -> anyhow::Result<()> {
        let app = in_conversation();
        assert_eq!(app.mode(), Mode::Conversation);
        let mut parser = vt100::Parser::new(3, 50, 0);
        parser.process(b"> Bonjour\r\n  Que veux-tu faire ?");
        let mut terminal = Terminal::new(TestBackend::new(50, 5))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, Some(parser.screen())),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn dim_text_draws_dim_like_claudes_placeholder() -> anyhow::Result<()> {
        let app = in_conversation();
        let mut parser = vt100::Parser::new(1, 50, 0);
        parser.process(b"> \x1b[2mTry \"fix lint errors\"\x1b[0m");
        let mut terminal = Terminal::new(TestBackend::new(50, 3))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, Some(parser.screen())),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        let buffer = terminal.backend().buffer();
        assert!(!buffer[(0, 2)].modifier.contains(Modifier::DIM));
        assert!(buffer[(2, 2)].modifier.contains(Modifier::DIM));
        Ok(())
    }

    #[test]
    fn a_failed_attach_says_so_over_its_last_output() -> anyhow::Result<()> {
        let mut app = in_conversation();
        update(&mut app, Msg::AttachFailed(1));
        let mut parser = vt100::Parser::new(2, 80, 0);
        parser.process(b"No session matching 'deadbeef'.");
        let mut terminal = Terminal::new(TestBackend::new(80, 4))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, Some(parser.screen())),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn the_terminal_fills_the_window_under_the_nav_bar_beside_the_panel() {
        let app = in_conversation();
        assert_eq!(
            Conversation::new(&app, None).terminal_area(Rect::new(0, 0, 120, 40)),
            Rect::new(0, 2, 120 - spacing::PANEL_GAP - Panel::width(120), 38)
        );
    }

    #[test]
    fn control_z_leaves_the_conversation() {
        let app = in_conversation();
        let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
        assert_eq!(Conversation::new(&app, None).on_key(key), Some(Msg::Detach));
    }

    #[test]
    fn a_newer_release_shows_no_offer_and_u_goes_to_the_conversation() -> anyhow::Result<()> {
        let mut app = in_conversation();
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Found("v1.1.0".to_owned())),
        );
        let key = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE);
        assert_eq!(
            Conversation::new(&app, None).on_key(key),
            Some(Msg::Input(key))
        );
        let mut terminal = Terminal::new(TestBackend::new(90, 1))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        let nav: String = (0..90)
            .map(|x| terminal.backend().buffer()[(x, 0)].symbol().to_owned())
            .collect();
        assert!(!nav.contains("disponible"));
        Ok(())
    }

    /// A running session `id` titled `title`, its background job attached.
    fn session(id: &str, title: &str) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            title: title.to_owned(),
            job: Some(SessionId(id.to_owned()).job()),
            ..Session::sample()
        }
    }

    /// The conversation of `session` in `project` open, on a terminal wide enough for a panel.
    fn open_session(project: Project, session: &str) -> App {
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::OpenSession(SessionId(session.to_owned())));
        app
    }

    /// The conversation of `session` in `project` open, its workspace W1 holding `tasks`.
    fn open_workspace(project: Project, session: &str, tasks: &[u32]) -> App {
        let journal = holding(&project, session, tasks);
        let mut app = open_session(project, session);
        update(&mut app, journal);
        app
    }

    /// The journal of the workspace W1 of `project`, its job run by `session`, holding `tasks`.
    fn holding(project: &Project, session: &str, tasks: &[u32]) -> Msg {
        let root = project.root().display().to_string();
        let claims = tasks.iter().map(|number| {
            format!(r#"{{"event":"claim","ws":"W1","task":{number},"from":"todo","to":"coding"}}"#)
        });
        let journal: Vec<String> = [
            format!(
                r#"{{"event":"launch","ws":"W1","kind":"Code","command":"/wa-autopilot","project":"{root}"}}"#
            ),
            format!(
                r#"{{"event":"job","ws":"W1","job":"{}"}}"#,
                SessionId(session.to_owned()).job().as_str()
            ),
        ]
        .into_iter()
        .chain(claims)
        .collect();
        Msg::Workspaces(Workspaces::fold(&journal.join("\n")))
    }

    /// An autopilot coding #12 along its plan, #13 delivered, its workspace open.
    fn autopilot_workspace() -> App {
        let step = |title: &str, done: bool| PlanStep {
            title: title.to_owned(),
            done,
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task {
                plan: Some(Plan {
                    steps: vec![step("Session data", true), step("Inbox panel", false)],
                    current: Some(1),
                }),
                ..Task::new(
                    TaskKey::Number(TaskId(12)),
                    "Add TUI inbox",
                    TaskState::Coding,
                )
            },
            Task::new(
                TaskKey::Number(TaskId(13)),
                "Link sessions",
                TaskState::ToTest,
            ),
        ];
        project.sessions = vec![Session {
            autopilot: Some(AutopilotProgress {
                done: 0,
                total: 2,
                since: UNIX_EPOCH,
            }),
            ..session("p", "Coder Context diet")
        }];
        open_workspace(project, "p", &[12, 13])
    }

    /// A request in no workspace, its conversation open.
    fn request_conversation() -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = vec![session("r", "Màj dépendances npm")];
        open_session(project, "r")
    }

    fn press(app: &mut App, key: KeyEvent) -> Option<Msg> {
        let msg = Conversation::new(app, None).on_key(key);
        if let Some(msg) = msg.clone() {
            update(app, msg);
        }
        msg
    }

    const SHIFT_TAB: KeyEvent = KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);
    const ESC: KeyEvent = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    const CONTROL_Z: KeyEvent = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);

    fn draw_panel(app: &App) -> anyhow::Result<TestBackend> {
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut parser = vt100::Parser::new(2, width, 0);
        parser.process(b"> Merge #139 on main\r\n  Done.");
        let mut terminal = Terminal::new(TestBackend::new(width, 8))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(app, Some(parser.screen())),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        Ok(terminal.backend().clone())
    }

    #[test]
    fn an_autopilot_workspace_shows_its_tasks_beside_its_conversation() -> anyhow::Result<()> {
        let app = autopilot_workspace();
        assert_eq!(app.mode(), Mode::Conversation);
        insta::assert_snapshot!(draw_panel(&app)?);
        Ok(())
    }

    #[test]
    fn a_conversation_of_no_workspace_says_so_in_its_panel() -> anyhow::Result<()> {
        let app = request_conversation();
        assert!(!app.shows_tasks_panel());
        insta::assert_snapshot!(draw_panel(&app)?);
        Ok(())
    }

    /// W15 codes #199 to test, asked twice, the second question still waiting, then creates
    /// #206; #201 was merged on GitHub.
    fn workspace_app() -> App {
        let at = |seconds: u64| UNIX_EPOCH + Duration::from_secs(seconds);
        let asked = |question: &str, answer: Option<&str>, seconds| AskedQuestion {
            question: question.to_owned(),
            answer: answer.map(str::to_owned),
            at: at(seconds),
        };
        let task = |number, title, state| Task::new(TaskKey::Number(TaskId(number)), title, state);
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task {
                plan: Some(Plan {
                    steps: vec![
                        PlanStep {
                            title: "Read the journal".to_owned(),
                            done: true,
                        },
                        PlanStep {
                            title: "Draw the panel".to_owned(),
                            done: false,
                        },
                        PlanStep {
                            title: "Test".to_owned(),
                            done: false,
                        },
                    ],
                    current: Some(1),
                }),
                ..task(199, "Show timeline", TaskState::Coding)
            },
            Task {
                pr: Some(PullRequest {
                    number: 210,
                    state: PrState::Merged,
                    url: String::new(),
                    merged_at: Some(at(500)),
                    head: String::new(),
                    base: String::new(),
                }),
                ..task(201, "Fix glyphs", TaskState::Done)
            },
            task(206, "Dark mode", TaskState::Draft),
        ];
        project.sessions = vec![Session {
            asked: vec![
                asked("Regenerate the snapshots?", Some("Yes, all four."), 120),
                asked("Which color for the badge?", None, 130),
            ],
            ..session("s15", "wa-autopilot #199-205")
        }];
        let mut app = open_session(project, "s15");
        update(
            &mut app,
            Msg::Workspaces(Workspaces::fold(&W15_JOURNAL.join("\n"))),
        );
        app
    }

    /// The journal of [`workspace_app`].
    const W15_JOURNAL: [&str; 7] = [
        r#"{"event":"launch","ws":"W15","kind":"Code","command":"/wa-code #199","project":"/Users/me/Dev/whackagent","at":100}"#,
        r#"{"event":"job","ws":"W15","job":"s15"}"#,
        r#"{"event":"claim","ws":"W15","task":201,"from":"todo","to":"coding"}"#,
        r#"{"event":"state","ws":"W15","task":201,"from":"coding","to":"to-close"}"#,
        r#"{"event":"claim","ws":"W15","task":199,"from":"todo","to":"coding"}"#,
        r#"{"event":"state","ws":"W15","task":199,"from":"coding","to":"to-test"}"#,
        r#"{"event":"create","ws":"W15","task":206,"to":"draft"}"#,
    ];

    /// A run of W15 launched at `seconds` in the conversation `job`.
    fn w15_run(command: &str, job: &str, seconds: u64) -> [String; 2] {
        [
            format!(
                r#"{{"event":"launch","ws":"W15","kind":"Code","command":"{command}","project":"/Users/me/Dev/whackagent","at":{seconds}}}"#
            ),
            format!(r#"{{"event":"job","ws":"W15","job":"{job}"}}"#),
        ]
    }

    #[test]
    fn esc_lands_on_the_same_entry_after_the_timeline_moved() {
        let mut app = workspace_app();
        let mut projects = app.projects().to_vec();
        projects[0].sessions.push(session("s16", "wa-feedback #199"));
        update(&mut app, Msg::Projects(projects));
        let mut journal: Vec<String> = W15_JOURNAL.map(str::to_owned).to_vec();
        journal.extend(w15_run("/wa-feedback #199", "s16", 300));
        update(&mut app, Msg::Workspaces(Workspaces::fold(&journal.join("\n"))));
        press(&mut app, SHIFT_TAB);
        let feedback = TasksCursor::Entry(EntryId::Run(1));
        update(&mut app, Msg::SelectTasksCursor(feedback.clone()));
        assert_eq!(
            press(&mut app, ENTER),
            Some(Msg::OpenSession(SessionId("s16".to_owned())))
        );
        journal.extend(w15_run("/wa-close #199", "s17", 600));
        update(&mut app, Msg::Workspaces(Workspaces::fold(&journal.join("\n"))));
        press(&mut app, SHIFT_TAB);
        press(&mut app, ESC);
        let open = app.conversation_session().map(|(_, session)| session.id.0.clone());
        assert_eq!(open.as_deref(), Some("s15"));
        assert_eq!(app.conversation_focus(), ConversationFocus::Tasks);
        assert_eq!(
            Conversation::new(&app, None).cursor_row(),
            Some(feedback),
            "a newer entry above it, the cursor still on it"
        );
    }

    #[test]
    fn a_workspace_shows_its_breadcrumb_tasks_and_timeline() -> anyhow::Result<()> {
        let mut app = workspace_app();
        let job = SessionId("s15".to_owned()).job();
        update(
            &mut app,
            Msg::Attached {
                target: SessionTarget::Attach { job: job.clone() },
                job,
            },
        );
        let mut terminal = Terminal::new(TestBackend::new(140, 26))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn a_search_in_a_workspace_walks_its_panel_tasks_then_entries() -> anyhow::Result<()> {
        let mut app = workspace_app();
        press(&mut app, SHIFT_TAB);
        let typed = ['/', 't', 'i', 'm', 'e', 'l', 'i', 'n', 'e'].map(KeyCode::Char);
        for code in typed.into_iter().chain([KeyCode::Enter]) {
            let screen = crate::screens::ActiveScreen::new(&app);
            if let Some(msg) = screen.on_key(KeyEvent::from(code)) {
                update(&mut app, msg);
            }
        }
        let task_199 = TasksCursor::Task(TaskKey::Number(TaskId(199)));
        assert_eq!(app.tasks_cursor(), Some(&task_199));
        let next = crate::screens::ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Char('n')));
        if let Some(msg) = next {
            update(&mut app, msg);
        }
        assert_eq!(app.tasks_cursor(), Some(&TasksCursor::Entry(EntryId::Run(0))));
        let mut terminal = Terminal::new(TestBackend::new(140, 26))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(Conversation::new(&app, None), frame.area(), &mut Scroll::default());
        })?;
        let bottom: String = (0..140).map(|x| terminal.backend().buffer()[(x, 25)].symbol()).collect();
        assert!(bottom.contains("Search : timeline   2 résultats"), "{bottom}");
        Ok(())
    }

    #[test]
    fn a_workspace_walks_its_tasks_then_its_entries_and_goes_back_to_claude() {
        let mut app = workspace_app();
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleConversationFocus));
        assert_eq!(app.conversation_focus(), ConversationFocus::Tasks);
        for _ in 0..4 {
            press(&mut app, KeyEvent::from(KeyCode::Down));
        }
        assert_eq!(
            app.tasks_cursor(),
            Some(&TasksCursor::Entry(EntryId::Run(0)))
        );
        assert_eq!(
            press(&mut app, KeyEvent::from(KeyCode::Enter)),
            Some(Msg::ToggleConversationFocus)
        );
        assert_eq!(press(&mut app, CONTROL_Z), Some(Msg::Detach));
    }

    #[test]
    fn a_task_of_a_workspace_opens_on_the_workspace() {
        let mut app = in_conversation();
        let journal = r#"{"event":"launch","ws":"W1","command":"/wa-code #16","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W1","task":16}"#;
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        assert_eq!(
            app.workspace_view().map(|view| view.workspace.id.0.clone()),
            Some("W1".to_owned())
        );
    }

    #[test]
    fn the_terminal_leaves_room_for_the_panel_with_or_without_tasks() {
        let window = Rect::new(0, 0, 120, 40);
        let workspace = autopilot_workspace();
        let request = request_conversation();
        let with_tasks = Conversation::new(&workspace, None).terminal_area(window);
        let without = Conversation::new(&request, None).terminal_area(window);
        assert_eq!(without, with_tasks);
        assert_eq!(
            with_tasks.width,
            120 - spacing::PANEL_GAP - Panel::width(120)
        );
        assert_eq!(
            crate::screens::ActiveScreen::new(&workspace)
                .conversation_size(Size::new(120, 40))
                .width,
            118 - spacing::PANEL_GAP - Panel::width(118)
        );
    }

    #[test]
    fn shift_tab_moves_the_keys_between_claude_and_the_tasks_never_to_claude() {
        let mut app = autopilot_workspace();
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleConversationFocus));
        assert_eq!(app.conversation_focus(), ConversationFocus::Tasks);
        assert_eq!(press(&mut app, KeyEvent::from(KeyCode::Char('a'))), None);
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleConversationFocus));
        assert_eq!(app.conversation_focus(), ConversationFocus::Conversation);
        let a = KeyEvent::from(KeyCode::Char('a'));
        assert_eq!(press(&mut app, a), Some(Msg::Input(a)));
    }

    #[test]
    fn a_terminal_narrower_than_the_inbox_needs_keeps_the_panel_beside_the_conversation() {
        let mut app = autopilot_workspace();
        let width = spacing::PANEL_MIN_SCREEN_WIDTH - 1;
        update(&mut app, Msg::Resize(width));
        assert_eq!(
            Conversation::new(&app, None)
                .terminal_area(Rect::new(0, 0, width, 40))
                .width,
            width - spacing::PANEL_GAP - Panel::width(width)
        );
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleConversationFocus));
        assert_eq!(app.conversation_focus(), ConversationFocus::Tasks);
    }

    #[test]
    fn shift_tab_never_reaches_claude_without_tasks() {
        let mut app = request_conversation();
        assert_eq!(press(&mut app, SHIFT_TAB), None);
        assert_eq!(app.conversation_focus(), ConversationFocus::Conversation);
    }

    #[test]
    fn esc_reaches_claude_in_the_conversation() {
        let mut app = autopilot_workspace();
        assert_eq!(press(&mut app, ESC), Some(Msg::Input(ESC)));
        assert_eq!(app.mode(), Mode::Conversation);
    }

    #[test]
    fn esc_in_the_tasks_goes_back_to_the_inbox() {
        let mut app = autopilot_workspace();
        press(&mut app, SHIFT_TAB);
        assert_eq!(press(&mut app, ESC), Some(Msg::Back));
        assert_eq!(app.mode(), Mode::Board);
        assert_eq!(app.focus(), Focus::Sessions);
    }

    #[test]
    fn control_z_closes_the_conversation_from_both_sides() {
        let mut app = autopilot_workspace();
        assert_eq!(press(&mut app, CONTROL_Z), Some(Msg::Detach));
        assert_eq!(app.focus(), Focus::Sessions);
        let mut app = autopilot_workspace();
        press(&mut app, SHIFT_TAB);
        assert_eq!(press(&mut app, CONTROL_Z), Some(Msg::Detach));
        assert_eq!(app.mode(), Mode::Board);
    }

    fn entry_row(id: EntryId) -> Msg {
        Msg::SelectTasksCursor(TasksCursor::Entry(id))
    }

    fn task_row(number: u32) -> Msg {
        Msg::SelectTasksCursor(TasksCursor::Task(TaskKey::Number(TaskId(number))))
    }

    const UP: KeyEvent = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
    const DOWN: KeyEvent = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    const ENTER: KeyEvent = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    const SPACE: KeyEvent = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
    const TAB: KeyEvent = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);

    /// What pressing `key` again and again in `app` asks for, until it moves no more.
    fn walk(app: &mut App, key: KeyEvent) -> Vec<Msg> {
        std::iter::from_fn(|| press(app, key)).collect()
    }

    #[test]
    fn braces_jump_from_the_tasks_to_each_timeline_entry_and_back() {
        let mut app = workspace_app();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            walk(&mut app, KeyEvent::from(KeyCode::Char('}'))),
            [entry_row(EntryId::Merged(210)), entry_row(EntryId::Run(0))]
        );
        assert_eq!(
            walk(&mut app, KeyEvent::from(KeyCode::Char('{'))),
            [entry_row(EntryId::Merged(210)), task_row(201)]
        );
        press(&mut app, DOWN);
        assert_eq!(
            press(&mut app, KeyEvent::from(KeyCode::Char('{'))),
            Some(task_row(201)),
            "from inside the tasks, to their first"
        );
    }

    #[test]
    fn arrows_walk_the_tasks_then_the_timeline_and_back() {
        let mut app = workspace_app();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            app.tasks_cursor(),
            Some(&TasksCursor::Task(TaskKey::Number(TaskId(201))))
        );
        assert_eq!(press(&mut app, UP), Some(task_row(201)));
        assert_eq!(press(&mut app, DOWN), Some(task_row(199)));
        assert_eq!(press(&mut app, DOWN), Some(task_row(206)));
        assert_eq!(press(&mut app, DOWN), Some(entry_row(EntryId::Merged(210))));
        assert_eq!(press(&mut app, UP), Some(task_row(206)));
        assert_eq!(press(&mut app, DOWN), Some(entry_row(EntryId::Merged(210))));
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            None,
            "a merge outside Claude has no conversation"
        );
        assert_eq!(press(&mut app, DOWN), Some(entry_row(EntryId::Run(0))));
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::ToggleConversationFocus),
            "the entry of the conversation on screen gives the keys back to Claude"
        );
    }

    /// #134 and #136 to test, held by the workspace of the open conversation `t`.
    fn to_test_workspace() -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task::new(
                TaskKey::Number(TaskId(134)),
                "Trim the brief",
                TaskState::ToTest,
            ),
            Task::new(
                TaskKey::Number(TaskId(136)),
                "Cut the README",
                TaskState::ToTest,
            ),
        ];
        project.sessions = vec![session("t", "Coder Context diet")];
        open_workspace(project, "t", &[134, 136])
    }

    /// Whether the first letter of the title of the task drawn at `y` in the `Tâches` panel
    /// shows `style`.
    fn row_styled(backend: &TestBackend, y: u16, style: Style) -> bool {
        let title = backend.buffer().area.width - Panel::width(backend.buffer().area.width) + 10;
        snapshot::styled(&backend.buffer()[(title, y)], style)
    }

    #[test]
    fn shift_tab_puts_the_cursor_on_the_first_task() -> anyhow::Result<()> {
        let mut app = to_test_workspace();
        press(&mut app, SHIFT_TAB);
        let backend = draw_panel(&app)?;
        assert!(row_styled(&backend, 2, styles::SELECTED_ROW));
        assert!(!row_styled(&backend, 3, styles::SELECTED_ROW));
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn the_nav_bar_offers_the_timeline_keys_on_an_entry() -> anyhow::Result<()> {
        let mut app = workspace_app();
        press(&mut app, SHIFT_TAB);
        for _ in 0..3 {
            press(&mut app, DOWN);
        }
        assert_eq!(
            app.tasks_cursor(),
            Some(&TasksCursor::Entry(EntryId::Merged(210)))
        );
        let mut terminal = Terminal::new(TestBackend::new(140, 3))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        let nav: String = terminal.backend().buffer().content()[..140]
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert!(nav.contains("historique"), "{nav}");
        Ok(())
    }

    #[test]
    fn space_picks_tasks_and_tab_runs_the_boards_next_step_on_them() -> anyhow::Result<()> {
        let mut app = to_test_workspace();
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        press(&mut app, DOWN);
        assert_eq!(
            press(&mut app, SPACE),
            Some(Msg::ToggleSelection(TaskKey::Number(TaskId(136))))
        );
        assert_eq!(app.selection().map(Selection::len), Some(2));
        let backend = draw_panel(&app)?;
        assert!(row_styled(&backend, 2, styles::MARKED_TITLE));
        insta::assert_snapshot!(backend);
        let step = NextStep::of(&app.projects()[0].tasks);
        assert!(step.is_some());
        assert_eq!(
            Conversation::new(&app, None).on_key(TAB),
            step.map(|step| Msg::Act(Action::Next(step)))
        );
        Ok(())
    }

    #[test]
    fn tab_without_a_pick_runs_the_next_step_of_the_cursors_task() {
        let mut app = to_test_workspace();
        press(&mut app, SHIFT_TAB);
        let step = NextStep::of(&app.projects()[0].tasks[..1]);
        assert!(step.is_some());
        assert_eq!(
            Conversation::new(&app, None).on_key(TAB),
            step.map(|step| Msg::Act(Action::Next(step)))
        );
    }

    #[test]
    fn enter_on_a_task_opens_its_conversation() {
        let mut app = to_test_workspace();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::Open(TaskKey::Number(TaskId(134))))
        );
    }

    #[test]
    fn enter_on_the_task_of_the_conversation_on_screen_gives_it_the_keys() {
        let mut project = to_test_workspace().projects()[0].clone();
        let job = project.sessions[0].job_id();
        project.tasks[0].target = Some(SessionTarget::Attach { job });
        let mut app = open_workspace(project, "t", &[134, 136]);
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::ToggleConversationFocus)
        );
        press(&mut app, DOWN);
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::Open(TaskKey::Number(TaskId(136))))
        );
    }

    #[test]
    fn x_cancels_the_picks_of_the_panels_project_only() {
        let mut project = to_test_workspace().projects()[0].clone();
        project.backend = Backend::Github;
        let slug = TaskKey::Slug("add-login".to_owned());
        project
            .tasks
            .push(Task::new(slug.clone(), "Add login", TaskState::Todo));
        let root = project.root().to_path_buf();
        let mut app = open_workspace(project, "t", &[134, 136]);
        press(&mut app, SHIFT_TAB);
        let number = |number| TaskKey::Number(TaskId(number));
        update(&mut app, Msg::ToggleTaskSelection("/other".into(), number(1)));
        let x = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(
            Conversation::new(&app, None).on_key(x),
            Some(Msg::Cancel(vec![(root.clone(), number(134))])),
            "picks elsewhere leave the cursor's"
        );
        update(&mut app, Msg::ToggleSelection(number(136)));
        update(&mut app, Msg::ToggleSelection(slug));
        assert_eq!(
            Conversation::new(&app, None).on_key(x),
            Some(Msg::Cancel(vec![(root, number(136))])),
            "the board's script knows no slug"
        );
    }

    #[test]
    fn esc_empties_the_picks_before_going_back_to_the_inbox() {
        let mut app = to_test_workspace();
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        assert_eq!(press(&mut app, ESC), Some(Msg::ClearSelection));
        assert_eq!(app.selection(), None);
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(press(&mut app, ESC), Some(Msg::Back));
        assert_eq!(app.focus(), Focus::Sessions);
    }

    #[test]
    fn the_tasks_open_the_workspaces_project_for_the_boards_keys() {
        let mut other = Project::new("/Users/me/Dev/other");
        other.tasks = vec![Task::new(
            TaskKey::Number(TaskId(1)),
            "Elsewhere",
            TaskState::Todo,
        )];
        let project = to_test_workspace().projects()[0].clone();
        let journal = holding(&project, "t", &[134, 136]);
        let mut app = App::new(vec![other, project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, journal);
        update(&mut app, Msg::OpenSession(SessionId("t".to_owned())));
        press(&mut app, SHIFT_TAB);
        assert_eq!(app.open_project().map(Project::name), Some("whackagent"));
        assert_eq!(
            press(&mut app, SPACE),
            Some(Msg::ToggleSelection(TaskKey::Number(TaskId(134))))
        );
        assert!(app.selection().is_some());
    }

    #[test]
    fn board_picks_outside_the_workspace_are_dropped_when_the_tasks_take_the_keys() {
        let mut project = to_test_workspace().projects()[0].clone();
        project.tasks.push(Task::new(
            TaskKey::Number(TaskId(140)),
            "Elsewhere",
            TaskState::Todo,
        ));
        let mut app = open_workspace(project, "t", &[134, 136]);
        press(&mut app, SHIFT_TAB);
        press(&mut app, SHIFT_TAB);
        update(
            &mut app,
            Msg::ToggleSelection(TaskKey::Number(TaskId(140))),
        );
        update(
            &mut app,
            Msg::ToggleSelection(TaskKey::Number(TaskId(136))),
        );
        press(&mut app, SHIFT_TAB);
        let picked = app
            .selection()
            .map(|selection| selection.tasks().cloned().collect::<Vec<_>>());
        assert_eq!(picked, Some(vec![TaskKey::Number(TaskId(136))]));
        update(
            &mut app,
            Msg::ToggleSelection(TaskKey::Number(TaskId(136))),
        );
        let step = NextStep::of(&app.projects()[0].tasks[..1]);
        assert_eq!(
            Conversation::new(&app, None).on_key(TAB),
            step.map(|step| Msg::Act(Action::Next(step))),
            "⇥ runs on the task under the cursor"
        );
        assert_eq!(press(&mut app, ESC), Some(Msg::Back));
    }

    #[test]
    fn tab_leaves_the_merges_of_the_picks_to_the_board() {
        let mut project = to_test_workspace().projects()[0].clone();
        project.backend = Backend::Github;
        project.tasks[1] = Task {
            state: TaskState::ToClose,
            pr: Some(PullRequest {
                number: 57,
                state: PrState::Open,
                url: "https://github.com/acme/app/pull/57".to_owned(),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..project.tasks[1].clone()
        };
        let mut app = open_workspace(project, "t", &[134, 136]);
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        press(&mut app, DOWN);
        press(&mut app, SPACE);
        let step = NextStep::of(&app.projects()[0].tasks[..1]);
        assert_eq!(
            Conversation::new(&app, None).on_key(TAB),
            step.map(|step| Msg::Act(Action::Next(step)))
        );
    }

    #[test]
    fn a_conversation_opens_on_claude_again() {
        let mut app = autopilot_workspace();
        press(&mut app, SHIFT_TAB);
        press(&mut app, CONTROL_Z);
        update(&mut app, Msg::OpenSession(SessionId("p".to_owned())));
        assert_eq!(app.conversation_focus(), ConversationFocus::Conversation);
    }
}
