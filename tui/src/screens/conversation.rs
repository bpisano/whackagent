use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::Color,
    widgets::Widget,
};
use tui_term::widget::PseudoTerminal;

use super::{board::OPEN, thread_history::HistoryLine, thread_tasks::TaskLine};
use crate::{
    app::{App, Msg, Subject, ThreadFocus},
    components::{Badge, NavBar, Panel, Shortcut},
    domain::{HistoryEntry, HistorySource, Project, Session, ThreadLevel},
    theme::{Tone, glyphs, spacing},
};

const DETACH: Shortcut = Shortcut::new(glyphs::CONTROL_Z, "quitter");
const TO_TASKS: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "tâches");
const TO_CLAUDE: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "claude");
const TO_INBOX: Shortcut = Shortcut::new("esc", "inbox");
const WALK_HISTORY: Shortcut = Shortcut::new(glyphs::UP_DOWN, "historique");
const STARTING: &str = "démarrage de la session…";
const NEW: &str = "nouvelle conversation";

/// A conversation: the nav bar, then its `claude attach` screen. A thread with tasks shows
/// them beside it in a side panel, what happened to them under them.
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

    /// Where the conversation's screen goes in a window of `area`: left of the thread's tasks
    /// while they show.
    #[must_use]
    pub fn terminal_area(&self, area: Rect) -> Rect {
        let [_, _, body] = Self::layout(area);
        self.columns(body).0
    }

    /// The message `key` asks for: `ctrl+z` leaves from both sides, `shift+tab` moves the keys
    /// between Claude and the thread's tasks, never reaching Claude. Claude gets every other key;
    /// the tasks take `esc`, which leaves, `↑↓` walking the history and `↵` opening the
    /// conversation of its entry.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Char('z') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(Msg::Detach);
        }
        if key.code == KeyCode::BackTab {
            return self
                .app
                .shows_thread_tasks()
                .then_some(Msg::ToggleThreadFocus);
        }
        match self.app.thread_focus() {
            ThreadFocus::Conversation => Some(Msg::Input(key)),
            ThreadFocus::Tasks => self.on_history_key(key),
        }
    }

    fn on_history_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Esc {
            return Some(Msg::Detach);
        }
        let (project, session) = self.thread()?;
        let history = HistoryEntry::history(project, session);
        let last = history.len().checked_sub(1)?;
        let cursor = self.app.history_cursor().min(last);
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => Some(Msg::SelectHistory(cursor.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') => Some(Msg::SelectHistory((cursor + 1).min(last))),
            KeyCode::Enter => match history.get(cursor)?.source {
                HistorySource::Session(entry) if entry.id == session.id => {
                    Some(Msg::ToggleThreadFocus)
                }
                HistorySource::Session(entry) => Some(Msg::OpenSession(entry.id.clone())),
                HistorySource::PullRequest(_) => None,
            },
            _ => None,
        }
    }

    /// The project and session of the thread on screen, none for a conversation on a task or
    /// on no task.
    fn thread(&self) -> Option<(&'a Project, &'a Session)> {
        match self.app.conversation()? {
            (project, Subject::Session(session)) => Some((project, session)),
            _ => None,
        }
    }

    /// The terminal column, and the thread's tasks at the right end while they show.
    fn columns(&self, body: Rect) -> (Rect, Option<Rect>) {
        if !self.app.shows_thread_tasks() {
            return (body, None);
        }
        let [terminal, _, tasks] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_GAP),
            Constraint::Length(Panel::width(body.width)),
        ])
        .areas(body);
        (terminal, Some(tasks))
    }

    /// The shortcuts of the side that has the keys.
    fn shortcuts(&self) -> &'static [Shortcut<'static>] {
        if !self.app.shows_thread_tasks() {
            return &[DETACH];
        }
        let has_history = self
            .thread()
            .is_some_and(|(project, session)| !HistoryEntry::history(project, session).is_empty());
        match self.app.thread_focus() {
            ThreadFocus::Conversation => &[TO_TASKS, DETACH],
            ThreadFocus::Tasks if has_history => &[WALK_HISTORY, OPEN, TO_CLAUDE, TO_INBOX, DETACH],
            ThreadFocus::Tasks => &[TO_CLAUDE, TO_INBOX, DETACH],
        }
    }

    /// The thread's tasks, then its history under them while it has any.
    fn render_tasks(&self, area: Rect, buf: &mut Buffer) {
        let Some((project, session)) = self.thread() else {
            return;
        };
        let panel = Panel::untitled();
        panel.render(area, buf);
        let content = panel.inner(area);
        let tasks = TaskLine::of(project, session);
        let [tasks_area, below] = Layout::vertical([
            Constraint::Length(u16::try_from(tasks.len()).unwrap_or(u16::MAX)),
            Constraint::Fill(1),
        ])
        .areas(content);
        for (line, row) in tasks.into_iter().zip(tasks_area.rows()) {
            line.render(row, self.app.frame(), ThreadLevel::Attention, buf);
        }
        let [_, history_area] = Layout::vertical([
            Constraint::Length(2 * spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(below);
        let history = HistoryEntry::history(project, session);
        if history.is_empty() || history_area.is_empty() {
            return;
        }
        let lines = HistoryLine::of(&history);
        let cursor = self.app.history_cursor().min(history.len() - 1);
        let first = HistoryLine::first_shown(&lines, cursor, history_area.height);
        let marked = (self.app.thread_focus() == ThreadFocus::Tasks).then_some(cursor);
        for (line, row) in lines[first..].iter().zip(history_area.rows()) {
            line.render(row, marked, buf);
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

impl Widget for Conversation<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [nav, _, body] = Self::layout(area);
        let conversation = self.app.conversation();
        let title = conversation.map_or("", |(project, _)| project.name());
        let hue = conversation.map_or(Color::Reset, |(project, _)| self.app.hue(project).color());
        let subtitle = conversation.map(|(_, subject)| match subject {
            Subject::Task(task) => format!("{} {}", task.key, task.title),
            Subject::Session(session) => session.title.clone(),
            Subject::New => NEW.to_owned(),
        });
        let mut nav_bar = NavBar::in_project(title, hue).with_shortcuts(self.shortcuts());
        if let Some(subtitle) = &subtitle {
            nav_bar = nav_bar.with_subtitle(subtitle);
        }
        let failure = self
            .app
            .attach_failed()
            .map(|code| format!("claude attach s'est arrêté (code {code})"));
        if let Some(failure) = &failure {
            nav_bar = nav_bar.with_notice(Badge::new(failure, Tone::Danger));
        } else if self.app.is_starting() {
            nav_bar = nav_bar.with_notice(Badge::new(STARTING, Tone::Dim));
        }
        nav_bar.render(nav, buf);
        let (terminal_area, tasks_area) = self.columns(body);
        if let Some(terminal) = self.terminal {
            PseudoTerminal::new(terminal).render(terminal_area, buf);
        }
        if let Some(tasks_area) = tasks_area {
            self.render_tasks(tasks_area, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    use crate::{
        app::{Flow, Focus, Mode, ReleaseMsg, update},
        domain::{
            AgentId, AutopilotProgress, LinkEvent, Plan, PlanStep, PrState, Project, PullRequest,
            Session, SessionId, SessionKind, SessionLink, SessionTarget, StateChange, Task, TaskId,
            TaskKey, TaskState,
        },
    };
    use ratatui::{Terminal, backend::TestBackend, layout::Size, style::Modifier};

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
            frame.render_widget(Conversation::new(&app, None), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn the_terminal_fills_the_window_under_the_nav_bar() {
        let app = in_conversation();
        assert_eq!(
            Conversation::new(&app, None).terminal_area(Rect::new(0, 0, 120, 40)),
            Rect::new(0, 2, 120, 38)
        );
    }

    #[test]
    fn control_z_leaves_the_conversation() {
        let app = in_conversation();
        let key = KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
        assert_eq!(Conversation::new(&app, None).on_key(key), Some(Msg::Detach));
    }

    #[test]
    fn control_c_goes_to_the_conversation() {
        let app = in_conversation();
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(
            Conversation::new(&app, None).on_key(key),
            Some(Msg::Input(key))
        );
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
            frame.render_widget(Conversation::new(&app, None), frame.area());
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

    /// The thread of `session` in `project` open, on a terminal wide enough for a panel.
    fn open_thread(project: Project, session: &str) -> App {
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::OpenSession(SessionId(session.to_owned())));
        app
    }

    /// An autopilot coding #12 along its plan, #13 delivered, its thread open.
    fn autopilot_thread() -> App {
        let link = |number: u32, minutes: u64| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId("p".to_owned()),
            agent: Some(AgentId(format!("i{number}"))),
            at: UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        };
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
        project.links = vec![link(12, 1), link(13, 2)];
        project.sessions = vec![Session {
            autopilot: Some(AutopilotProgress {
                done: 0,
                total: 2,
                since: UNIX_EPOCH,
            }),
            ..session("p", "Coder Context diet")
        }];
        open_thread(project, "p")
    }

    /// A request on no task, its thread open.
    fn request_thread() -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = vec![session("r", "Màj dépendances npm")];
        open_thread(project, "r")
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

    fn draw_thread(app: &App) -> anyhow::Result<TestBackend> {
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut parser = vt100::Parser::new(2, width, 0);
        parser.process(b"> Merge #139 on main\r\n  Done.");
        let mut terminal = Terminal::new(TestBackend::new(width, 8))?;
        terminal.draw(|frame| {
            frame.render_widget(Conversation::new(app, Some(parser.screen())), frame.area());
        })?;
        Ok(terminal.backend().clone())
    }

    #[test]
    fn an_autopilot_thread_shows_its_tasks_beside_its_conversation() -> anyhow::Result<()> {
        let app = autopilot_thread();
        assert_eq!(app.mode(), Mode::Conversation);
        insta::assert_snapshot!(draw_thread(&app)?);
        Ok(())
    }

    #[test]
    fn a_request_with_no_task_takes_the_full_width() -> anyhow::Result<()> {
        let app = request_thread();
        assert!(!app.shows_thread_tasks());
        insta::assert_snapshot!(draw_thread(&app)?);
        Ok(())
    }

    #[test]
    fn the_terminal_leaves_room_for_the_tasks() {
        let window = Rect::new(0, 0, 120, 40);
        let thread = autopilot_thread();
        let request = request_thread();
        let with_tasks = Conversation::new(&thread, None).terminal_area(window);
        let alone = Conversation::new(&request, None).terminal_area(window);
        assert_eq!(alone.width, 120);
        assert_eq!(
            with_tasks.width,
            120 - spacing::PANEL_GAP - Panel::width(120)
        );
        assert_eq!(
            crate::screens::ActiveScreen::new(&thread)
                .conversation_size(Size::new(120, 40))
                .width,
            118 - spacing::PANEL_GAP - Panel::width(118)
        );
    }

    #[test]
    fn shift_tab_moves_the_keys_between_claude_and_the_tasks_never_to_claude() {
        let mut app = autopilot_thread();
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleThreadFocus));
        assert_eq!(app.thread_focus(), ThreadFocus::Tasks);
        assert_eq!(press(&mut app, KeyEvent::from(KeyCode::Char('a'))), None);
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleThreadFocus));
        assert_eq!(app.thread_focus(), ThreadFocus::Conversation);
        let a = KeyEvent::from(KeyCode::Char('a'));
        assert_eq!(press(&mut app, a), Some(Msg::Input(a)));
    }

    #[test]
    fn shift_tab_never_reaches_claude_without_tasks() {
        let mut app = request_thread();
        assert_eq!(press(&mut app, SHIFT_TAB), None);
        assert_eq!(app.thread_focus(), ThreadFocus::Conversation);
    }

    #[test]
    fn esc_reaches_claude_in_the_conversation() {
        let mut app = autopilot_thread();
        assert_eq!(press(&mut app, ESC), Some(Msg::Input(ESC)));
        assert_eq!(app.mode(), Mode::Conversation);
    }

    #[test]
    fn esc_in_the_tasks_goes_back_to_the_inbox() {
        let mut app = autopilot_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(press(&mut app, ESC), Some(Msg::Detach));
        assert_eq!(app.mode(), Mode::Board);
        assert_eq!(app.focus(), Focus::Sessions);
    }

    #[test]
    fn control_z_closes_the_thread_from_both_sides() {
        let mut app = autopilot_thread();
        assert_eq!(press(&mut app, CONTROL_Z), Some(Msg::Detach));
        assert_eq!(app.focus(), Focus::Sessions);
        let mut app = autopilot_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(press(&mut app, CONTROL_Z), Some(Msg::Detach));
        assert_eq!(app.mode(), Mode::Board);
    }

    /// #134 grilled, coded, given feedback; #135 coded, merged by the board. The code thread
    /// open.
    fn history_thread() -> App {
        let link = |number: u32, session: &str, event, minutes: u64| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(session.to_owned()),
            event,
            at: UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        };
        let moved = |number, session, from, to, minutes| SessionLink {
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            ..link(number, session, LinkEvent::State, minutes)
        };
        let started = |id: &str, kind, command: &str, request: Option<&str>| Session {
            kind,
            command: Some(command.to_owned()),
            request: request.map(str::to_owned),
            ..session(id, "Brief")
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task::new(
                TaskKey::Number(TaskId(134)),
                "Trim the brief",
                TaskState::ToTest,
            ),
            Task {
                pr: Some(PullRequest {
                    number: 61,
                    state: PrState::Merged,
                    url: "https://github.com/acme/app/pull/61".to_owned(),
                    merged_at: Some(UNIX_EPOCH + Duration::from_mins(10)),
                }),
                ..Task::new(
                    TaskKey::Number(TaskId(135)),
                    "Cut the wiki",
                    TaskState::Done,
                )
            },
        ];
        project.sessions = vec![
            started("code", SessionKind::Code, "/wa-code", None),
            started("grill", SessionKind::Grill, "/wa-task", None),
            started(
                "feedback",
                SessionKind::Request,
                "/wa-feedback",
                Some("brief trop long"),
            ),
        ];
        project.links = vec![
            moved(134, "grill", TaskState::Draft, TaskState::Todo, 1),
            moved(134, "code", TaskState::Todo, TaskState::ToTest, 3),
            moved(135, "code", TaskState::Todo, TaskState::ToClose, 4),
            link(134, "feedback", LinkEvent::Claim, 5),
        ];
        open_thread(project, "code")
    }

    #[test]
    fn a_thread_shows_what_happened_to_its_tasks_under_them() -> anyhow::Result<()> {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut terminal = Terminal::new(TestBackend::new(width, 18))?;
        terminal.draw(|frame| {
            frame.render_widget(Conversation::new(&app, None), frame.area());
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn arrows_walk_the_history_and_enter_opens_its_conversation() {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        let up = KeyEvent::from(KeyCode::Up);
        let down = KeyEvent::from(KeyCode::Down);
        let enter = KeyEvent::from(KeyCode::Enter);
        assert_eq!(press(&mut app, up), Some(Msg::SelectHistory(0)));
        assert_eq!(
            Conversation::new(&app, None).on_key(enter),
            None,
            "a merge outside Claude has no conversation"
        );
        assert_eq!(press(&mut app, down), Some(Msg::SelectHistory(1)));
        assert_eq!(
            Conversation::new(&app, None).on_key(enter),
            Some(Msg::OpenSession(SessionId("feedback".to_owned())))
        );
        press(&mut app, down);
        assert_eq!(
            Conversation::new(&app, None).on_key(enter),
            Some(Msg::ToggleThreadFocus),
            "the thread's own entry gives the keys back to Claude"
        );
        press(&mut app, down);
        assert_eq!(press(&mut app, down), Some(Msg::SelectHistory(3)));
    }

    #[test]
    fn a_thread_opens_on_claude_again() {
        let mut app = autopilot_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, CONTROL_Z);
        update(&mut app, Msg::OpenSession(SessionId("p".to_owned())));
        assert_eq!(app.thread_focus(), ThreadFocus::Conversation);
    }
}
