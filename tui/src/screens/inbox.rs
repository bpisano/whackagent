use std::cmp::Reverse;

use chrono::{Datelike, NaiveDate};
use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::{StatefulWidget, Widget},
};

mod thread_row;

use thread_row::ThreadRow;

use super::board::NEW_CONVERSATION;
use super::thread_tasks::{Marks, TaskLine, on_task_key};
use crate::{
    app::{App, Focus, Msg, PanelRow},
    components::{Badge, Emphasis, EmptyState, List, ListLine, ListMove, Panel, Row, Scroll},
    domain::{
        Project, Session, SessionId, SessionStatus, SessionTree, Task, ThreadAction, ThreadLevel,
        ThreadPlace, today,
    },
    domain_components::state_badge,
    theme::{Tone, glyphs, spacing},
};

const TITLE: &str = "Inbox";
const RECENTS_TITLE: &str = "Récents";
const EMPTY: EmptyState = EmptyState::new("Inbox vide.").with_next(NEW_CONVERSATION);
const LOADING: EmptyState = EmptyState::new("Chargement de l'inbox…");
const TODAY: &str = "Aujourd'hui";
const YESTERDAY: &str = "Hier";
const WEEKDAYS: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
const MONTHS: [&str; 12] = [
    "janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc",
];
/// Where what happens in a thread starts: under its title, past its icon.
const DETAIL_INDENT: u16 = 1 + spacing::ICON_GAP;
/// Lines the empty inbox takes: its reason, a gap, its key.
const EMPTY_HEIGHT: u16 = 2 + spacing::SECTION_GAP;

/// One line of the inbox: a thread's title, what happens in it (its question, a task it works
/// on and the steps of its plan, else Claude's last message), each at the thread's level, a
/// blank line, the `Récents` header, a day of `Récents`, or a thread under it. A thread's title
/// carries the action it waits on the user for, if any.
#[derive(Debug, Clone, Copy)]
enum Entry<'a> {
    Gap,
    Thread(&'a Project, &'a Session, ThreadLevel, Option<ThreadAction>),
    Question(&'a Session),
    Message(&'a Session, ThreadLevel),
    Task(&'a Project, &'a Session, TaskLine<'a>, ThreadLevel),
    Recents { count: usize, unfolded: bool },
    Day(NaiveDate),
    Archived(&'a Project, &'a Session),
}

/// A top thread of the inbox with what ranks it.
struct RankedThread<'a> {
    level: ThreadLevel,
    action: Option<ThreadAction>,
    status: SessionStatus,
    project: &'a Project,
    session: &'a Session,
}

/// What the inbox does with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelKey {
    /// The inbox takes the key, asking for this message if any.
    Taken(Option<Msg>),
    /// The inbox leaves the key to the board.
    Passed,
}

/// Every project's threads of today, and those still waiting on the user or working: those
/// waiting first, the most urgent action first, then running, then the rest by last activity,
/// two blank lines between two levels. At rest since before today or archived, a thread folds
/// under `Récents` at the bottom, by day.
///
/// Drawn as a [`StatefulWidget`], it scrolls from where it was, only to keep the cursor clear of
/// the edges.
#[derive(Debug, Clone, Copy)]
pub struct Inbox<'a> {
    app: &'a App,
    today: NaiveDate,
}

impl<'a> Inbox<'a> {
    /// The inbox of `app`, today.
    #[must_use]
    pub fn new(app: &'a App) -> Self {
        Self {
            app,
            today: today(),
        }
    }

    /// The same inbox on `today`.
    #[cfg(test)]
    const fn on(self, today: NaiveDate) -> Self {
        Self { today, ..self }
    }

    /// What the inbox does with `key` while it has the focus. `↑↓` walk the threads and the
    /// tasks under them, `{` `}` jump from thread to thread. `x` archives the picked threads,
    /// else the one under the cursor, never from `Récents`. On a task, `espace`, `⇥` and `↵`
    /// as in its thread's panel.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> PanelKey {
        let entries = self.entries();
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = self.cursor(&rows);
        if let Some(to) = ListMove::from_key(key) {
            let moved = cursor
                .and_then(|cursor| list(&entries).moved(cursor, to).cloned())
                .map(Msg::SelectPanel);
            return PanelKey::Taken(match to {
                ListMove::Up => Some(moved.unwrap_or(Msg::Focus(Focus::Projects))),
                ListMove::Down | ListMove::SectionUp | ListMove::SectionDown => moved,
            });
        }
        let at = entries
            .iter()
            .position(|entry| cursor.is_some_and(|cursor| row(entry).as_ref() == Some(cursor)));
        let under = at.and_then(|at| entries.get(at));
        let root = under.and_then(root);
        let under_task = under.and_then(task);
        let picked = self.app.picked_sessions();
        let hide = |ids: Vec<SessionId>| {
            let (above, below) = entries.split_at(at.unwrap_or_default());
            let next = below
                .iter()
                .chain(above.iter().rev())
                .filter_map(self::root)
                .find(|id| !ids.contains(id))
                .map(|id| PanelRow::Session(id.clone()));
            Msg::HideSessions(ids, next)
        };
        let msg = match key.code {
            KeyCode::Left | KeyCode::Char('h') => Some(Msg::Focus(Focus::Board)),
            KeyCode::Right | KeyCode::Char('l') => None,
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Tab if under_task.is_some() => {
                under_task.and_then(|(project, session, task)| {
                    on_task_key(self.app, project, session, task, key.code)
                })
            }
            KeyCode::Esc if picked.is_empty() && under_task.is_some() => {
                under_task.and_then(|(project, _, _)| {
                    let root = project.root();
                    self.app
                        .selection_of(root)
                        .map(|_| Msg::ClearSelection(root.to_path_buf()))
                })
            }
            KeyCode::Enter => match under {
                Some(Entry::Recents { .. }) => Some(Msg::ToggleRecents),
                Some(entry) => session(entry).map(|session| Msg::OpenSession(session.id.clone())),
                None => None,
            },
            KeyCode::Char(' ') => root.cloned().map(Msg::ToggleSessionSelection),
            KeyCode::Esc if !picked.is_empty() => Some(Msg::ClearSessionSelection),
            KeyCode::Char('x') if root.is_some() && !picked.is_empty() => {
                Some(hide(picked.iter().cloned().collect()))
            }
            KeyCode::Char('x') => root.map(|root| hide(vec![root.clone()])),
            _ => return PanelKey::Passed,
        };
        PanelKey::Taken(msg)
    }

    /// The task under the cursor while the inbox has the keys, with its project and thread,
    /// none on any other row.
    #[must_use]
    pub fn cursor_task(&self) -> Option<(&'a Project, &'a Session, &'a Task)> {
        if self.app.focus() != Focus::Sessions {
            return None;
        }
        let entries = self.entries();
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = self.cursor(&rows)?;
        entries
            .iter()
            .find(|entry| row(entry).as_ref() == Some(cursor))
            .and_then(task)
    }

    /// The thread the inbox lists first, none while it lists none. `Récents` don't count.
    #[must_use]
    pub fn top_session(&self) -> Option<&'a SessionId> {
        self.entries().iter().find_map(root)
    }

    /// Threads of the inbox, ranked, each followed by what happens in it, a blank line between
    /// two of a level, two between levels. Then the `Récents` header, and once unfolded the
    /// threads under it by day, newest first. A new request left without a message is in none.
    fn entries(self) -> Vec<Entry<'a>> {
        let mut threads: Vec<RankedThread> = self
            .app
            .projects()
            .iter()
            .flat_map(|project| {
                project
                    .sessions
                    .iter()
                    .filter(|session| {
                        !has_parent_in(session, project) && !self.app.is_dropped(session)
                    })
                    .map(move |session| {
                        let status = SessionTree::of(session, &project.sessions).status();
                        let action =
                            ThreadAction::of(project, session, status, self.app.thread_events());
                        RankedThread {
                            level: ThreadLevel::waiting_on(action, status),
                            action,
                            status,
                            project,
                            session,
                        }
                    })
            })
            .collect();
        threads.sort_by_cached_key(|thread| {
            (
                thread.level,
                thread.action,
                thread.status,
                Reverse(
                    (thread.status == SessionStatus::Idle).then_some(thread.session.last_active),
                ),
                thread.project.name().to_lowercase(),
                thread.project.session_title(thread.session).into_owned(),
            )
        });
        let mut entries = Vec::new();
        let mut recents = Vec::new();
        let mut shown_level = None;
        for RankedThread {
            level,
            action,
            project,
            session,
            ..
        } in threads
        {
            let archived = self.app.hidden().contains(&session.id);
            match ThreadPlace::of(session, level, archived, self.today) {
                ThreadPlace::Recents(day) => recents.push((day, project, session)),
                ThreadPlace::Inbox => {
                    if shown_level.is_some_and(|shown| shown != level) {
                        entries.push(Entry::Gap);
                    }
                    if shown_level.is_some() {
                        entries.push(Entry::Gap);
                    }
                    shown_level = Some(level);
                    entries.push(Entry::Thread(project, session, level, action));
                    entries.extend(details(project, session, level));
                }
            }
        }
        if recents.is_empty() {
            return entries;
        }
        if !entries.is_empty() {
            entries.extend([Entry::Gap, Entry::Gap]);
        }
        let unfolded = self.app.is_recents_unfolded();
        entries.push(Entry::Recents {
            count: recents.len(),
            unfolded,
        });
        if unfolded {
            recents.sort_by_key(|(day, _, session)| Reverse((*day, session.last_active)));
            let mut shown_day = None;
            for (day, project, session) in recents {
                if shown_day != Some(day) {
                    entries.push(Entry::Day(day));
                    shown_day = Some(day);
                }
                entries.push(Entry::Archived(project, session));
            }
        }
        entries
    }

    /// The row under the cursor: the one picked while it is still listed, else the first.
    fn cursor(self, rows: &[PanelRow]) -> Option<&PanelRow> {
        let picked = self.app.panel_cursor();
        rows.iter()
            .find(|row| Some(*row) == picked)
            .or_else(|| rows.first())
    }

    /// How the title of the thread `root` stands out while some threads are picked.
    fn emphasis(self, root: &SessionId) -> Emphasis {
        let picked = self.app.picked_sessions();
        if picked.is_empty() {
            Emphasis::Plain
        } else if picked.contains(root) {
            Emphasis::Marked
        } else {
            Emphasis::Muted
        }
    }

    /// `Aujourd'hui`, `Hier`, else the weekday and date, such as `Lun 7 déc`.
    fn day_label(self, day: NaiveDate) -> String {
        if day == self.today {
            return TODAY.to_owned();
        }
        if self.today.pred_opt() == Some(day) {
            return YESTERDAY.to_owned();
        }
        let weekday = WEEKDAYS[day.weekday().num_days_from_monday() as usize];
        let month = MONTHS[day.month0() as usize];
        format!("{weekday} {} {month}", day.day())
    }

    fn render_entry(self, entry: &Entry, selected: bool, area: Rect, buf: &mut Buffer) {
        let frame = self.app.frame();
        let [_, detail] =
            Layout::horizontal([Constraint::Length(DETAIL_INDENT), Constraint::Fill(1)])
                .areas(area);
        match *entry {
            Entry::Thread(project, session, level, action) => {
                ThreadRow::new(session, project, self.app.hue(project).color(), selected)
                    .at(level)
                    .waiting_on(action, frame)
                    .with_emphasis(self.emphasis(&session.id))
                    .render(area, buf);
            }
            Entry::Question(session) => {
                let question = session.question.as_deref().unwrap_or_default();
                let row = Row::new(state_badge::question(frame), question)
                    .flush()
                    .tight()
                    .with_title_tone(Tone::Question);
                Widget::render(row, detail, buf);
            }
            Entry::Message(session, level) => {
                let message = session.last_message.as_deref().unwrap_or_default();
                let icon = match session.status {
                    SessionStatus::Question => state_badge::question(frame),
                    SessionStatus::Blocked => state_badge::BLOCKED,
                    SessionStatus::Running => state_badge::running(frame),
                    SessionStatus::Idle => state_badge::READY,
                };
                let tone = match level {
                    ThreadLevel::Attention => Tone::Normal,
                    ThreadLevel::Running | ThreadLevel::Idle => Tone::Dim,
                };
                let row = Row::new(icon, message)
                    .flush()
                    .tight()
                    .with_title_tone(tone);
                Widget::render(row, detail, buf);
                fade_at_rest(level, detail, buf);
            }
            Entry::Task(project, _, line, level) => {
                let marks = Marks {
                    cursor: match line {
                        TaskLine::Task(task, _) if selected => Some(&task.key),
                        _ => None,
                    },
                    selection: self.app.selection_of(project.root()),
                };
                line.render(detail, frame, level, marks, buf);
                fade_at_rest(level, detail, buf);
            }
            Entry::Recents { count, unfolded } => {
                let glyph = if unfolded {
                    glyphs::UNFOLDED
                } else {
                    glyphs::FOLDED
                };
                let title = format!("{RECENTS_TITLE} {count}");
                let header = Row::new(Badge::new(glyph, Tone::Dim), &title)
                    .flush()
                    .with_title_tone(Tone::Dim);
                let header = if selected { header.selected() } else { header };
                Widget::render(header, area, buf);
            }
            Entry::Day(day) => Span::styled(self.day_label(day), Tone::Dim).render(detail, buf),
            Entry::Archived(project, session) => {
                ThreadRow::new(session, project, self.app.hue(project).color(), selected)
                    .archived()
                    .render(detail, buf);
            }
            Entry::Gap => {}
        }
    }
}

impl StatefulWidget for Inbox<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        let panel = Panel::new(TITLE);
        panel.render(area, buf);
        let mut inner = panel.inner(area);
        if self.app.is_loading() {
            LOADING.render(inner, buf);
            return;
        }
        let entries = self.entries();
        if !entries
            .iter()
            .any(|entry| matches!(entry, Entry::Thread(..)))
        {
            let [empty, _, rest] = Layout::vertical([
                Constraint::Length(EMPTY_HEIGHT),
                Constraint::Length(spacing::SECTION_GAP),
                Constraint::Fill(1),
            ])
            .areas(inner);
            EMPTY.render(empty, buf);
            inner = rest;
        }
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = (self.app.focus() == Focus::Sessions)
            .then(|| self.cursor(&rows))
            .flatten();
        let is_cursor =
            |entry: &Entry| cursor.is_some_and(|cursor| row(entry).as_ref() == Some(cursor));
        let list = list(&entries);
        let mut page = list.page(inner);
        for (entry, y) in entries.iter().zip(0..) {
            let slot = Rect::new(inner.x, y, inner.width, 1);
            self.render_entry(entry, is_cursor(entry), slot, &mut page);
        }
        list.viewport(page, Vec::new(), cursor)
            .show(inner, buf, scroll);
    }
}

/// What happens in the thread of `session`, at its `level`: its question while it asks, then
/// the tasks it works on, each coded one with the steps left in its plan. Neither → Claude's
/// last message.
fn details<'a>(project: &'a Project, session: &'a Session, level: ThreadLevel) -> Vec<Entry<'a>> {
    let mut details = Vec::new();
    if session.status == SessionStatus::Question && session.question.is_some() {
        details.push(Entry::Question(session));
    }
    details.extend(
        TaskLine::of(project, session)
            .into_iter()
            .map(|line| Entry::Task(project, session, line, level)),
    );
    if details.is_empty() && session.last_message.is_some() {
        details.push(Entry::Message(session, level));
    }
    details
}

/// Draws `area` in the faintest gray, glyphs too, while its thread rests at `level`.
fn fade_at_rest(level: ThreadLevel, area: Rect, buf: &mut Buffer) {
    if level == ThreadLevel::Idle {
        buf.set_style(area, Tone::Faint);
    }
}

/// The inbox line by line, its threads as sections: blank lines around them.
fn list(entries: &[Entry]) -> List<PanelRow> {
    List::new(
        entries
            .iter()
            .map(|entry| match (entry, row(entry)) {
                (Entry::Gap, _) => ListLine::Blank,
                (_, Some(row)) => ListLine::Row(row),
                (_, None) => ListLine::Text,
            })
            .collect(),
    )
}

/// The thread `entry` titles, in the inbox or under `Récents`.
fn session<'a>(entry: &Entry<'a>) -> Option<&'a Session> {
    match entry {
        Entry::Thread(_, session, ..) | Entry::Archived(_, session) => Some(*session),
        _ => None,
    }
}

/// The row the cursor stands on at `entry`: a thread's title, a task it works on, or the
/// `Récents` header.
fn row(entry: &Entry) -> Option<PanelRow> {
    match entry {
        Entry::Recents { .. } => Some(PanelRow::Recents),
        Entry::Task(_, session, TaskLine::Task(task, _), _) => {
            Some(PanelRow::Task(session.id.clone(), task.key.clone()))
        }
        _ => session(entry).map(|session| PanelRow::Session(session.id.clone())),
    }
}

/// The task `entry` shows on a row of its own, with its project and thread, none for a plan
/// step or any other line.
fn task<'a>(entry: &Entry<'a>) -> Option<(&'a Project, &'a Session, &'a Task)> {
    match entry {
        Entry::Task(project, session, TaskLine::Task(task, _), _) => {
            Some((*project, *session, *task))
        }
        _ => None,
    }
}

/// The inbox thread `entry` titles, what `x` archives. None in `Récents`.
fn root<'a>(entry: &Entry<'a>) -> Option<&'a SessionId> {
    match entry {
        Entry::Thread(_, session, ..) => Some(&session.id),
        _ => None,
    }
}

/// Whether `session` is an agent of another session listed in `project`.
fn has_parent_in(session: &Session, project: &Project) -> bool {
    session.parent.as_ref().is_some_and(|parent| {
        project
            .sessions
            .iter()
            .any(|candidate| &candidate.id == parent)
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{
        app::{Flow, Mode, update},
        components::snapshot::styled,
        domain::{
            AgentId, AutopilotProgress, LinkEvent, Plan, Selection, SessionKind, SessionLink,
            SessionTarget, StateChange, Task, TaskId, TaskKey, TaskState, TitleSource,
            testing::{noon, today},
        },
        screens::{ActiveScreen, ScreenState},
        theme::{colors, styles},
    };
    use chrono::Days;
    use ratatui::{
        Terminal, backend::TestBackend, buffer::Cell, crossterm::event::KeyModifiers,
        style::Modifier,
    };
    use std::time::{Duration, UNIX_EPOCH};

    fn session(id: &str, title: &str, status: SessionStatus) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            title: title.to_owned(),
            status,
            last_active: noon(0),
            ..Session::sample()
        }
    }

    fn inbox(app: &App) -> Inbox<'_> {
        Inbox::new(app).on(today())
    }

    fn draw(app: &App, height: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(44, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(inbox(app), frame.area(), &mut Scroll::default());
        })?;
        Ok(terminal.backend().clone())
    }

    fn press(app: &App, code: KeyCode) -> PanelKey {
        inbox(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn press_and_apply(app: &mut App, code: KeyCode) {
        if let PanelKey::Taken(Some(msg)) = press(app, code) {
            update(app, msg);
        }
    }

    fn line(backend: &TestBackend, y: u16) -> String {
        (0..backend.buffer().area.width)
            .map(|x| backend.buffer()[(x, y)].symbol())
            .collect()
    }

    #[test]
    fn a_new_request_left_without_a_message_is_listed_nowhere() -> anyhow::Result<()> {
        let job = SessionId("5f0c1d2e".to_owned()).job();
        let empty = Session {
            job: Some(job.clone()),
            title_source: TitleSource::Folder,
            ..session("5f0c1d2e-255f", "weathr", SessionStatus::Running)
        };
        let kept = session("c", "App crash at launch", SessionStatus::Idle);
        let project = |sessions: Vec<Session>| {
            let mut project = Project::new("/Users/me/Dev/weathr");
            project.sessions = sessions;
            project
        };
        let mut app = App::new(vec![project(vec![empty.clone(), kept.clone()])]);
        let Flow::Open(target) = update(&mut app, Msg::NewConversation) else {
            anyhow::bail!("a new request opens a conversation");
        };
        update(&mut app, Msg::Attached { target, job });
        update(&mut app, Msg::Detach);
        assert_eq!(inbox(&app).top_session(), Some(&kept.id));
        let ended = Session {
            job: None,
            ended: true,
            status: SessionStatus::Idle,
            last_active: noon(1),
            ..empty
        };
        update(&mut app, Msg::Projects(vec![project(vec![ended, kept])]));
        let backend = draw(&app, 8)?;
        let text: String = (0..8).map(|y| line(&backend, y)).collect();
        assert!(!text.contains("Récents"));
        Ok(())
    }

    /// An autopilot coding #12, #13 delivered, #14 blocked, and a grill asking a question.
    fn whackagent() -> App {
        let link = |number: u32, agent: &str, event: LinkEvent, minutes: u64| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId("p".to_owned()),
            agent: Some(AgentId(agent.to_owned())),
            event,
            at: UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        };
        let step = |title: &str, done: bool| crate::domain::PlanStep {
            title: title.to_owned(),
            done,
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            Task {
                plan: Some(Plan {
                    steps: vec![
                        step("Session data", true),
                        step("Inbox panel", false),
                        step("Récents", false),
                    ],
                    current: Some(1),
                }),
                ..task(12, "Add TUI inbox", TaskState::Coding)
            },
            task(13, "Link sessions", TaskState::ToTest),
            task(14, "Show batch tasks", TaskState::Todo),
        ];
        project.links = vec![
            link(12, "i12", LinkEvent::Claim, 1),
            link(13, "i13", LinkEvent::Claim, 2),
            link(14, "i14", LinkEvent::Claim, 3),
            link(13, "i13", LinkEvent::Release, 4),
            link(14, "i14", LinkEvent::Release, 5),
        ];
        project.sessions = vec![
            Session {
                autopilot: Some(AutopilotProgress {
                    done: 1,
                    total: 3,
                    since: UNIX_EPOCH,
                }),
                kind: SessionKind::Code,
                ..session("p", "Coder Context diet", SessionStatus::Running)
            },
            Session {
                kind: SessionKind::Grill,
                question: Some("Un fil reste-t-il s'il attend ?".to_owned()),
                ..session("g", "Inbox TUI", SessionStatus::Question)
            },
        ];
        App::new(vec![project])
    }

    #[test]
    fn a_question_comes_first_then_the_autopilot_with_its_tasks() -> anyhow::Result<()> {
        let backend = draw(&whackagent(), 12)?;
        insta::assert_snapshot!(backend);
        assert!(line(&backend, 2).contains(glyphs::QUESTION));
        assert_eq!(backend.buffer()[(6, 3)].fg, colors::QUESTION);
        assert!(line(&backend, 6).contains(glyphs::CODE));
        assert!(line(&backend, 6).contains("whackagent"));
        Ok(())
    }

    #[test]
    fn a_question_sits_on_top_bright_its_icon_pulsing() -> anyhow::Result<()> {
        let mut app = whackagent();
        let before = draw(&app, 12)?;
        update(&mut app, Msg::Tick);
        let after = draw(&app, 12)?;
        let icon = |backend| cell(backend, 2, glyphs::QUESTION).map(|cell| cell.fg);
        assert_eq!(icon(&before), Some(colors::QUESTION));
        assert_ne!(icon(&after), icon(&before));
        let title = cell(&before, 2, "Inbox TUI");
        assert!(title.is_some_and(|cell| cell.modifier.contains(Modifier::BOLD)));
        Ok(())
    }

    #[test]
    fn a_coded_task_shows_the_steps_left_without_a_bar() -> anyhow::Result<()> {
        let backend = draw(&whackagent(), 12)?;
        let text: String = (0..12).map(|y| line(&backend, y)).collect();
        assert!(text.contains(&format!(
            "{} {} Inbox panel",
            glyphs::TREE_BRANCH,
            glyphs::PLAN_CURRENT
        )));
        assert!(text.contains(&format!("{}   Récents", glyphs::TREE_LAST)));
        assert!(!text.contains("Session data"));
        assert!(!text.contains(glyphs::PLAN_DONE));
        Ok(())
    }

    #[test]
    fn an_idle_thread_shows_its_last_message_all_faint() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.sessions = vec![Session {
            last_message: Some("Force unwrap on the missing API key".to_owned()),
            ..session("c", "App crash at launch", SessionStatus::Idle)
        }];
        let backend = draw(&App::new(vec![project]), 6)?;
        insta::assert_snapshot!(backend);
        assert!(line(&backend, 2).contains(glyphs::REQUEST));
        assert_all_faint(&backend, &[2, 3]);
        Ok(())
    }

    /// Session `by` moved task `number` from `from` to `to`.
    fn moved(number: u32, by: &str, from: TaskState, to: TaskState) -> SessionLink {
        SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(by.to_owned()),
            event: LinkEvent::State,
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            ..SessionLink::sample()
        }
    }

    /// Session `by` only shows task `number`, moving nothing.
    fn shown(number: u32, by: &str) -> SessionLink {
        SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(by.to_owned()),
            event: LinkEvent::Open,
            ..SessionLink::sample()
        }
    }

    fn task(number: u32, title: &str, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, state)
    }

    /// A thread that left a task to test, two running, one at rest.
    fn levels() -> App {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.tasks = vec![
            task(7, "Cache forecasts", TaskState::ToTest),
            task(8, "Dark mode", TaskState::Coding),
        ];
        project.links = vec![
            moved(7, "test", TaskState::Coding, TaskState::ToTest),
            moved(8, "code", TaskState::Todo, TaskState::Coding),
        ];
        project.sessions = vec![
            Session {
                last_message: Some("Done for today".to_owned()),
                ..session("rest", "Why the crash", SessionStatus::Idle)
            },
            Session {
                last_message: Some("Reading the logs".to_owned()),
                ..session("ask", "Slow launch", SessionStatus::Running)
            },
            session("code", "Code dark mode", SessionStatus::Running),
            session("test", "Code forecasts", SessionStatus::Idle),
        ];
        App::new(vec![project])
    }

    #[test]
    fn attention_comes_first_then_running_then_rest_two_lines_apart() -> anyhow::Result<()> {
        let app = levels();
        assert_eq!(threads(&app), ["test", "code", "ask", "rest"]);
        let backend = draw(&app, 16)?;
        insta::assert_snapshot!(backend);
        let fg = |y, text| cell(&backend, y, text).map(|cell| cell.fg);
        let attention = cell(&backend, 2, "Code forecasts");
        assert_eq!(attention.map(|cell| cell.fg), Some(colors::FOREGROUND));
        assert!(attention.is_some_and(|cell| cell.modifier.contains(Modifier::BOLD)));
        assert_eq!(fg(2, glyphs::TO_TEST), Some(colors::SUCCESS));
        assert_eq!(fg(3, "Cache"), Some(colors::FOREGROUND));
        let hue = app.hue(&app.projects()[0]).color();
        assert_eq!(fg(2, "weathr"), Some(hue));
        assert_eq!(fg(6, "Code dark mode"), Some(colors::DIM));
        assert_eq!(fg(6, "weathr"), Some(hue));
        assert_eq!(fg(7, "Dark"), Some(colors::DIM));
        assert_eq!(fg(10, "⠋"), Some(colors::RUNNING));
        assert_eq!(fg(10, "Reading"), Some(colors::DIM));
        for (y, text) in [(13, "Why"), (13, "weathr"), (14, "○"), (14, "Done")] {
            assert_eq!(fg(y, text), Some(colors::FAINT), "{text}");
        }
        for y in [4, 5, 8, 11, 12] {
            assert!(
                line(&backend, y).trim_start_matches('┆').trim().is_empty(),
                "{y}"
            );
        }
        Ok(())
    }

    /// The level and action of the thread `id` in the inbox, none when it isn't listed there.
    fn level(app: &App, id: &str) -> Option<(ThreadLevel, Option<ThreadAction>)> {
        inbox(app).entries().iter().find_map(|entry| match entry {
            Entry::Thread(_, session, level, action) if session.id.0 == id => {
                Some((*level, *action))
            }
            _ => None,
        })
    }

    /// Every glyph of lines `ys` is in the faintest gray.
    fn assert_all_faint(backend: &TestBackend, ys: &[u16]) {
        for x in 2..42 {
            for &y in ys {
                let cell = &backend.buffer()[(x, y)];
                if cell.symbol() != " " {
                    assert_eq!(cell.fg, colors::FAINT, "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn an_autopilot_that_left_its_tasks_to_test_goes_on_top() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![task(13, "Link sessions", TaskState::ToTest)];
        project.links = vec![SessionLink {
            agent: Some(AgentId("i13".to_owned())),
            ..moved(13, "p", TaskState::Coding, TaskState::ToTest)
        }];
        project.sessions = vec![
            Session {
                autopilot: Some(AutopilotProgress {
                    done: 1,
                    total: 1,
                    since: UNIX_EPOCH,
                }),
                kind: SessionKind::Code,
                ..session("p", "Coder Context diet", SessionStatus::Idle)
            },
            session("r", "Slow launch", SessionStatus::Running),
        ];
        let app = App::new(vec![project]);
        assert_eq!(threads(&app), ["p", "r"]);
        let backend = draw(&app, 10)?;
        assert_eq!(
            cell(&backend, 2, glyphs::TO_TEST).map(|cell| cell.fg),
            Some(colors::SUCCESS)
        );
        let title = cell(&backend, 2, "Coder Context diet");
        assert!(title.is_some_and(|cell| cell.modifier.contains(Modifier::BOLD)));
        Ok(())
    }

    #[test]
    fn a_grill_that_left_its_task_todo_waits_until_it_is_coded() -> anyhow::Result<()> {
        let grill = |state: TaskState| {
            let mut project = Project::new("/Users/me/Dev/whackagent");
            project.tasks = vec![task(20, "Inbox highlight", state)];
            project.links = vec![moved(20, "g", TaskState::Grilling, TaskState::Todo)];
            project.sessions = vec![
                Session {
                    kind: SessionKind::Grill,
                    ..session("g", "wa-task inbox", SessionStatus::Idle)
                },
                session("r", "Slow launch", SessionStatus::Running),
            ];
            App::new(vec![project])
        };
        let todo = grill(TaskState::Todo);
        assert_eq!(threads(&todo), ["g", "r"]);
        assert!(line(&draw(&todo, 10)?, 2).contains(glyphs::READY));
        let coding = grill(TaskState::Coding);
        assert_eq!(threads(&coding), ["r", "g"]);
        assert_eq!(level(&coding, "g"), Some((ThreadLevel::Idle, None)));
        Ok(())
    }

    #[test]
    fn a_thread_showing_a_task_it_did_not_move_stays_dim() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![task(7, "Cache forecasts", TaskState::ToTest)];
        project.links = vec![
            moved(7, "code", TaskState::Coding, TaskState::ToTest),
            shown(7, "test"),
        ];
        project.sessions = vec![session("test", "Test branch", SessionStatus::Idle)];
        let app = App::new(vec![project]);
        assert_eq!(level(&app, "test"), Some((ThreadLevel::Idle, None)));
        assert_all_faint(&draw(&app, 6)?, &[2, 3]);
        Ok(())
    }

    #[test]
    fn several_tasks_left_show_the_most_urgent_badge() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            task(1, "Grill", TaskState::Todo),
            task(2, "Code", TaskState::ToTest),
            task(3, "Review", TaskState::ToClose),
        ];
        project.links = vec![
            moved(1, "s", TaskState::Grilling, TaskState::Todo),
            moved(2, "s", TaskState::Coding, TaskState::ToTest),
            moved(3, "s", TaskState::ToTest, TaskState::ToClose),
        ];
        project.sessions = vec![session("s", "Sprint", SessionStatus::Idle)];
        let app = App::new(vec![project]);
        assert_eq!(
            level(&app, "s"),
            Some((ThreadLevel::Attention, Some(ThreadAction::ToClose)))
        );
        assert!(line(&draw(&app, 8)?, 2).contains(glyphs::TO_CLOSE));
        Ok(())
    }

    #[test]
    fn a_thread_whose_task_merged_rests_all_faint() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![task(7, "Cache forecasts", TaskState::Done)];
        project.links = vec![moved(7, "code", TaskState::Coding, TaskState::ToTest)];
        project.sessions = vec![session("code", "Code forecasts", SessionStatus::Idle)];
        let app = App::new(vec![project]);
        assert_eq!(level(&app, "code"), Some((ThreadLevel::Idle, None)));
        assert_all_faint(&draw(&app, 6)?, &[2, 3]);
        Ok(())
    }

    #[test]
    fn a_task_to_test_from_yesterday_stays_on_top_an_idle_thread_folds() {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.tasks = vec![task(7, "Cache forecasts", TaskState::ToTest)];
        project.links = vec![moved(7, "t", TaskState::Coding, TaskState::ToTest)];
        project.sessions = vec![
            Session {
                last_active: noon(1),
                ..session("t", "Code forecasts", SessionStatus::Idle)
            },
            Session {
                last_active: noon(1),
                ..session("y", "Why the crash", SessionStatus::Idle)
            },
        ];
        let app = App::new(vec![project]);
        assert_eq!(threads(&app), ["t"]);
        assert!(inbox(&app).entries().iter().any(|entry| matches!(
            entry,
            Entry::Recents {
                count: 1,
                unfolded: false
            }
        )));
    }

    #[test]
    fn a_selected_running_thread_keeps_its_project_color() -> anyhow::Result<()> {
        let mut app = levels();
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::FocusSession(SessionId("code".to_owned())));
        let backend = draw(&app, 16)?;
        let project = cell(&backend, 6, "weathr");
        assert_eq!(project.map(|cell| cell.bg), Some(colors::SELECTION));
        assert_eq!(
            project.map(|cell| cell.fg),
            Some(app.hue(&app.projects()[0]).color())
        );
        Ok(())
    }

    /// The first cell of `text` on line `y`, none when the line doesn't show it.
    fn cell<'b>(backend: &'b TestBackend, y: u16, text: &str) -> Option<&'b Cell> {
        let buffer = backend.buffer();
        let width = buffer.area.width;
        (0..width)
            .find(|&x| {
                text.chars()
                    .zip(x..width)
                    .all(|(letter, at)| buffer[(at, y)].symbol() == letter.to_string())
            })
            .map(|x| &buffer[(x, y)])
    }

    #[test]
    fn a_created_task_shows_under_its_request() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(42)),
            "Add TUI inbox",
            TaskState::Draft,
        )];
        project.links = vec![SessionLink {
            task: TaskKey::Number(TaskId(42)),
            event: LinkEvent::Create,
            ..SessionLink::sample()
        }];
        project.sessions = vec![session("s1", "Draft an inbox", SessionStatus::Idle)];
        let app = App::new(vec![project]);
        let entries = inbox(&app).entries();
        assert!(entries.iter().any(
            |entry| matches!(entry, Entry::Task(_, _, TaskLine::Task(task, None), _) if task.title == "Add TUI inbox")
        ));
    }

    #[test]
    fn says_it_is_empty_and_offers_n() -> anyhow::Result<()> {
        let backend = draw(&App::new(vec![Project::new("/repo")]), 6)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn n_starts_a_request_from_the_board() {
        assert_eq!(press(&whackagent(), KeyCode::Char('n')), PanelKey::Passed);
    }

    /// Today a finished thread, yesterday two, three days ago one: those before today fold under
    /// `Récents`.
    fn week() -> App {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.sessions = vec![
            session("t", "Today's fix", SessionStatus::Idle),
            Session {
                last_active: noon(1),
                ..session("y1", "Cache des prévisions", SessionStatus::Idle)
            },
            Session {
                last_active: noon(1),
                ..session("y2", "Pourquoi le crash", SessionStatus::Question)
            },
            Session {
                last_active: noon(3),
                ..session("old", "Ajouter le mode sombre", SessionStatus::Idle)
            },
        ];
        App::new(vec![project])
    }

    fn threads(app: &App) -> Vec<String> {
        inbox(app)
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                Entry::Thread(_, session, ..) => Some(session.id.0.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn finished_threads_from_before_today_fold_under_recents() -> anyhow::Result<()> {
        let app = week();
        assert_eq!(threads(&app), ["y2", "t"]);
        insta::assert_snapshot!(draw(&app, 10)?);
        Ok(())
    }

    #[test]
    fn unfolded_recents_group_by_day() -> anyhow::Result<()> {
        let mut app = week();
        update(&mut app, Msg::SelectPanel(PanelRow::Recents));
        press_and_apply(&mut app, KeyCode::Enter);
        let entries = inbox(&app).entries();
        let days: Vec<NaiveDate> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Day(day) => Some(*day),
                _ => None,
            })
            .collect();
        assert_eq!(days, [today() - Days::new(1), today() - Days::new(3)]);
        insta::assert_snapshot!(draw(&app, 13)?);
        Ok(())
    }

    #[test]
    fn x_archives_the_thread_under_recents() {
        let mut app = week();
        update(
            &mut app,
            Msg::SelectPanel(PanelRow::Session(SessionId("t".to_owned()))),
        );
        press_and_apply(&mut app, KeyCode::Char('x'));
        assert_eq!(threads(&app), ["y2"]);
        assert!(app.hidden().contains(&SessionId("t".to_owned())));
    }

    /// Three threads running today, in the inbox's order.
    fn three_threads() -> (App, Vec<String>) {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = ["a", "b", "c"]
            .map(|id| session(id, &format!("Thread {id}"), SessionStatus::Running))
            .into();
        let app = App::new(vec![project]);
        let order = threads(&app);
        assert_eq!(order.len(), 3, "{order:?}");
        (app, order)
    }

    fn thread_row(id: &str) -> PanelRow {
        PanelRow::Session(SessionId(id.to_owned()))
    }

    fn hide_at(app: &mut App, id: &str) {
        update(app, Msg::SelectPanel(thread_row(id)));
        press_and_apply(app, KeyCode::Char('x'));
    }

    /// Threads `a` on #134 and #136 to test, and `b` on #140 to test, in that order, the inbox
    /// beside the board with the keys.
    fn threads_with_tasks() -> App {
        let link = |number: u32, session: &str| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(session.to_owned()),
            ..SessionLink::sample()
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            task(134, "Trim the brief", TaskState::ToTest),
            task(136, "Cut the README", TaskState::ToTest),
            task(140, "Drop the wiki", TaskState::ToTest),
        ];
        project.links = vec![link(134, "a"), link(136, "a"), link(140, "b")];
        project.sessions = ["a", "b"]
            .map(|id| session(id, &format!("Thread {id}"), SessionStatus::Running))
            .into();
        focused(vec![project])
    }

    /// [`threads_with_tasks`], both threads done with their turn, in the background.
    fn idle_threads_with_tasks() -> App {
        let mut projects = threads_with_tasks().projects().to_vec();
        for session in &mut projects[0].sessions {
            session.status = SessionStatus::Idle;
            session.job = Some(session.id.job());
        }
        focused(projects)
    }

    /// `projects` on a screen wide enough for the inbox, which has the keys.
    fn focused(projects: Vec<Project>) -> App {
        let mut app = App::new(projects);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        app
    }

    fn task_row(id: &str, number: u32) -> PanelRow {
        PanelRow::Task(SessionId(id.to_owned()), TaskKey::Number(TaskId(number)))
    }

    fn cursor_after(app: &mut App, codes: &[KeyCode]) -> Option<PanelRow> {
        for &code in codes {
            press_and_apply(app, code);
        }
        app.panel_cursor().cloned()
    }

    fn root_of_tasks() -> PathBuf {
        PathBuf::from("/Users/me/Dev/whackagent")
    }

    #[test]
    fn arrows_walk_the_threads_and_their_tasks() {
        let mut app = threads_with_tasks();
        assert_eq!(threads(&app), ["a", "b"]);
        let (up, down) = (KeyCode::Up, KeyCode::Down);
        assert_eq!(cursor_after(&mut app, &[down]), Some(task_row("a", 134)));
        assert_eq!(cursor_after(&mut app, &[down]), Some(task_row("a", 136)));
        assert_eq!(cursor_after(&mut app, &[down]), Some(thread_row("b")));
        assert_eq!(cursor_after(&mut app, &[down]), Some(task_row("b", 140)));
        assert_eq!(cursor_after(&mut app, &[up, up]), Some(task_row("a", 136)));
    }

    #[test]
    fn braces_jump_from_thread_to_thread_over_tasks() {
        let mut app = threads_with_tasks();
        let (next, previous) = (KeyCode::Char('}'), KeyCode::Char('{'));
        assert_eq!(
            cursor_after(&mut app, &[KeyCode::Down, next]),
            Some(thread_row("b"))
        );
        assert_eq!(press(&app, next), PanelKey::Taken(None));
        assert_eq!(cursor_after(&mut app, &[previous]), Some(thread_row("a")));
        assert_eq!(
            cursor_after(&mut app, &[KeyCode::Down, KeyCode::Down, previous]),
            Some(thread_row("a"))
        );
    }

    /// ⇥ on the inbox row under the cursor, then what the event loop does with it: the thread
    /// `a` opens and attaches, no session starts. The command waiting for its conversation.
    fn tab_in_inbox(app: &mut App) -> Option<String> {
        let PanelKey::Taken(Some(msg)) = press(app, KeyCode::Tab) else {
            return None;
        };
        assert!(
            matches!(&msg, Msg::RunInThread(thread, _) if thread.0 == "a"),
            "{msg:?}"
        );
        let job = SessionId("a".to_owned()).job();
        let target = SessionTarget::Attach { job: job.clone() };
        assert_eq!(update(app, msg), Flow::Open(target.clone()));
        update(app, Msg::Attached { target, job });
        assert_eq!(app.mode(), Mode::Conversation);
        app.command_to_send().map(str::to_owned)
    }

    #[test]
    fn tab_on_a_task_sends_its_step_to_its_thread() {
        let mut app = idle_threads_with_tasks();
        cursor_after(&mut app, &[KeyCode::Down]);
        assert_eq!(tab_in_inbox(&mut app), Some("/wa-close #134".to_owned()));
        assert!(!app.projects()[0].tasks[0].is_in_progress());
        update(&mut app, Msg::StepSent);
        assert!(app.projects()[0].tasks[0].is_in_progress());
        assert_eq!(app.command_to_send(), None);
    }

    #[test]
    fn tab_on_picked_tasks_sends_their_step_to_the_thread() {
        let mut app = idle_threads_with_tasks();
        let (down, space) = (KeyCode::Down, KeyCode::Char(' '));
        cursor_after(&mut app, &[down, space, down, space]);
        assert_eq!(
            app.selection_of(&root_of_tasks()).map(Selection::len),
            Some(2)
        );
        assert_eq!(
            tab_in_inbox(&mut app),
            Some("/wa-close #134,#136".to_owned())
        );
        update(&mut app, Msg::StepSent);
        assert_eq!(app.selection_of(&root_of_tasks()), None);
    }

    #[test]
    fn tab_on_a_busy_thread_sends_nothing_and_says_so() {
        let mut app = threads_with_tasks();
        cursor_after(&mut app, &[KeyCode::Down]);
        let PanelKey::Taken(Some(msg)) = press(&app, KeyCode::Tab) else {
            panic!("⇥ asks nothing");
        };
        assert_eq!(update(&mut app, msg), Flow::Continue);
        assert_eq!(app.mode(), Mode::Board);
        assert!(app.notice().is_some());
        assert!(!app.projects()[0].tasks[0].is_in_progress());
    }

    #[test]
    fn enter_on_a_task_opens_it() {
        let mut app = threads_with_tasks();
        cursor_after(&mut app, &[KeyCode::Down]);
        let key = TaskKey::Number(TaskId(134));
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenTask(root_of_tasks(), key)))
        );
    }

    #[test]
    fn esc_empties_the_picked_tasks() {
        let mut app = threads_with_tasks();
        cursor_after(&mut app, &[KeyCode::Down, KeyCode::Char(' ')]);
        let esc = ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(esc, Some(Msg::ClearSelection(root_of_tasks())));
        if let Some(esc) = esc {
            update(&mut app, esc);
        }
        assert_eq!(app.selection_of(&root_of_tasks()), None);
    }

    #[test]
    fn a_task_row_shows_the_cursor_and_the_picks() -> anyhow::Result<()> {
        let mut app = threads_with_tasks();
        let (down, space) = (KeyCode::Down, KeyCode::Char(' '));
        cursor_after(&mut app, &[down, space, down]);
        let backend = draw(&app, 8)?;
        insta::assert_snapshot!(backend);
        let title = |y: u16| &backend.buffer()[(14, y)];
        assert!(styled(title(3), styles::MARKED_TITLE), "#134 picked");
        assert!(
            styled(title(4), styles::SELECTED_ROW),
            "#136 under the cursor"
        );
        assert!(!styled(title(3), styles::SELECTED_ROW));
        Ok(())
    }

    /// The toolbar of the whole screen.
    fn toolbar(app: &App) -> anyhow::Result<String> {
        let height = 16;
        let mut terminal =
            Terminal::new(TestBackend::new(spacing::PANEL_MIN_SCREEN_WIDTH, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                ActiveScreen::new(app),
                frame.area(),
                &mut ScreenState::default(),
            );
        })?;
        Ok(line(terminal.backend(), height - 2))
    }

    #[test]
    fn the_toolbar_follows_the_row_under_the_cursor() -> anyhow::Result<()> {
        let mut app = threads_with_tasks();
        let on_thread = toolbar(&app)?;
        assert!(on_thread.contains("archiver"), "{on_thread}");
        assert!(!on_thread.contains("espace"), "{on_thread}");
        cursor_after(&mut app, &[KeyCode::Down]);
        let on_task = toolbar(&app)?;
        for key in ["espace", "close", "conversation"] {
            assert!(on_task.contains(key), "{on_task}");
        }
        assert!(!on_task.contains("archiver"), "{on_task}");
        Ok(())
    }

    #[test]
    fn x_from_a_thread_with_tasks_lands_on_the_next_thread() {
        let mut app = threads_with_tasks();
        hide_at(&mut app, "a");
        assert_eq!(app.panel_cursor(), Some(&thread_row("b")));
        let mut app = threads_with_tasks();
        hide_at(&mut app, "b");
        assert_eq!(app.panel_cursor(), Some(&thread_row("a")));
    }

    #[test]
    fn picks_in_the_inbox_leave_the_board_on_its_project() {
        let mut other = Project::new("/Users/me/Dev/other");
        other.tasks = vec![task(1, "Elsewhere", TaskState::Todo)];
        let mut projects = idle_threads_with_tasks().projects().to_vec();
        projects.insert(0, other);
        let mut app = focused(projects);
        assert_eq!(app.open_project().map(Project::name), Some("other"));
        let (down, space) = (KeyCode::Down, KeyCode::Char(' '));
        cursor_after(&mut app, &[down, space, down, space]);
        assert_eq!(app.open_project().map(Project::name), Some("other"));
        assert_eq!(app.selection(), None, "the board's picks are its own");
        assert_eq!(
            app.selection_of(&root_of_tasks()).map(Selection::len),
            Some(2)
        );
        assert_eq!(
            tab_in_inbox(&mut app),
            Some("/wa-close #134,#136".to_owned())
        );
        assert_eq!(app.open_project().map(Project::name), Some("other"));
    }

    #[test]
    fn x_puts_the_cursor_on_the_thread_below() {
        let (mut app, order) = three_threads();
        hide_at(&mut app, &order[1]);
        assert_eq!(app.panel_cursor(), Some(&thread_row(&order[2])));
    }

    #[test]
    fn x_on_the_last_thread_walks_up_never_to_the_top() {
        let (mut app, order) = three_threads();
        hide_at(&mut app, &order[2]);
        assert_eq!(app.panel_cursor(), Some(&thread_row(&order[1])));
        press_and_apply(&mut app, KeyCode::Char('x'));
        assert_eq!(app.panel_cursor(), Some(&thread_row(&order[0])));
    }

    #[test]
    fn x_on_picked_threads_lands_from_the_cursor_row() {
        let (mut app, order) = three_threads();
        for id in [&order[0], &order[2]] {
            update(&mut app, Msg::SelectPanel(thread_row(id)));
            press_and_apply(&mut app, KeyCode::Char(' '));
        }
        press_and_apply(&mut app, KeyCode::Char('x'));
        for id in [&order[0], &order[2]] {
            assert!(app.hidden().contains(&SessionId(id.clone())));
        }
        assert_eq!(app.panel_cursor(), Some(&thread_row(&order[1])));
    }

    #[test]
    fn the_cursor_skips_what_happens_in_a_thread() {
        let mut app = whackagent();
        press_and_apply(&mut app, KeyCode::Down);
        assert_eq!(
            app.panel_cursor(),
            Some(&PanelRow::Session(SessionId("p".to_owned())))
        );
    }

    #[test]
    fn enter_opens_the_thread_under_the_cursor() {
        let app = whackagent();
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("g".to_owned()))))
        );
    }

    #[test]
    fn up_on_the_first_thread_focuses_the_project_tabs() {
        assert_eq!(
            press(&whackagent(), KeyCode::Up),
            PanelKey::Taken(Some(Msg::Focus(Focus::Projects)))
        );
    }

    /// The threads the cursor goes through while `code` is pressed until it stops.
    fn walk(app: &mut App, code: KeyCode) -> Vec<String> {
        let mut seen = Vec::new();
        while let PanelKey::Taken(Some(Msg::SelectPanel(PanelRow::Session(id)))) = press(app, code)
        {
            seen.push(id.0.clone());
            update(app, Msg::SelectPanel(PanelRow::Session(id)));
        }
        seen
    }

    #[test]
    fn braces_move_from_thread_to_thread() {
        let mut app = levels();
        assert_eq!(walk(&mut app, KeyCode::Char('}')), ["code", "ask", "rest"]);
        assert_eq!(walk(&mut app, KeyCode::Char('{')), ["ask", "code", "test"]);
    }

    #[test]
    fn left_gives_the_keys_back_to_the_tasks() {
        assert_eq!(
            press(&whackagent(), KeyCode::Left),
            PanelKey::Taken(Some(Msg::Focus(Focus::Board)))
        );
    }

    #[test]
    fn days_read_today_yesterday_then_their_date() {
        let app = App::new(Vec::new());
        let inbox = inbox(&app);
        assert_eq!(inbox.day_label(today()), "Aujourd'hui");
        assert_eq!(inbox.day_label(today() - Days::new(1)), "Hier");
        assert_eq!(inbox.day_label(today() - Days::new(2)), "Lun 7 déc");
    }
}
