use std::cmp::Reverse;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

mod batch_task_row;
mod session_row;

use batch_task_row::BatchTaskRow;
use session_row::SessionRow;

use crate::{
    app::{App, Focus, Msg, PanelRow},
    components::{Badge, Emphasis, EmptyState, Panel, Row, Scroll},
    domain::{
        AgentId, BatchTask, BatchTaskState, Project, Session, SessionId, SessionStatus,
        SessionTree, Task,
    },
    theme::{Tone, glyphs},
};

const TITLE: &str = "Agents";
const RECENTS_TITLE: &str = "Récents";
const EMPTY: EmptyState = EmptyState::new("Aucun agent en cours.");
const LOADING: EmptyState = EmptyState::new("Chargement des agents…");

/// One line of the panel: a session with its project and the tasks of its autopilot batch
/// delivered so far, an agent with its project on its tree guide and the session it hangs under,
/// a task of an autopilot's batch on its guide, the blank line between two groups, the header of
/// the hidden sessions, or a hidden session with its project.
#[derive(Debug, Clone, Copy)]
enum Entry<'a> {
    Gap,
    Session(&'a Project, &'a Session, Option<usize>),
    Agent(&'a Project, &'a Session, &'static str, &'a SessionId),
    BatchTask(&'a Task, BatchTaskState, &'static str),
    Recents { count: usize, unfolded: bool },
    Hidden(&'a Project, &'a Session),
}

/// What hangs under a session: a task of its autopilot batch with the agents its links name, or
/// an agent no task names.
enum Child<'a> {
    BatchTask(BatchTask<'a>, Vec<&'a Session>),
    Agent(&'a Session),
}

/// What the panel does with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelKey {
    /// The panel takes the key, asking for this message if any.
    Taken(Option<Msg>),
    /// The panel leaves the key to the board.
    Passed,
}

/// Every project's agents that wait on something or work: questions, then blocked, then running.
/// The ones the user hid fold under `Récents` at the bottom.
///
/// Drawn as a [`StatefulWidget`], it scrolls from where it was, only to keep the cursor clear of
/// the edges.
#[derive(Debug, Clone, Copy)]
pub struct SessionsPanel<'a> {
    app: &'a App,
}

impl<'a> SessionsPanel<'a> {
    /// The panel of `app`.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// What the panel does with `key` while it has the focus. `x` hides the picked sessions,
    /// else the one under the cursor, never from `Récents`.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> PanelKey {
        let entries = self.entries();
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = self.cursor(&rows);
        let at = rows.iter().position(|row| Some(row) == cursor);
        let moved = |step: fn(usize) -> Option<usize>| {
            let next = rows.get(step(at?)?)?;
            Some(Msg::SelectPanel(next.clone()))
        };
        let under = entries
            .iter()
            .find(|entry| cursor.is_some_and(|cursor| row(entry).as_ref() == Some(cursor)));
        let root = under.and_then(root);
        let picked = self.app.picked_sessions();
        let msg = match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                Some(moved(|index| index.checked_sub(1)).unwrap_or(Msg::Focus(Focus::Projects)))
            }
            KeyCode::Left | KeyCode::Char('h') => Some(Msg::Focus(Focus::Board)),
            KeyCode::Right | KeyCode::Char('l') => None,
            KeyCode::Down | KeyCode::Char('j') => moved(|index| index.checked_add(1)),
            KeyCode::Enter => match under {
                Some(Entry::Recents { .. }) => Some(Msg::ToggleRecents),
                Some(entry) => session(entry).map(|session| Msg::OpenSession(session.id.clone())),
                None => None,
            },
            KeyCode::Char(' ') => root.cloned().map(Msg::ToggleSessionSelection),
            KeyCode::Esc if !picked.is_empty() => Some(Msg::ClearSessionSelection),
            KeyCode::Char('x') if root.is_some() && !picked.is_empty() => {
                Some(Msg::HideSessions(picked.iter().cloned().collect()))
            }
            KeyCode::Char('x') => root.map(|root| Msg::HideSessions(vec![root.clone()])),
            _ => return PanelKey::Passed,
        };
        PanelKey::Taken(msg)
    }

    /// The session the panel lists first, none while it lists none. Hidden ones don't count.
    #[must_use]
    pub fn top_session(&self) -> Option<&'a SessionId> {
        self.entries().iter().find_map(root)
    }

    /// Sessions by group then project then title, each followed by the tasks of its autopilot
    /// batch then its agents no task names, a blank line between two groups. Every live session
    /// shows, idle ones last, hidden ones under the `Récents` header, alone, once unfolded.
    fn entries(self) -> Vec<Entry<'a>> {
        let mut tops: Vec<(SessionStatus, &Project, &Session, Vec<&Session>)> = self
            .app
            .projects()
            .iter()
            .flat_map(|project| {
                project
                    .sessions
                    .iter()
                    .filter(|session| !has_parent_in(session, project))
                    .map(move |session| {
                        let tree = SessionTree::of(session, &project.sessions);
                        (tree.status(), project, session, tree.agents)
                    })
            })
            .collect();
        tops.sort_by_cached_key(|(rank, project, session, _)| {
            (
                *rank,
                Reverse((*rank == SessionStatus::Idle).then_some(session.last_active)),
                project.name().to_lowercase(),
                project.session_title(session).into_owned(),
            )
        });
        let (hidden, shown): (Vec<_>, Vec<_>) = tops
            .into_iter()
            .partition(|(_, _, session, _)| self.app.hidden().contains(&session.id));
        let mut entries = Vec::new();
        let mut previous = None;
        for (rank, project, session, agents) in shown {
            if previous.is_some_and(|previous| previous != rank) {
                entries.push(Entry::Gap);
            }
            previous = Some(rank);
            let batch = BatchTask::batch(project, session);
            entries.push(Entry::Session(
                project,
                session,
                BatchTask::delivered(&batch),
            ));
            let children = children(batch, agents);
            let last = children.len().saturating_sub(1);
            for (index, child) in children.into_iter().enumerate() {
                let (guide, under) = guides(index == last);
                match child {
                    Child::Agent(agent) => {
                        entries.push(Entry::Agent(project, agent, guide, &session.id));
                    }
                    Child::BatchTask(task, agents) => {
                        entries.push(Entry::BatchTask(task.task, task.state, guide));
                        let last = agents.len().saturating_sub(1);
                        entries.extend(agents.into_iter().enumerate().map(|(index, agent)| {
                            Entry::Agent(
                                project,
                                agent,
                                under[usize::from(index == last)],
                                &session.id,
                            )
                        }));
                    }
                }
            }
        }
        if !hidden.is_empty() {
            if !entries.is_empty() {
                entries.push(Entry::Gap);
            }
            let unfolded = self.app.is_recents_unfolded();
            entries.push(Entry::Recents {
                count: hidden.len(),
                unfolded,
            });
            if unfolded {
                entries.extend(
                    hidden
                        .into_iter()
                        .map(|(_, project, session, _)| Entry::Hidden(project, session)),
                );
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

    /// How the row of a shown session under `root` stands out while some sessions are picked.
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
}

impl StatefulWidget for SessionsPanel<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        Panel::new(TITLE).render(area, buf);
        let inner = Panel::inner(area);
        let entries = self.entries();
        if self.app.is_loading() {
            LOADING.render(inner, buf);
            return;
        }
        if entries.is_empty() {
            EMPTY.render(inner, buf);
            return;
        }
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = (self.app.focus() == Focus::Sessions)
            .then(|| self.cursor(&rows))
            .flatten();
        let is_cursor =
            |entry: &Entry| cursor.is_some_and(|cursor| row(entry).as_ref() == Some(cursor));
        let cursor_line = entries.iter().position(is_cursor);
        let top = scroll.follow(cursor_line.map(line), inner.height, line(entries.len()));
        let shown: Vec<&Entry> = entries
            .iter()
            .skip(usize::from(top))
            .take(usize::from(inner.height))
            .collect();
        let slots = Layout::vertical(shown.iter().map(|_| Constraint::Length(1)))
            .flex(Flex::Start)
            .split(inner);
        for (entry, slot) in shown.into_iter().zip(slots.iter()) {
            let frame = self.app.frame();
            let selected = is_cursor(entry);
            match *entry {
                Entry::Session(project, session, delivered) => {
                    SessionRow::new(
                        session,
                        project,
                        self.app.hue(project).color(),
                        selected,
                        frame,
                    )
                    .with_delivered(delivered)
                    .with_emphasis(self.emphasis(&session.id))
                    .render(*slot, buf);
                }
                Entry::Agent(project, agent, guide, root) => {
                    SessionRow::new(
                        agent,
                        project,
                        self.app.hue(project).color(),
                        selected,
                        frame,
                    )
                    .with_guide(guide)
                    .with_emphasis(self.emphasis(root))
                    .render(*slot, buf);
                }
                Entry::BatchTask(task, state, guide) => {
                    BatchTaskRow::new(task, state, guide, frame).render(*slot, buf);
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
                    Widget::render(header, *slot, buf);
                }
                Entry::Hidden(project, session) => {
                    SessionRow::new(
                        session,
                        project,
                        self.app.hue(project).color(),
                        selected,
                        frame,
                    )
                    .render(*slot, buf);
                }
                Entry::Gap => {}
            }
        }
    }
}

fn line(index: usize) -> u16 {
    u16::try_from(index).unwrap_or(u16::MAX)
}

/// The session `entry` shows, none for a task, a gap or the `Récents` header.
fn session<'a>(entry: &Entry<'a>) -> Option<&'a Session> {
    match entry {
        Entry::Session(_, session, _)
        | Entry::Agent(_, session, ..)
        | Entry::Hidden(_, session) => Some(*session),
        Entry::BatchTask(..) | Entry::Gap | Entry::Recents { .. } => None,
    }
}

/// The row the cursor stands on at `entry`, none for a task or a gap.
fn row(entry: &Entry) -> Option<PanelRow> {
    match entry {
        Entry::Recents { .. } => Some(PanelRow::Recents),
        _ => session(entry).map(|session| PanelRow::Session(session.id.clone())),
    }
}

/// The shown session `entry` belongs to, what `x` hides: itself, or the one an agent hangs
/// under. None in `Récents`.
fn root<'a>(entry: &Entry<'a>) -> Option<&'a SessionId> {
    match entry {
        Entry::Session(_, session, _) => Some(&session.id),
        Entry::Agent(.., root) => Some(*root),
        Entry::BatchTask(..) | Entry::Gap | Entry::Recents { .. } | Entry::Hidden(..) => None,
    }
}

/// The tasks of an autopilot's `batch`, each with the `agents` its links name, then the agents
/// no task names.
fn children<'a>(batch: Vec<BatchTask<'a>>, mut agents: Vec<&'a Session>) -> Vec<Child<'a>> {
    let mut children: Vec<Child<'a>> = batch
        .into_iter()
        .map(|task| {
            let named: Vec<SessionId> = task.agents.iter().map(AgentId::session).collect();
            let (own, rest) = agents
                .drain(..)
                .partition(|agent| named.contains(&agent.id));
            agents = rest;
            Child::BatchTask(task, own)
        })
        .collect();
    children.extend(agents.into_iter().map(Child::Agent));
    children
}

/// The guide of a row under its session, the `last` one or not, then the guides of the rows
/// under it: before the last, the last.
const fn guides(last: bool) -> (&'static str, [&'static str; 2]) {
    if last {
        (
            glyphs::TREE_LAST,
            [glyphs::TREE_SPACE_BRANCH, glyphs::TREE_SPACE_LAST],
        )
    } else {
        (
            glyphs::TREE_BRANCH,
            [glyphs::TREE_RAIL_BRANCH, glyphs::TREE_RAIL_LAST],
        )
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
    use super::*;
    use crate::{
        app::update,
        domain::{
            AgentId, AutopilotProgress, LinkEvent, SessionLink, Task, TaskId, TaskKey, TaskState,
        },
        theme::{colors, glyphs, spacing},
    };
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyModifiers};
    use std::time::{Duration, UNIX_EPOCH};

    /// The sessions of `entries`, in order.
    fn sessions<'a>(entries: &[Entry<'a>]) -> Vec<&'a Session> {
        entries.iter().filter_map(super::session).collect()
    }

    fn session(id: &str, title: &str, status: SessionStatus) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            title: title.to_owned(),
            status,
            ..Session::sample()
        }
    }

    fn app() -> App {
        let mut weathr = Project::new("/Users/me/Dev/weathr");
        weathr.sessions = vec![
            Session {
                autopilot: Some(AutopilotProgress {
                    done: 1,
                    total: 3,
                    since: UNIX_EPOCH,
                }),
                ..session("w1", "autopilot 1.9", SessionStatus::Running)
            },
            session("w2", "Ajouter le mode sombre", SessionStatus::Question),
            session("w3", "Nettoyer le cache", SessionStatus::Idle),
        ];
        let mut vue = Project::new("/Users/me/Dev/Vue");
        vue.sessions = vec![
            session("v1", "Lire les vidéos HDR", SessionStatus::Blocked),
            session("v2", "/wa-code #9", SessionStatus::Running),
        ];
        App::new(vec![weathr, vue])
    }

    fn draw(app: &App) -> anyhow::Result<TestBackend> {
        draw_lines(app, 9)
    }

    fn draw_lines(app: &App, height: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(38, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                SessionsPanel::new(app),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        Ok(terminal.backend().clone())
    }

    fn press(app: &App, code: KeyCode) -> PanelKey {
        SessionsPanel::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn lists_every_project_by_status_with_a_gap_between_groups() -> anyhow::Result<()> {
        let backend = draw(&app())?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 8)].fg, colors::FAINT);
        assert_eq!(buffer[(3, 2)].fg, colors::QUESTION);
        assert_eq!(buffer[(6, 2)].fg, colors::FOREGROUND);
        assert_eq!(buffer[(6, 6)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn a_waiting_session_pulses_its_question_mark() -> anyhow::Result<()> {
        let mut app = app();
        assert_eq!(draw(&app)?.buffer()[(3, 2)].fg, colors::QUESTION);
        for _ in 0..5 {
            update(&mut app, Msg::Tick);
        }
        assert_eq!(draw(&app)?.buffer()[(3, 2)].fg, colors::QUESTION_DIM);
        Ok(())
    }

    #[test]
    fn an_autopilot_shows_the_task_in_flight() -> anyhow::Result<()> {
        let backend = draw(&app())?;
        let line: String = (0..38).map(|x| backend.buffer()[(x, 7)].symbol()).collect();
        assert!(line.contains(&format!("2{}3", glyphs::FRACTION)), "{line}");
        Ok(())
    }

    fn agent(id: &str, title: &str, parent: &str) -> Session {
        Session {
            parent: Some(SessionId(parent.to_owned())),
            ..session(id, title, SessionStatus::Running)
        }
    }

    fn whackagent(parent_status: SessionStatus, agents: Vec<Session>) -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = agents;
        project
            .sessions
            .push(session("p", "Wa-autopilot TUI", parent_status));
        App::new(vec![project])
    }

    fn draw_small(app: &App) -> anyhow::Result<TestBackend> {
        draw_lines(app, 6)
    }

    #[test]
    fn agents_hang_under_their_session() -> anyhow::Result<()> {
        let app = whackagent(
            SessionStatus::Question,
            vec![
                agent("a1", "Implement #12 agents panel", "p"),
                agent("a2", "Verify #12", "p"),
            ],
        );
        let backend = draw_small(&app)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(3, 3)].fg, colors::FAINT);
        Ok(())
    }

    fn autopilot_over_12_13_14() -> App {
        let task = |number: u32, title: &str, state: TaskState| {
            Task::new(TaskKey::Number(TaskId(number)), title, state)
        };
        let link = |number: u32, agent: &str, event: LinkEvent, minutes: u64| SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId("p".to_owned()),
            agent: Some(AgentId(agent.to_owned())),
            event,
            at: UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = vec![
            task(12, "Add agents panel", TaskState::Coding),
            task(13, "Link sessions", TaskState::ToTest),
            task(14, "Show batch tasks", TaskState::Todo),
        ];
        project.links = vec![
            link(12, "i12", LinkEvent::Claim, 1),
            link(13, "i13", LinkEvent::Claim, 2),
            link(14, "i14", LinkEvent::Claim, 3),
            link(13, "i13", LinkEvent::Release, 4),
            link(14, "i14", LinkEvent::Release, 5),
            link(12, "v12", LinkEvent::Open, 6),
        ];
        project.sessions = vec![
            agent("agent-v12", "Verify #12", "p"),
            agent("agent-x", "Explore the board", "p"),
            Session {
                autopilot: Some(AutopilotProgress {
                    done: 2,
                    total: 3,
                    since: UNIX_EPOCH,
                }),
                ..session("p", "Wa-autopilot TUI", SessionStatus::Running)
            },
        ];
        App::new(vec![project])
    }

    #[test]
    fn an_autopilot_hangs_its_tasks_and_their_agents() -> anyhow::Result<()> {
        let backend = draw_lines(&autopilot_over_12_13_14(), 8)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(6, 3)].symbol(), glyphs::RUNNING);
        assert_eq!(buffer[(6, 5)].symbol(), glyphs::TO_TEST);
        assert_eq!(buffer[(6, 6)].symbol(), glyphs::BLOCKER);
        assert_eq!(buffer[(6, 6)].fg, colors::DANGER);
        assert_eq!(buffer[(9, 6)].symbol(), "#");
        Ok(())
    }

    #[test]
    fn the_autopilot_counts_its_delivered_tasks() -> anyhow::Result<()> {
        let backend = draw_lines(&autopilot_over_12_13_14(), 8)?;
        let line: String = (0..38).map(|x| backend.buffer()[(x, 2)].symbol()).collect();
        assert!(line.contains(&format!("1{}3", glyphs::FRACTION)), "{line}");
        Ok(())
    }

    #[test]
    fn the_cursor_skips_the_tasks_of_an_autopilot() {
        let app = autopilot_over_12_13_14();
        let ids: Vec<&str> = sessions(&SessionsPanel::new(&app).entries())
            .iter()
            .map(|session| session.id.0.as_str())
            .collect();
        assert_eq!(ids, vec!["p", "agent-v12", "agent-x"]);
    }

    #[test]
    fn a_session_without_agents_stands_alone() -> anyhow::Result<()> {
        insta::assert_snapshot!(draw_small(&whackagent(SessionStatus::Running, Vec::new()))?);
        Ok(())
    }

    #[test]
    fn an_idle_session_shows_while_its_agent_works() {
        let app = whackagent(SessionStatus::Idle, vec![agent("a1", "Implement #12", "p")]);
        let ids: Vec<&str> = sessions(&SessionsPanel::new(&app).entries())
            .iter()
            .map(|session| session.id.0.as_str())
            .collect();
        assert_eq!(ids, vec!["p", "a1"]);
    }

    #[test]
    fn idle_sessions_show_the_latest_active_first() {
        let idle = |id: &str, hours: u64| Session {
            last_active: Some(UNIX_EPOCH + Duration::from_hours(hours)),
            ..session(id, "Zeta", SessionStatus::Idle)
        };
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = vec![
            idle("older", 10),
            idle("newest", 30),
            session("busy", "Alpha", SessionStatus::Running),
            idle("middle", 20),
        ];
        let app = App::new(vec![project]);
        let ids: Vec<&str> = sessions(&SessionsPanel::new(&app).entries())
            .iter()
            .map(|session| session.id.0.as_str())
            .collect();
        assert_eq!(ids, vec!["busy", "newest", "middle", "older"]);
    }

    #[test]
    fn an_idle_session_shows_last_and_dim() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.sessions = vec![
            session("i", "Lier les conversations", SessionStatus::Idle),
            session("q", "On garde le cache ?", SessionStatus::Question),
        ];
        let app = App::new(vec![project]);
        let backend = draw_small(&app)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 4)].symbol(), glyphs::READY);
        assert_eq!(buffer[(3, 4)].fg, colors::DIM);
        assert_eq!(buffer[(6, 4)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn the_cursor_walks_into_the_agents() {
        let app = whackagent(
            SessionStatus::Question,
            vec![agent("a1", "Implement #12", "p")],
        );
        assert_eq!(
            press(&app, KeyCode::Down),
            PanelKey::Taken(Some(Msg::SelectPanel(PanelRow::Session(SessionId(
                "a1".to_owned()
            )))))
        );
    }

    /// Whether row `y` starts its text two cells after the divider, the title's column, and leaves
    /// two cells before the edge.
    fn padded_like_the_title(backend: &TestBackend, y: u16) -> bool {
        let buffer = backend.buffer();
        let width = buffer.area.width;
        let blank = |x: u16| buffer[(x, y)].symbol() == " ";
        buffer[(0, y)].symbol() == glyphs::DIVIDER
            && blank(1)
            && blank(2)
            && !blank(3)
            && buffer[(2, 0)].symbol() == " "
            && buffer[(3, 0)].symbol() != " "
            && blank(width - 2)
            && blank(width - 1)
    }

    #[test]
    fn says_why_it_is_empty() -> anyhow::Result<()> {
        let backend = draw(&App::new(vec![Project::new("weathr")]))?;
        insta::assert_snapshot!(backend);
        assert!(padded_like_the_title(&backend, 2));
        Ok(())
    }

    #[test]
    fn waits_for_the_first_projects() -> anyhow::Result<()> {
        let backend = draw(&App::loading())?;
        insta::assert_snapshot!(backend);
        assert!(padded_like_the_title(&backend, 2));
        Ok(())
    }

    #[test]
    fn rows_share_the_title_padding() -> anyhow::Result<()> {
        let backend = draw(&app())?;
        assert!(padded_like_the_title(&backend, 2));
        assert!(padded_like_the_title(&backend, 7));
        Ok(())
    }

    #[test]
    fn the_cursor_shows_only_with_the_focus() -> anyhow::Result<()> {
        let mut app = app();
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        assert_ne!(draw(&app)?.buffer()[(3, 2)].bg, colors::SELECTION);
        update(&mut app, Msg::Focus(crate::app::Focus::Sessions));
        let backend = draw(&app)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 2)].bg, colors::SELECTION);
        assert_eq!(buffer[(35, 2)].bg, colors::SELECTION);
        assert_ne!(buffer[(2, 2)].bg, colors::SELECTION);
        assert_ne!(buffer[(36, 2)].bg, colors::SELECTION);
        assert_ne!(buffer[(3, 4)].bg, colors::SELECTION);
        Ok(())
    }

    #[test]
    fn down_moves_to_the_next_agent() {
        assert_eq!(
            press(&app(), KeyCode::Down),
            PanelKey::Taken(Some(Msg::SelectPanel(PanelRow::Session(SessionId(
                "v1".to_owned()
            )))))
        );
    }

    #[test]
    fn the_keys_it_leaves_go_to_the_board() {
        assert_eq!(press(&app(), KeyCode::Char(']')), PanelKey::Passed);
    }

    #[test]
    fn enter_opens_the_agent_under_the_cursor() {
        let mut app = app();
        update(
            &mut app,
            Msg::SelectPanel(PanelRow::Session(SessionId("v2".to_owned()))),
        );
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("v2".to_owned()))))
        );
    }

    #[test]
    fn a_session_gone_puts_the_cursor_back_on_the_first() {
        let mut app = app();
        update(
            &mut app,
            Msg::SelectPanel(PanelRow::Session(SessionId("gone".to_owned()))),
        );
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("w2".to_owned()))))
        );
    }

    #[test]
    fn left_gives_the_keys_back_to_the_tasks() {
        assert_eq!(
            press(&app(), KeyCode::Left),
            PanelKey::Taken(Some(Msg::Focus(Focus::Board)))
        );
    }

    #[test]
    fn up_on_the_first_agent_focuses_the_project_tabs() {
        assert_eq!(
            press(&app(), KeyCode::Up),
            PanelKey::Taken(Some(Msg::Focus(Focus::Projects)))
        );
    }

    #[test]
    fn the_panel_scrolls_only_near_its_edges() -> anyhow::Result<()> {
        let mut app = app();
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(crate::app::Focus::Sessions));
        let mut scroll = Scroll::default();
        let mut tops = Vec::new();
        for id in ["v1", "w1", "v2", "w3", "v2", "w1"] {
            update(
                &mut app,
                Msg::SelectPanel(PanelRow::Session(SessionId(id.to_owned()))),
            );
            let mut terminal = Terminal::new(TestBackend::new(38, 6))?;
            terminal.draw(|frame| {
                frame.render_stateful_widget(SessionsPanel::new(&app), frame.area(), &mut scroll);
            })?;
            tops.push(scroll.follow(None, 4, 8));
        }
        assert_eq!(tops, [0, 3, 3, 4, 3, 3]);
        Ok(())
    }

    fn ids(app: &App) -> Vec<String> {
        sessions(&SessionsPanel::new(app).entries())
            .iter()
            .map(|session| session.id.0.clone())
            .collect()
    }

    fn on(id: &str) -> Msg {
        Msg::SelectPanel(PanelRow::Session(SessionId(id.to_owned())))
    }

    /// Presses `code` on the panel, then applies the message it asks for.
    fn press_and_apply(app: &mut App, code: KeyCode) {
        if let PanelKey::Taken(Some(msg)) = press(app, code) {
            update(app, msg);
        }
    }

    fn whackagent_with_agents() -> App {
        whackagent(
            SessionStatus::Running,
            vec![
                agent("a1", "Implement #12", "p"),
                agent("a2", "Verify #12", "p"),
            ],
        )
    }

    #[test]
    fn x_hides_the_session_under_the_cursor_and_its_agents() {
        let mut app = whackagent_with_agents();
        press_and_apply(&mut app, KeyCode::Char('x'));
        assert_eq!(app.field(), None);
        assert_eq!(ids(&app), Vec::<String>::new());
        assert!(app.hidden().contains(&SessionId("p".to_owned())));
    }

    #[test]
    fn x_on_an_agent_hides_its_session() {
        let mut app = whackagent_with_agents();
        update(&mut app, on("a2"));
        assert_eq!(
            press(&app, KeyCode::Char('x')),
            PanelKey::Taken(Some(Msg::HideSessions(vec![SessionId("p".to_owned())])))
        );
    }

    #[test]
    fn x_hides_every_picked_session() {
        let mut app = app();
        press_and_apply(&mut app, KeyCode::Char(' '));
        update(&mut app, on("v2"));
        press_and_apply(&mut app, KeyCode::Char(' '));
        press_and_apply(&mut app, KeyCode::Char('x'));
        assert_eq!(ids(&app), ["v1", "w1", "w3"]);
        assert!(app.picked_sessions().is_empty());
    }

    #[test]
    fn escape_empties_the_selection_and_hides_nothing() {
        let mut app = app();
        press_and_apply(&mut app, KeyCode::Char(' '));
        press_and_apply(&mut app, KeyCode::Esc);
        assert!(app.picked_sessions().is_empty());
        assert_eq!(ids(&app), ["w2", "v1", "v2", "w1", "w3"]);
        assert_eq!(press(&app, KeyCode::Esc), PanelKey::Passed);
    }

    #[test]
    fn leaving_the_panel_empties_its_selection() {
        let mut app = app();
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        press_and_apply(&mut app, KeyCode::Char(' '));
        assert_eq!(app.picked_sessions().len(), 1);
        update(&mut app, Msg::Focus(Focus::Board));
        assert!(app.picked_sessions().is_empty());
    }

    #[test]
    fn picked_sessions_stand_out() -> anyhow::Result<()> {
        let mut app = app();
        press_and_apply(&mut app, KeyCode::Char(' '));
        let backend = draw(&app)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(3, 2)].fg, colors::QUESTION);
        assert_eq!(buffer[(3, 4)].fg, colors::DIM);
        Ok(())
    }

    /// `app` with `w2` and `v1` hidden, the cursor on the `Récents` header.
    fn with_recents() -> App {
        let mut app = app();
        update(
            &mut app,
            Msg::HideSessions(vec![SessionId("w2".to_owned()), SessionId("v1".to_owned())]),
        );
        update(&mut app, Msg::SelectPanel(PanelRow::Recents));
        app
    }

    #[test]
    fn hidden_sessions_fold_under_recents() -> anyhow::Result<()> {
        let app = with_recents();
        let backend = draw(&app)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn enter_on_recents_unfolds_then_folds_it() -> anyhow::Result<()> {
        let mut app = with_recents();
        press_and_apply(&mut app, KeyCode::Enter);
        assert!(app.is_recents_unfolded());
        insta::assert_snapshot!(draw_lines(&app, 11)?);
        press_and_apply(&mut app, KeyCode::Enter);
        assert!(!app.is_recents_unfolded());
        Ok(())
    }

    #[test]
    fn a_hidden_session_opens_but_never_hides_from_recents() {
        let mut app = with_recents();
        update(&mut app, Msg::ToggleRecents);
        update(&mut app, on("v1"));
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("v1".to_owned()))))
        );
        press_and_apply(&mut app, KeyCode::Char(' '));
        assert_eq!(press(&app, KeyCode::Char('x')), PanelKey::Taken(None));
    }

    #[test]
    fn a_hidden_session_comes_back_when_it_asks() {
        let mut app = with_recents();
        let mut projects = app.projects().to_vec();
        let blocked = projects
            .iter_mut()
            .flat_map(|project| &mut project.sessions)
            .find(|session| session.id.0 == "v1");
        if let Some(session) = blocked {
            session.status = SessionStatus::Question;
            session.last_active = Some(std::time::SystemTime::now() + Duration::from_hours(1));
        }
        assert_eq!(
            update(&mut app, Msg::Projects(projects)),
            crate::app::Flow::SaveHidden
        );
        assert!(ids(&app).contains(&"v1".to_owned()));
        assert!(!app.hidden().contains(&SessionId("v1".to_owned())));
    }

    #[test]
    fn hidden_sessions_stay_in_recents_after_a_relaunch() {
        let saved = with_recents().hidden().clone();
        let mut relaunched = App::loading().with_hidden(saved);
        update(&mut relaunched, Msg::Projects(app().projects().to_vec()));
        assert_eq!(ids(&relaunched), ["v2", "w1", "w3"]);
        let entries = SessionsPanel::new(&relaunched).entries();
        assert!(matches!(
            entries.last(),
            Some(Entry::Recents { count: 2, .. })
        ));
    }

    #[test]
    fn no_hidden_session_no_recents() {
        let app = app();
        let entries = SessionsPanel::new(&app).entries();
        assert!(
            !entries
                .iter()
                .any(|entry| matches!(entry, Entry::Recents { .. }))
        );
    }
}
