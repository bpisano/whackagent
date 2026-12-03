use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::Widget,
};

use crate::{
    app::{App, Msg},
    components::{EmptyState, NavBar, Shortcut, Tab, TabState, Toolbar},
    theme::{glyphs, spacing},
};

const TITLE: &str = "whackagent";

const EMPTY: EmptyState =
    EmptyState::new("Rien en cours.", Shortcut::new("n", "pour noter une idée"));

const SHORTCUTS: [Shortcut; 12] = [
    Shortcut::new(glyphs::ENTER, "conversation"),
    Shortcut::new("n", "idée"),
    Shortcut::new("g", "griller"),
    Shortcut::new("a", "autopilot"),
    Shortcut::new("s", "sprint"),
    Shortcut::new("c", "close"),
    Shortcut::new("x", "annuler"),
    Shortcut::new("espace", "sélection"),
    Shortcut::new("[ ]", "projet"),
    Shortcut::new("{ }", "déplacer"),
    Shortcut::new(glyphs::TAB, "agents"),
    Shortcut::new("?", "aide"),
];

/// The open project's board, with the nav bar, the project tabs and the toolbar.
#[derive(Debug, Clone, Copy)]
pub struct Board<'a> {
    app: &'a App,
}

impl<'a> Board<'a> {
    /// The board of `app`.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on the board.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Char('?') => Some(Msg::ShowHelp),
            KeyCode::Char('q') => Some(Msg::Quit),
            _ => None,
        }
    }

    fn tabs(self) -> Vec<Tab<'a>> {
        self.app
            .projects()
            .iter()
            .enumerate()
            .map(|(index, project)| {
                let state = if Some(index) == self.app.open() {
                    TabState::Open
                } else {
                    TabState::Quiet
                };
                Tab::new(project.name(), state)
            })
            .collect()
    }
}

impl Widget for Board<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [nav, _, content, _, toolbar] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ])
        .areas(area);
        let [column] = Layout::horizontal([Constraint::Max(spacing::BOARD_MAX_WIDTH)])
            .flex(Flex::Start)
            .areas(content);
        let [tabs, _, body] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(column);

        NavBar::new(TITLE).render(nav, buf);
        let tabs_list = self.tabs();
        let slots = Layout::horizontal(tabs_list.iter().map(|tab| Constraint::Length(tab.width())))
            .spacing(spacing::TAB_GAP)
            .flex(Flex::Start)
            .split(tabs);
        tabs_list
            .into_iter()
            .zip(slots.iter())
            .for_each(|(tab, slot)| tab.render(*slot, buf));
        EMPTY.render(body, buf);
        Toolbar::new(&SHORTCUTS).render(toolbar, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn press(app: &App, code: KeyCode) -> Option<Msg> {
        Board::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn question_mark_shows_the_legend() {
        assert_eq!(
            press(&App::new(Vec::new()), KeyCode::Char('?')),
            Some(Msg::ShowHelp)
        );
    }

    #[test]
    fn q_quits() {
        assert_eq!(
            press(&App::new(Vec::new()), KeyCode::Char('q')),
            Some(Msg::Quit)
        );
    }
}
