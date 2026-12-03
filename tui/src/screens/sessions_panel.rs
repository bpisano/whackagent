use std::cmp::Reverse;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

mod session_row;

use session_row::SessionRow;

use crate::{
    app::{App, Focus, Msg},
    components::{EmptyState, Panel, Scroll},
    domain::{Project, Session, SessionId, SessionStatus},
    theme::glyphs,
};

const TITLE: &str = "Agents";
/// The group of idle sessions, newest first.
const IDLE: u8 = 3;
const EMPTY: EmptyState = EmptyState::new("Aucun agent en cours.");
const LOADING: EmptyState = EmptyState::new("Chargement des agents…");

/// One line of the panel: a session with its project and its tree guide when it is an agent, or
/// the blank line between two groups.
#[derive(Debug, Clone, Copy)]
enum Entry<'a> {
    Gap,
    Session(&'a Project, &'a Session, Option<&'static str>),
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

    /// What the panel does with `key` while it has the focus.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> PanelKey {
        let sessions = sessions(&self.entries());
        let ids: Vec<&SessionId> = sessions.iter().map(|session| &session.id).collect();
        let cursor = self.cursor(&sessions);
        let at = ids.iter().position(|id| Some(*id) == cursor);
        let moved = |step: fn(usize) -> Option<usize>| {
            let next = ids.get(step(at?)?)?;
            Some(Msg::SelectSession((*next).clone()))
        };
        let msg = match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                Some(moved(|index| index.checked_sub(1)).unwrap_or(Msg::Focus(Focus::Projects)))
            }
            KeyCode::Left | KeyCode::Char('h') => Some(Msg::Focus(Focus::Board)),
            KeyCode::Right | KeyCode::Char('l') => None,
            KeyCode::Down | KeyCode::Char('j') => moved(|index| index.checked_add(1)),
            KeyCode::Enter => cursor.cloned().map(Msg::OpenSession),
            _ => return PanelKey::Passed,
        };
        PanelKey::Taken(msg)
    }

    /// Sessions by group then project then title, each followed by its agents, a blank line
    /// between two groups. Every live session shows, idle ones last.
    fn entries(self) -> Vec<Entry<'a>> {
        let mut tops: Vec<(u8, &Project, &Session, Vec<&Session>)> = self
            .app
            .projects()
            .iter()
            .flat_map(|project| {
                project
                    .sessions
                    .iter()
                    .filter(|session| !has_parent_in(session, project))
                    .map(move |session| {
                        let agents: Vec<&Session> = project
                            .sessions
                            .iter()
                            .filter(|agent| agent.parent.as_ref() == Some(&session.id))
                            .filter(|agent| agent.status != SessionStatus::Idle)
                            .collect();
                        let rank = agents
                            .iter()
                            .map(|agent| group(agent.status))
                            .fold(group(session.status), u8::min);
                        (rank, project, session, agents)
                    })
            })
            .collect();
        tops.sort_by_cached_key(|(rank, project, session, _)| {
            (
                *rank,
                Reverse((*rank == IDLE).then_some(session.last_active)),
                project.name().to_lowercase(),
                project.session_title(session).into_owned(),
            )
        });
        let mut entries = Vec::new();
        let mut previous = None;
        for (rank, project, session, agents) in tops {
            if previous.is_some_and(|previous| previous != rank) {
                entries.push(Entry::Gap);
            }
            previous = Some(rank);
            entries.push(Entry::Session(project, session, None));
            let last = agents.len().saturating_sub(1);
            entries.extend(agents.into_iter().enumerate().map(|(index, agent)| {
                let guide = if index == last {
                    glyphs::TREE_LAST
                } else {
                    glyphs::TREE_BRANCH
                };
                Entry::Session(project, agent, Some(guide))
            }));
        }
        entries
    }

    /// The session under the cursor: the one picked while it is still listed, else the first.
    fn cursor(self, sessions: &[&'a Session]) -> Option<&'a SessionId> {
        let picked = self.app.selected_session();
        sessions
            .iter()
            .map(|session| &session.id)
            .find(|id| Some(*id) == picked)
            .or_else(|| sessions.first().map(|session| &session.id))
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
        let cursor = (self.app.focus() == Focus::Sessions)
            .then(|| self.cursor(&sessions(&entries)))
            .flatten();
        let cursor_line = entries.iter().position(
            |entry| matches!(entry, Entry::Session(_, session, _) if Some(&session.id) == cursor),
        );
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
            if let Entry::Session(project, session, guide) = entry {
                let selected = Some(&session.id) == cursor;
                SessionRow::new(session, project, selected, self.app.frame())
                    .with_guide(*guide)
                    .render(*slot, buf);
            }
        }
    }
}

fn line(index: usize) -> u16 {
    u16::try_from(index).unwrap_or(u16::MAX)
}

/// The sessions of `entries`, in order.
fn sessions<'a>(entries: &[Entry<'a>]) -> Vec<&'a Session> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Session(_, session, _) => Some(*session),
            Entry::Gap => None,
        })
        .collect()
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

/// Questions first, then blockers, then work in progress, idle sessions last.
const fn group(status: SessionStatus) -> u8 {
    match status {
        SessionStatus::Question => 0,
        SessionStatus::Blocked => 1,
        SessionStatus::Running => 2,
        SessionStatus::Idle => IDLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::update,
        domain::AutopilotProgress,
        theme::{colors, glyphs, spacing},
    };
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyModifiers};
    use std::time::{Duration, UNIX_EPOCH};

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
        let mut terminal = Terminal::new(TestBackend::new(38, 9))?;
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
        let mut terminal = Terminal::new(TestBackend::new(38, 6))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                SessionsPanel::new(app),
                frame.area(),
                &mut Scroll::default(),
            );
        })?;
        Ok(terminal.backend().clone())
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
            PanelKey::Taken(Some(Msg::SelectSession(SessionId("a1".to_owned()))))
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
            PanelKey::Taken(Some(Msg::SelectSession(SessionId("v1".to_owned()))))
        );
    }

    #[test]
    fn the_keys_it_leaves_go_to_the_board() {
        assert_eq!(press(&app(), KeyCode::Char(']')), PanelKey::Passed);
    }

    #[test]
    fn enter_opens_the_agent_under_the_cursor() {
        let mut app = app();
        update(&mut app, Msg::SelectSession(SessionId("v2".to_owned())));
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("v2".to_owned()))))
        );
    }

    #[test]
    fn a_session_gone_puts_the_cursor_back_on_the_first() {
        let mut app = app();
        update(&mut app, Msg::SelectSession(SessionId("gone".to_owned())));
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
            update(&mut app, Msg::SelectSession(SessionId(id.to_owned())));
            let mut terminal = Terminal::new(TestBackend::new(38, 6))?;
            terminal.draw(|frame| {
                frame.render_stateful_widget(SessionsPanel::new(&app), frame.area(), &mut scroll);
            })?;
            tops.push(scroll.follow(None, 4, 8));
        }
        assert_eq!(tops, [0, 3, 3, 4, 3, 3]);
        Ok(())
    }
}
