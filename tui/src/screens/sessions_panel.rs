use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::Widget,
};

mod session_row;

use session_row::SessionRow;

use super::Board;
use crate::{
    app::{App, Focus, Msg},
    components::{EmptyState, Panel},
    domain::{Project, Session, SessionId, SessionStatus},
};

const TITLE: &str = "Agents";
const EMPTY: EmptyState = EmptyState::new("Aucun agent en cours.");
const LOADING: EmptyState = EmptyState::new("Chargement des agents…");

/// Every project's agents that wait on something or work: questions, then blocked, then running.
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

    /// The message `key` asks for while the panel has the focus: the board's for the keys the
    /// panel leaves alone.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        let sessions = self.sessions();
        let ids: Vec<&SessionId> = sessions.iter().map(|(_, session)| &session.id).collect();
        let cursor = self.cursor(&sessions);
        let at = ids.iter().position(|id| Some(*id) == cursor);
        let moved = |step: fn(usize) -> Option<usize>| {
            let next = ids.get(step(at?)?)?;
            Some(Msg::SelectSession((*next).clone()))
        };
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => moved(|index| index.checked_sub(1)),
            KeyCode::Down | KeyCode::Char('j') => moved(|index| index.checked_add(1)),
            KeyCode::Enter => cursor.cloned().map(Msg::OpenSession),
            _ => Board::new(self.app).on_key(key),
        }
    }

    /// Sessions shown, each with its project, by status then project then title.
    fn sessions(self) -> Vec<(&'a Project, &'a Session)> {
        let mut sessions: Vec<(&Project, &Session)> = self
            .app
            .projects()
            .iter()
            .flat_map(|project| {
                project
                    .sessions
                    .iter()
                    .filter(|session| group(session.status).is_some())
                    .map(move |session| (project, session))
            })
            .collect();
        sessions.sort_by_cached_key(|(project, session)| {
            (
                group(session.status),
                project.name().to_lowercase(),
                session.title.clone(),
            )
        });
        sessions
    }

    /// The session under the cursor: the one picked while it is still listed, else the first.
    fn cursor(self, sessions: &[(&'a Project, &'a Session)]) -> Option<&'a SessionId> {
        let ids = sessions.iter().map(|(_, session)| &session.id);
        let picked = self.app.selected_session();
        ids.clone()
            .find(|id| Some(*id) == picked)
            .or_else(|| ids.clone().next())
    }
}

impl Widget for SessionsPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Panel::new(TITLE).render(area, buf);
        let inner = Panel::inner(area);
        let sessions = self.sessions();
        if self.app.is_loading() {
            LOADING.render(inner, buf);
            return;
        }
        if sessions.is_empty() {
            EMPTY.render(inner, buf);
            return;
        }
        let cursor = (self.app.focus() == Focus::Sessions)
            .then(|| self.cursor(&sessions))
            .flatten();
        let mut lines: Vec<Option<(&Project, &Session)>> = Vec::new();
        for (index, entry) in sessions.iter().enumerate() {
            let previous = index
                .checked_sub(1)
                .and_then(|previous| sessions.get(previous));
            if previous.is_some_and(|(_, session)| group(session.status) != group(entry.1.status)) {
                lines.push(None);
            }
            lines.push(Some(*entry));
        }
        lines.truncate(usize::from(inner.height));
        let slots = Layout::vertical(lines.iter().map(|_| Constraint::Length(1)))
            .flex(Flex::Start)
            .split(inner);
        for (line, slot) in lines.iter().zip(slots.iter()) {
            if let Some((project, session)) = line {
                let selected = Some(&session.id) == cursor;
                SessionRow::new(session, project, selected, self.app.frame()).render(*slot, buf);
            }
        }
    }
}

/// Questions first, then blockers, then work in progress; idle sessions are left out.
const fn group(status: SessionStatus) -> Option<u8> {
    match status {
        SessionStatus::Question => Some(0),
        SessionStatus::Blocked => Some(1),
        SessionStatus::Running => Some(2),
        SessionStatus::Idle => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::Side,
        app::update,
        domain::AutopilotProgress,
        theme::{colors, glyphs, spacing},
    };
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyModifiers};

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
                autopilot: Some(AutopilotProgress { done: 1, total: 3 }),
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
        terminal.draw(|frame| frame.render_widget(SessionsPanel::new(app), frame.area()))?;
        Ok(terminal.backend().clone())
    }

    fn press(app: &App, code: KeyCode) -> Option<Msg> {
        SessionsPanel::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn lists_every_project_by_status_with_a_gap_between_groups() -> anyhow::Result<()> {
        let backend = draw(&app())?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, colors::PANEL);
        assert_eq!(buffer[(37, 8)].bg, colors::PANEL);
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

    #[test]
    fn says_why_it_is_empty() -> anyhow::Result<()> {
        insta::assert_snapshot!(draw(&App::new(vec![Project::new("weathr")]))?);
        Ok(())
    }

    #[test]
    fn waits_for_the_first_projects() -> anyhow::Result<()> {
        insta::assert_snapshot!(draw(&App::loading())?);
        Ok(())
    }

    #[test]
    fn the_cursor_shows_only_with_the_focus() -> anyhow::Result<()> {
        let mut app = app();
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        assert_eq!(draw(&app)?.buffer()[(1, 2)].bg, colors::PANEL);
        update(&mut app, Msg::SwitchFocus);
        let backend = draw(&app)?;
        assert_eq!(backend.buffer()[(1, 2)].bg, colors::SELECTION);
        assert_eq!(backend.buffer()[(1, 4)].bg, colors::PANEL);
        Ok(())
    }

    #[test]
    fn down_moves_to_the_next_agent() {
        assert_eq!(
            press(&app(), KeyCode::Down),
            Some(Msg::SelectSession(SessionId("v1".to_owned())))
        );
    }

    #[test]
    fn the_keys_it_leaves_go_to_the_board() {
        assert_eq!(
            press(&app(), KeyCode::Char(']')),
            Some(Msg::SwitchTab(Side::Right))
        );
    }

    #[test]
    fn up_stops_at_the_first_agent() {
        assert_eq!(press(&app(), KeyCode::Up), None);
    }

    #[test]
    fn enter_opens_the_agent_under_the_cursor() {
        let mut app = app();
        update(&mut app, Msg::SelectSession(SessionId("v2".to_owned())));
        assert_eq!(
            press(&app, KeyCode::Enter),
            Some(Msg::OpenSession(SessionId("v2".to_owned())))
        );
    }

    #[test]
    fn a_session_gone_puts_the_cursor_back_on_the_first() {
        let mut app = app();
        update(&mut app, Msg::SelectSession(SessionId("gone".to_owned())));
        assert_eq!(
            press(&app, KeyCode::Enter),
            Some(Msg::OpenSession(SessionId("w2".to_owned())))
        );
    }
}
