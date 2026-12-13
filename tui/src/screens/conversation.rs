use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::Color,
    text::Span,
    widgets::{StatefulWidget, Widget},
};
use tui_term::widget::PseudoTerminal;

use super::{
    board::{CLEAR_SELECTION, OPEN, PICK, next_label},
    thread_history::HistoryLine,
    thread_tasks::{self, Marks, TaskLine, thread_step},
};
use crate::{
    app::{App, Msg, Subject, ThreadCursor, ThreadFocus},
    components::{Badge, List, ListLine, ListMove, NavBar, Panel, Scroll, Shortcut},
    domain::{
        HistoryEntry, HistorySource, NextStep, Project, Selection, Session, SessionStatus, Task,
        TaskKey, ThreadLevel,
    },
    theme::{Tone, glyphs, spacing},
};

const DETACH: Shortcut = Shortcut::new(glyphs::CONTROL_Z, "quitter");
const TO_TASKS: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "tâches");
const TO_CLAUDE: Shortcut = Shortcut::new(glyphs::SHIFT_TAB, "claude");
const TO_INBOX: Shortcut = Shortcut::new("esc", "inbox");
const WALK_HISTORY: Shortcut = Shortcut::new(glyphs::UP_DOWN, "historique");
const STARTING: &str = "démarrage de la session…";
const SENDING: &str = "envoi de la commande…";
const NEW: &str = "nouvelle conversation";
const NO_TASKS: &str = "Aucune tâche";
/// Blank lines between a thread's tasks and its history.
const HISTORY_GAP: u16 = 2 * spacing::SECTION_GAP;

/// A conversation: the nav bar, then its `claude attach` screen, its thread's tasks beside it in
/// a side panel, what happened to them under them.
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

    /// Where the conversation's screen goes in a window of `area`: left of the thread's tasks.
    #[must_use]
    pub fn terminal_area(&self, area: Rect) -> Rect {
        let [_, _, body] = Self::layout(area);
        let [terminal, _] = Self::columns(body);
        terminal
    }

    /// The message `key` asks for: `ctrl+z` leaves from both sides, `shift+tab` moves the keys
    /// between Claude and the thread's tasks, never reaching Claude. Claude gets every other key;
    /// the tasks take `esc`, which empties the selection then leaves, and `↑↓` walking the tasks
    /// then the history. On a task, the board's `espace`, `⇥` and `↵`; on an entry, `↵` opens
    /// its conversation.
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
            return Some(
                self.app
                    .thread()
                    .filter(|_| self.picks().is_some())
                    .map_or(Msg::Detach, |(project, _)| {
                        Msg::ClearSelection(project.root().to_path_buf())
                    }),
            );
        }
        let (project, session) = self.app.thread()?;
        let history = HistoryEntry::history(project, session, self.app.thread_events());
        let cursor = self.cursor(project, session, history.len())?;
        if let Some(to) = ListMove::from_key(key) {
            let tasks = TaskLine::of(project, session);
            let list = list(&tasks, &HistoryLine::of(&history));
            let moved = match to {
                ListMove::Up | ListMove::Down => list.moved(&cursor, to).or(Some(&cursor)),
                ListMove::SectionUp | ListMove::SectionDown => list.moved(&cursor, to),
            };
            return moved.cloned().map(Msg::SelectThreadCursor);
        }
        match (key.code, &cursor) {
            (KeyCode::Tab, ThreadCursor::Task(key)) if self.next_step(key).is_none() => None,
            (code, ThreadCursor::Task(key)) => {
                thread_tasks::on_task_key(self.app, project, session, self.task(key)?, code)
            }
            (KeyCode::Enter, ThreadCursor::History(index)) => match history.get(*index)?.source {
                HistorySource::Session(entry) if entry.id == session.id => {
                    Some(Msg::ToggleThreadFocus)
                }
                HistorySource::Session(entry) => Some(Msg::OpenSession(entry.id.clone())),
                HistorySource::PullRequest(_) | HistorySource::Held(_) => None,
            },
            _ => None,
        }
    }

    /// The row of the thread of `session` under the cursor, among its tasks then its `entries`
    /// history entries: on the last entry past the history's end, on the first row when its
    /// task left the thread.
    fn cursor(&self, project: &Project, session: &Session, entries: usize) -> Option<ThreadCursor> {
        let rows: Vec<ThreadCursor> = project
            .thread_tasks(session)
            .into_iter()
            .map(|(task, _)| ThreadCursor::Task(task.key.clone()))
            .chain((0..entries).map(ThreadCursor::History))
            .collect();
        let cursor = match self.app.thread_cursor() {
            Some(ThreadCursor::History(index)) => Some(ThreadCursor::History(
                (*index).min(entries.saturating_sub(1)),
            )),
            cursor => cursor.cloned(),
        };
        rows.iter()
            .find(|row| Some(*row) == cursor.as_ref())
            .or_else(|| rows.first())
            .cloned()
    }

    /// The row of the thread on screen under the cursor.
    fn cursor_row(&self) -> Option<ThreadCursor> {
        let (project, session) = self.app.thread()?;
        let entries = HistoryEntry::history(project, session, self.app.thread_events()).len();
        self.cursor(project, session, entries)
    }

    /// The task `key` of the thread's project.
    fn task(&self, key: &TaskKey) -> Option<&'a Task> {
        self.app
            .thread()?
            .0
            .tasks
            .iter()
            .find(|task| task.key == *key)
    }

    /// The tasks picked in the thread's project.
    fn picks(&self) -> Option<&'a Selection> {
        self.app.selection_of(self.app.thread()?.0.root())
    }

    /// What ⇥ sends to the thread from the task `key`, only once the thread's turn ended with
    /// nothing asked: the command never answers a question or waits behind a turn.
    fn next_step(&self, key: &TaskKey) -> Option<NextStep> {
        let (project, session) = self.app.thread()?;
        if session.status != SessionStatus::Idle {
            return None;
        }
        thread_step(self.app, project, self.task(key)?)
    }

    /// The terminal column, and the thread's tasks at the right end.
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
    /// and ⇥ labelled `next`; on an entry, the history's.
    fn shortcuts<'b>(
        &self,
        cursor: Option<&ThreadCursor>,
        next: Option<&'b str>,
    ) -> Vec<Shortcut<'b>> {
        if !self.app.shows_thread_tasks() {
            return vec![DETACH];
        }
        if self.app.thread_focus() == ThreadFocus::Conversation {
            return vec![TO_TASKS, DETACH];
        }
        let leave = if self.picks().is_some() {
            CLEAR_SELECTION
        } else {
            TO_INBOX
        };
        if let Some(ThreadCursor::Task(_)) = cursor {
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
        vec![WALK_HISTORY, OPEN, TO_CLAUDE, leave, DETACH]
    }

    /// The thread's tasks, then its history under them while it has any, scrolled as one from
    /// where `scroll` was to keep `cursor` clear of the edges, marked while they have the keys.
    /// No task yet, or no session known → `Aucune tâche`.
    fn render_tasks(
        &self,
        cursor: Option<&ThreadCursor>,
        area: Rect,
        buf: &mut Buffer,
        scroll: &mut Scroll,
    ) {
        let panel = Panel::untitled();
        panel.render(area, buf);
        let content = panel.inner(area);
        let thread = self.app.thread();
        let tasks = thread.map_or_default(|(project, session)| TaskLine::of(project, session));
        let (Some((project, session)), false) = (thread, tasks.is_empty()) else {
            Span::styled(NO_TASKS, Tone::Dim).render(content, buf);
            return;
        };
        let history = HistoryEntry::history(project, session, self.app.thread_events());
        let history_lines = HistoryLine::of(&history);
        let list = list(&tasks, &history_lines);
        let mut page = list.page(content);
        let mut rows = page.area.rows();
        let on_tasks = self.app.thread_focus() == ThreadFocus::Tasks;
        let marks = Marks {
            cursor: match cursor {
                Some(ThreadCursor::Task(key)) if on_tasks => Some(key),
                _ => None,
            },
            selection: self.picks(),
        };
        for (line, row) in tasks.into_iter().zip(&mut rows) {
            line.render(
                row,
                self.app.frame(),
                ThreadLevel::Attention,
                marks,
                &mut page,
            );
        }
        let marked = match cursor {
            Some(ThreadCursor::History(index)) if on_tasks => Some(*index),
            _ => None,
        };
        let below_gap = rows.skip(usize::from(HISTORY_GAP));
        for (line, row) in history_lines.into_iter().zip(below_gap) {
            line.render(row, marked, self.app.frame(), &mut page);
        }
        list.viewport(page, Vec::new(), cursor)
            .show(content, buf, scroll);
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
        });
        let cursor = self.cursor_row();
        let next = match &cursor {
            Some(ThreadCursor::Task(key)) => self.next_step(key).map(|step| next_label(&step)),
            _ => None,
        };
        let shortcuts = self.shortcuts(cursor.as_ref(), next.as_deref());
        let mut nav_bar = NavBar::in_project(title, hue).with_shortcuts(&shortcuts);
        if let Some(subtitle) = &subtitle {
            nav_bar = nav_bar.with_subtitle(subtitle);
        }
        let failure = self
            .app
            .attach_failed()
            .map(|code| format!("claude attach s'est arrêté (code {code})"));
        if let Some(failure) = &failure {
            nav_bar = nav_bar.with_notice(Badge::new(failure, Tone::Danger));
        } else if let Some(notice) = self.app.notice() {
            nav_bar = nav_bar.with_notice(Badge::new(notice, Tone::Danger));
        } else if self.app.command_to_send().is_some() {
            nav_bar = nav_bar.with_notice(Badge::new(SENDING, Tone::Dim));
        } else if self.app.is_starting() {
            nav_bar = nav_bar.with_notice(Badge::new(STARTING, Tone::Dim));
        }
        nav_bar.render(nav, buf);
        let [terminal_area, tasks_area] = Self::columns(body);
        if let Some(terminal) = self.terminal {
            PseudoTerminal::new(terminal).render(terminal_area, buf);
        }
        self.render_tasks(cursor.as_ref(), tasks_area, buf, scroll);
    }
}

/// The thread panel line by line: the thread's `tasks`, then its `history` under a gap while it
/// has any. Its sections: the tasks, then each history entry.
fn list(tasks: &[TaskLine], history: &[HistoryLine]) -> List<ThreadCursor> {
    let tasks = tasks.iter().map(|line| match line {
        TaskLine::Task(task, _) => ListLine::Row(ThreadCursor::Task(task.key.clone())),
        TaskLine::Step(..) => ListLine::Text,
    });
    let gap = (0..HISTORY_GAP)
        .filter(|_| !history.is_empty())
        .map(|_| ListLine::Blank);
    let history = history.iter().map(|line| match line {
        HistoryLine::Entry(_, index) => ListLine::Row(ThreadCursor::History(*index)),
        HistoryLine::Task(..) => ListLine::Text,
        HistoryLine::Gap => ListLine::Blank,
    });
    List::new(tasks.chain(gap).chain(history).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use std::{
        path::PathBuf,
        time::{Duration, UNIX_EPOCH},
    };

    use crate::{
        app::{Flow, Focus, Mode, ReleaseMsg, update},
        components::snapshot,
        domain::{
            AgentId, AutopilotProgress, Backend, CommandRun, HeldPr, LinkEvent, Plan, PlanStep,
            PrState, Project, PullRequest, Selection, Session, SessionId, SessionKind, SessionLink,
            SessionStatus, SessionTarget, StateChange, Task, TaskId, TaskKey, TaskState,
            ThreadEvents,
        },
        theme::{colors, styles},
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

    /// The thread of `session` in `project` open, on a terminal wide enough for a panel.
    fn open_thread(project: Project, session: &str) -> App {
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        let opened = update(&mut app, Msg::OpenSession(SessionId(session.to_owned())));
        attach(&mut app, opened);
        app
    }

    /// What the event loop does once `flow` opened a background job: its attach.
    fn attach(app: &mut App, flow: Flow) {
        if let Flow::Open(target) = flow
            && let SessionTarget::Attach { job } = &target
        {
            let job = job.clone();
            update(app, Msg::Attached { target, job });
        }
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
            frame.render_stateful_widget(
                Conversation::new(app, Some(parser.screen())),
                frame.area(),
                &mut Scroll::default(),
            );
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
    fn a_thread_with_no_task_says_so_in_its_panel() -> anyhow::Result<()> {
        let app = request_thread();
        assert!(!app.shows_thread_tasks());
        insta::assert_snapshot!(draw_thread(&app)?);
        Ok(())
    }

    #[test]
    fn the_terminal_leaves_room_for_the_panel_with_or_without_tasks() {
        let window = Rect::new(0, 0, 120, 40);
        let thread = autopilot_thread();
        let request = request_thread();
        let with_tasks = Conversation::new(&thread, None).terminal_area(window);
        let without = Conversation::new(&request, None).terminal_area(window);
        assert_eq!(without, with_tasks);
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
    fn a_terminal_narrower_than_the_inbox_needs_keeps_the_panel_beside_the_conversation() {
        let mut app = autopilot_thread();
        let width = spacing::PANEL_MIN_SCREEN_WIDTH - 1;
        update(&mut app, Msg::Resize(width));
        assert_eq!(
            Conversation::new(&app, None)
                .terminal_area(Rect::new(0, 0, width, 40))
                .width,
            width - spacing::PANEL_GAP - Panel::width(width)
        );
        assert_eq!(press(&mut app, SHIFT_TAB), Some(Msg::ToggleThreadFocus));
        assert_eq!(app.thread_focus(), ThreadFocus::Tasks);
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
            status: SessionStatus::Idle,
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
    fn each_feedback_round_is_an_entry_of_its_own() -> anyhow::Result<()> {
        let at = |minutes: u64| UNIX_EPOCH + Duration::from_mins(minutes);
        let run = |command: &str, request: Option<&str>, minutes| CommandRun {
            command: command.to_owned(),
            request: request.map(str::to_owned),
            at: at(minutes),
        };
        let moved = |number: u32, from, to, minutes| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId("code".to_owned()),
            event: LinkEvent::State,
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            at: at(minutes),
            ..SessionLink::sample()
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task::new(TaskKey::Number(TaskId(148)), "Add inbox", TaskState::ToTest),
            Task::new(
                TaskKey::Number(TaskId(149)),
                "Link sessions",
                TaskState::Coding,
            ),
        ];
        project.sessions = vec![Session {
            kind: SessionKind::Code,
            command: Some("/wa-code".to_owned()),
            runs: vec![
                run("/wa-code", None, 1),
                run("/wa-feedback", Some("menu trop large"), 10),
                run("/wa-feedback", Some("liens cassés"), 20),
            ],
            ..session("code", "Coder")
        }];
        project.links = vec![
            moved(148, TaskState::Todo, TaskState::ToTest, 2),
            moved(149, TaskState::Todo, TaskState::ToTest, 3),
            moved(148, TaskState::ToTest, TaskState::Coding, 11),
            moved(148, TaskState::Coding, TaskState::ToTest, 12),
            moved(149, TaskState::ToTest, TaskState::Coding, 21),
        ];
        let mut app = open_thread(project, "code");
        press(&mut app, SHIFT_TAB);
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut terminal = Terminal::new(TestBackend::new(width, 16))?;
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

    /// One entry per state: #134 coding here, asked about and blocked on, #163 canceled by a
    /// cleanup, #174 created, then a held pull request. The coding thread open, running.
    fn history_states_thread() -> App {
        let at = |minutes: u64| UNIX_EPOCH + Duration::from_mins(minutes);
        let link = |number: u32, session: &str, event, minutes| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(session.to_owned()),
            event,
            at: at(minutes),
            ..SessionLink::sample()
        };
        let moved = |number, session, from, to, minutes| SessionLink {
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            ..link(number, session, LinkEvent::State, minutes)
        };
        let started = |id: &str, command: &str, status| Session {
            command: Some(command.to_owned()),
            status,
            ..session(id, "Brief")
        };
        let task = |number, title, state| Task::new(TaskKey::Number(TaskId(number)), title, state);
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            task(134, "Trim the brief", TaskState::Coding),
            task(163, "Old export", TaskState::Canceled),
            task(174, "Dark mode", TaskState::Draft),
        ];
        project.sessions = vec![
            started("add", "/wa-task", SessionStatus::Idle),
            started("cleanup", "/wa-cleanup", SessionStatus::Idle),
            started("code", "/wa-code", SessionStatus::Running),
            started("ask", "/wa-grill", SessionStatus::Question),
            started("stuck", "/wa-autopilot", SessionStatus::Blocked),
        ];
        project.links = vec![
            link(174, "add", LinkEvent::Create, 1),
            moved(163, "cleanup", TaskState::Todo, TaskState::Canceled, 2),
            moved(134, "code", TaskState::Todo, TaskState::Coding, 3),
            link(163, "code", LinkEvent::Touch, 3),
            link(174, "code", LinkEvent::Touch, 3),
            link(134, "ask", LinkEvent::Touch, 4),
            link(134, "stuck", LinkEvent::Touch, 5),
        ];
        let mut events = ThreadEvents::new();
        let held = HeldPr {
            pr: 62,
            task: TaskKey::Number(TaskId(134)),
            reason: "checks".to_owned(),
        };
        events.add(SessionId("code".to_owned()), held, at(6));
        open_thread(project, "code").with_thread_events(events)
    }

    /// The first cell of the lowest `text` drawn in `backend`.
    fn cell_of(backend: &TestBackend, text: &str) -> Option<(u16, u16)> {
        let buffer = backend.buffer();
        (0..buffer.area.height).rev().find_map(|y| {
            let line: String = (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect();
            let before = line.get(..line.find(text)?)?.chars().count();
            Some((u16::try_from(before).ok()?, y))
        })
    }

    #[test]
    fn the_history_shows_where_each_entry_stands_and_what_it_created_or_canceled()
    -> anyhow::Result<()> {
        let app = history_states_thread();
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut terminal = Terminal::new(TestBackend::new(width, 32))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        let backend = terminal.backend();
        insta::assert_snapshot!(backend);
        for (line, mark, tone, tint) in [
            ("└─#174", "+", colors::SUCCESS, colors::SUCCESS_SOFT),
            ("└─#163", "−", colors::DANGER, colors::DANGER_SOFT),
        ] {
            let (x, y) = cell_of(backend, line).context("line not drawn")?;
            let buffer = backend.buffer();
            let (number, title, end) = (x + 2, x + 7, width - 3);
            assert_ne!(buffer[(x, y)].bg, tint, "the guide stays bare");
            assert_eq!(buffer[(end, y)].symbol(), mark);
            for x in [number, title, end] {
                assert_eq!(buffer[(x, y)].bg, tint);
                assert_eq!(buffer[(x, y)].fg, tone);
            }
        }
        Ok(())
    }

    #[test]
    fn a_history_entry_running_or_asking_keeps_the_thread_moving() {
        let mut project = history_thread().projects()[0].clone();
        assert!(!open_thread(project.clone(), "code").is_animating());
        project.sessions[0].status = SessionStatus::Question;
        assert!(open_thread(project, "code").is_animating());
    }

    fn history_row(index: usize) -> Msg {
        Msg::SelectThreadCursor(ThreadCursor::History(index))
    }

    fn task_row(number: u32) -> Msg {
        Msg::SelectThreadCursor(ThreadCursor::Task(TaskKey::Number(TaskId(number))))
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
    fn braces_jump_from_the_tasks_to_each_history_entry_and_back() {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            walk(&mut app, KeyEvent::from(KeyCode::Char('}'))),
            [
                history_row(0),
                history_row(1),
                history_row(2),
                history_row(3)
            ]
        );
        assert_eq!(
            walk(&mut app, KeyEvent::from(KeyCode::Char('{'))),
            [
                history_row(2),
                history_row(1),
                history_row(0),
                task_row(134)
            ]
        );
        press(&mut app, DOWN);
        assert_eq!(
            press(&mut app, KeyEvent::from(KeyCode::Char('{'))),
            Some(task_row(134)),
            "from inside the tasks, to their first"
        );
    }

    #[test]
    fn down_past_the_tasks_scrolls_them_away_with_the_history() -> anyhow::Result<()> {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, DOWN);
        press(&mut app, DOWN);
        let mut terminal = Terminal::new(TestBackend::new(spacing::PANEL_MIN_SCREEN_WIDTH, 8))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Conversation::new(&app, None),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        let lines: Vec<String> = terminal
            .backend()
            .buffer()
            .content()
            .chunks(usize::from(spacing::PANEL_MIN_SCREEN_WIDTH))
            .map(|row| row.iter().map(ratatui::buffer::Cell::symbol).collect())
            .collect();
        assert!(lines[2].contains("#135 Cut the wiki"), "{lines:#?}");
        assert!(lines.iter().all(|line| !line.contains("Trim the brief")));
        assert!(lines[5].contains("PR #61"), "the cursor, clear of the edge");
        Ok(())
    }

    #[test]
    fn arrows_walk_the_tasks_then_the_history_and_back() {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            app.thread_cursor(),
            Some(&ThreadCursor::Task(TaskKey::Number(TaskId(134))))
        );
        assert_eq!(press(&mut app, UP), Some(task_row(134)));
        assert_eq!(press(&mut app, DOWN), Some(task_row(135)));
        assert_eq!(press(&mut app, DOWN), Some(history_row(0)));
        assert_eq!(press(&mut app, UP), Some(task_row(135)));
        assert_eq!(press(&mut app, DOWN), Some(history_row(0)));
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            None,
            "a merge outside Claude has no conversation"
        );
        assert_eq!(press(&mut app, DOWN), Some(history_row(1)));
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::OpenSession(SessionId("feedback".to_owned())))
        );
        press(&mut app, DOWN);
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::ToggleThreadFocus),
            "the thread's own entry gives the keys back to Claude"
        );
        press(&mut app, DOWN);
        assert_eq!(press(&mut app, DOWN), Some(history_row(3)));
    }

    /// The root of the project of [`to_test_thread`].
    fn root() -> PathBuf {
        PathBuf::from("/Users/me/Dev/whackagent")
    }

    /// #134 and #136 to test, worked on by the open thread `t`.
    fn to_test_thread() -> App {
        let link = |number: u32| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId("t".to_owned()),
            ..SessionLink::sample()
        };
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
        project.links = vec![link(134), link(136)];
        project.sessions = vec![Session {
            status: SessionStatus::Idle,
            ..session("t", "Coder Context diet")
        }];
        open_thread(project, "t")
    }

    /// Whether the first letter of the title of the task drawn at `y` in the `Tâches` panel
    /// shows `style`.
    fn row_styled(backend: &TestBackend, y: u16, style: Style) -> bool {
        let title = backend.buffer().area.width - Panel::width(backend.buffer().area.width) + 10;
        snapshot::styled(&backend.buffer()[(title, y)], style)
    }

    #[test]
    fn shift_tab_puts_the_cursor_on_the_first_task() -> anyhow::Result<()> {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        let backend = draw_thread(&app)?;
        assert!(row_styled(&backend, 2, styles::SELECTED_ROW));
        assert!(!row_styled(&backend, 3, styles::SELECTED_ROW));
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn the_nav_bar_offers_the_history_keys_on_an_entry() -> anyhow::Result<()> {
        let mut app = history_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, DOWN);
        press(&mut app, DOWN);
        let width = spacing::PANEL_MIN_SCREEN_WIDTH;
        let mut terminal = Terminal::new(TestBackend::new(width, 18))?;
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
    fn space_picks_tasks_and_tab_sends_their_step_to_the_thread() -> anyhow::Result<()> {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        press(&mut app, DOWN);
        assert_eq!(
            press(&mut app, SPACE),
            Some(Msg::ToggleSelection(root(), TaskKey::Number(TaskId(136))))
        );
        assert_eq!(app.selection_of(&root()).map(Selection::len), Some(2));
        let backend = draw_thread(&app)?;
        assert!(row_styled(&backend, 2, styles::MARKED_TITLE));
        insta::assert_snapshot!(backend);
        assert_eq!(
            tab_in_thread(&mut app),
            Some("/wa-close #134,#136".to_owned())
        );
        update(&mut app, Msg::StepSent);
        assert!(app.projects()[0].tasks[1].is_in_progress());
        assert_eq!(app.selection_of(&root()), None);
        Ok(())
    }

    /// ⇥ in the thread's tasks: the step the board takes for the same tasks sent to this
    /// thread, the command then waiting for its conversation. No session starts, the
    /// conversation stays on screen with the keys.
    fn tab_in_thread(app: &mut App) -> Option<String> {
        let tasks = &app.projects()[0].tasks;
        let step = app.selection_of(&root()).map_or_else(
            || NextStep::of(&tasks[..1]),
            |selection| NextStep::of(tasks.iter().filter(|task| selection.contains(&task.key))),
        );
        let msg = Conversation::new(app, None).on_key(TAB);
        let thread = SessionId("t".to_owned());
        assert_eq!(msg, step.map(|step| Msg::RunInThread(thread, step)));
        let flow = msg.map_or(Flow::Continue, |msg| update(app, msg));
        assert_eq!(flow, Flow::Continue, "no session starts");
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(app.thread_focus(), ThreadFocus::Conversation);
        app.command_to_send().map(str::to_owned)
    }

    #[test]
    fn tab_without_a_pick_sends_the_cursors_task_step_to_the_thread() {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(tab_in_thread(&mut app), Some("/wa-close #134".to_owned()));
        assert!(
            !app.projects()[0].tasks[0].is_in_progress(),
            "launched only once typed"
        );
        update(&mut app, Msg::StepSent);
        assert!(app.projects()[0].tasks[0].is_in_progress());
        assert_eq!(app.command_to_send(), None);
    }

    #[test]
    fn tab_waits_for_the_threads_turn_to_end() {
        let mut project = to_test_thread().projects()[0].clone();
        project.sessions[0].status = SessionStatus::Running;
        let mut app = open_thread(project, "t");
        press(&mut app, SHIFT_TAB);
        assert_eq!(Conversation::new(&app, None).on_key(TAB), None);
    }

    #[test]
    fn a_step_one_command_cant_run_is_not_offered_in_the_thread() {
        let mut project = to_test_thread().projects()[0].clone();
        project.tasks[1].state = TaskState::Todo;
        let mut app = open_thread(project, "t");
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        press(&mut app, DOWN);
        press(&mut app, SPACE);
        assert_eq!(app.selection_of(&root()).map(Selection::len), Some(2));
        assert_eq!(Conversation::new(&app, None).on_key(TAB), None);
    }

    #[test]
    fn a_command_not_typed_says_why_and_leaves_its_tasks_as_they_were() {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, TAB);
        update(
            &mut app,
            Msg::StepNotSent("terminal : broken pipe".to_owned()),
        );
        assert_eq!(app.notice(), Some("terminal : broken pipe"));
        assert_eq!(app.command_to_send(), None);
        assert!(!app.projects()[0].tasks[0].is_in_progress());
    }

    #[test]
    fn enter_on_a_task_opens_its_conversation() {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            Conversation::new(&app, None).on_key(ENTER),
            Some(Msg::OpenTask(root(), TaskKey::Number(TaskId(134))))
        );
    }

    #[test]
    fn esc_empties_the_picks_before_going_back_to_the_inbox() {
        let mut app = to_test_thread();
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        assert_eq!(press(&mut app, ESC), Some(Msg::ClearSelection(root())));
        assert_eq!(app.selection_of(&root()), None);
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(press(&mut app, ESC), Some(Msg::Detach));
        assert_eq!(app.focus(), Focus::Sessions);
    }

    #[test]
    fn the_tasks_of_a_thread_elsewhere_leave_the_board_on_its_project() {
        let mut other = Project::new("/Users/me/Dev/other");
        other.tasks = vec![Task::new(
            TaskKey::Number(TaskId(1)),
            "Elsewhere",
            TaskState::Todo,
        )];
        let thread = to_test_thread();
        let mut app = App::new(vec![other, thread.projects()[0].clone()]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        let opened = update(&mut app, Msg::OpenSession(SessionId("t".to_owned())));
        attach(&mut app, opened);
        press(&mut app, SHIFT_TAB);
        assert_eq!(
            press(&mut app, SPACE),
            Some(Msg::ToggleSelection(root(), TaskKey::Number(TaskId(134))))
        );
        assert_eq!(app.open_project().map(Project::name), Some("other"));
        assert_eq!(app.selection(), None);
        assert_eq!(app.selection_of(&root()).map(Selection::len), Some(1));
    }

    #[test]
    fn board_picks_outside_the_thread_are_dropped_when_the_tasks_take_the_keys() {
        let mut thread = to_test_thread();
        let mut project = thread.projects()[0].clone();
        project.tasks.push(Task::new(
            TaskKey::Number(TaskId(140)),
            "Elsewhere",
            TaskState::Todo,
        ));
        thread = open_thread(project, "t");
        press(&mut thread, SHIFT_TAB);
        press(&mut thread, SHIFT_TAB);
        let toggle = |number| Msg::ToggleSelection(root(), TaskKey::Number(TaskId(number)));
        update(&mut thread, toggle(140));
        update(&mut thread, toggle(136));
        press(&mut thread, SHIFT_TAB);
        let picked = thread
            .selection_of(&root())
            .map(|selection| selection.tasks().cloned().collect::<Vec<_>>());
        assert_eq!(picked, Some(vec![TaskKey::Number(TaskId(136))]));
        update(&mut thread, toggle(136));
        let step = NextStep::of(&thread.projects()[0].tasks[..1]);
        assert_eq!(
            Conversation::new(&thread, None).on_key(TAB),
            step.map(|step| Msg::RunInThread(SessionId("t".to_owned()), step)),
            "⇥ runs on the task under the cursor"
        );
        assert_eq!(press(&mut thread, ESC), Some(Msg::Detach));
    }

    #[test]
    fn tab_leaves_the_merges_of_the_picks_to_the_board() {
        let mut project = to_test_thread().projects()[0].clone();
        project.backend = Backend::Github;
        project.tasks[1] = Task {
            state: TaskState::ToClose,
            pr: Some(PullRequest {
                number: 57,
                state: PrState::Open,
                url: "https://github.com/acme/app/pull/57".to_owned(),
                merged_at: None,
            }),
            ..project.tasks[1].clone()
        };
        let mut app = open_thread(project, "t");
        press(&mut app, SHIFT_TAB);
        press(&mut app, SPACE);
        press(&mut app, DOWN);
        press(&mut app, SPACE);
        let step = NextStep::of(&app.projects()[0].tasks[..1]);
        assert_eq!(
            Conversation::new(&app, None).on_key(TAB),
            step.map(|step| Msg::RunInThread(SessionId("t".to_owned()), step))
        );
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
