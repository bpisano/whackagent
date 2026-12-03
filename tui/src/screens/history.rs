use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use super::state_badge;
use crate::{
    app::{App, Msg},
    components::{Badge, Dialog, EmptyState, Row, Shortcut, Toolbar},
    domain::{LinkEvent, LockPhase, SessionLink, Task, TaskKey},
    theme::{Tone, glyphs, spacing},
};

const TITLE: &str = "Sessions";
const EMPTY: EmptyState = EmptyState::new("Aucune session sur cette machine.")
    .with_next(Shortcut::new(glyphs::ENTER, "pour en démarrer une"));
const AUTOPILOT: Badge = Badge::new("autopilot", Tone::Dim);
const CLOSE: Shortcut = Shortcut::new("échap", "fermer");
const SHORTCUTS: [Shortcut; 2] = [Shortcut::new(glyphs::ENTER, "ouvrir la dernière"), CLOSE];
/// Rows the empty state takes.
const EMPTY_HEIGHT: u16 = 3;
/// `claude --bg` names a session by the start of its id: the same name here.
const SHORT_ID: usize = 8;

/// The sessions of this machine linked to a task, newest first, over the board.
#[derive(Debug, Clone, Copy)]
pub struct History<'a> {
    app: &'a App,
}

impl<'a> History<'a> {
    /// The history `app` shows.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on the history.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Esc => Some(Msg::HideHistory),
            KeyCode::Enter => self
                .app
                .history()
                .map(|(task, _)| Msg::Open(task.key.clone())),
            KeyCode::Char('q') => Some(Msg::Quit),
            _ => None,
        }
    }
}

impl Widget for History<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some((task, links)) = self.app.history() else {
            return;
        };
        let rows: Vec<(String, String, &SessionLink)> = links
            .iter()
            .map(|link| (short_id(link), label(link), *link))
            .collect();
        let list_height = if rows.is_empty() {
            EMPTY_HEIGHT
        } else {
            u16::try_from(rows.len()).unwrap_or(u16::MAX)
        };
        let content_height = list_height.saturating_add(spacing::SECTION_GAP + 1);
        let dialog = Dialog::area(area, content_height);
        let title = format!("{TITLE} · {}", reference(task));
        Dialog::new(&title).render(dialog, buf);

        let [list, _, toolbar] = Layout::vertical([
            Constraint::Length(list_height),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ])
        .areas(Dialog::inner(dialog));
        if rows.is_empty() {
            EMPTY.render(list, buf);
            Toolbar::new(&[CLOSE]).render(toolbar, buf);
            return;
        }
        let slots = Layout::vertical(rows.iter().map(|_| Constraint::Length(1))).split(list);
        for ((id, label, link), slot) in rows.iter().zip(slots.iter()) {
            let icon = if link.running.is_some() {
                state_badge::RUNNING
            } else {
                state_badge::READY
            };
            let badges: &[Badge] = if link.agent.is_some() {
                &[AUTOPILOT]
            } else {
                &[]
            };
            Row::new(icon, label)
                .with_reference(id)
                .with_badges(badges)
                .render(*slot, buf);
        }
        Toolbar::new(&SHORTCUTS).render(toolbar, buf);
    }
}

fn reference(task: &Task) -> String {
    match &task.key {
        TaskKey::Number(id) => id.to_string(),
        TaskKey::Slug(slug) => slug.clone(),
    }
}

fn short_id(link: &SessionLink) -> String {
    link.session
        .0
        .get(..SHORT_ID)
        .unwrap_or(&link.session.0)
        .to_owned()
}

fn label(link: &SessionLink) -> String {
    let phase = match link.phase {
        LockPhase::Grilling => "grill",
        LockPhase::Coding => "code",
    };
    let event = match link.event {
        LinkEvent::Claim => "verrou pris",
        LinkEvent::Release => "verrou rendu",
        LinkEvent::Clear => "reprise après /clear",
    };
    format!("{phase} · {event}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::update,
        components::snapshot::{draw, styled},
        domain::{AgentId, Project, Running, SessionId, TaskId, TaskState},
    };
    use ratatui::crossterm::event::KeyModifiers;
    use std::time::{Duration, SystemTime};

    fn showing(links: Vec<SessionLink>) -> App {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(14)),
            "Link sessions",
            TaskState::Coding,
        )];
        project.links = links;
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::ShowHistory(TaskKey::Number(TaskId(14))));
        app
    }

    #[test]
    fn lists_the_sessions_newest_first() -> anyhow::Result<()> {
        let taken_over = SessionLink {
            session: SessionId("7f3e9a21-aaaa".to_owned()),
            agent: Some(AgentId("a7".to_owned())),
            running: Some(Running::Terminal { pid: 7 }),
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(60),
            ..SessionLink::sample()
        };
        let app = showing(vec![SessionLink::sample(), taken_over]);
        let backend = draw(History::new(&app), 60, 11)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(8, 6)], Tone::Running));
        Ok(())
    }

    #[test]
    fn says_when_no_session_ran_here() -> anyhow::Result<()> {
        let app = showing(Vec::new());
        insta::assert_snapshot!(draw(History::new(&app), 60, 12)?);
        Ok(())
    }

    #[test]
    fn enter_opens_the_latest_session() {
        let app = showing(Vec::new());
        let key = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(
            History::new(&app).on_key(key),
            Some(Msg::Open(TaskKey::Number(TaskId(14))))
        );
    }

    #[test]
    fn escape_goes_back_to_the_board() {
        let app = showing(Vec::new());
        let key = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(History::new(&app).on_key(key), Some(Msg::HideHistory));
    }
}
