//! Screens: assemble components and map keys to messages. No style here.

mod board;
mod help;
mod history;
mod sessions_panel;
mod state_badge;

pub use board::Board;
pub use help::Help;
pub use history::History;
pub use sessions_panel::SessionsPanel;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Margin, Rect},
    widgets::{StatefulWidget, Widget},
};

use crate::{
    app::{App, Focus, Mode, Msg},
    components::PlacedLink,
    theme::spacing,
};

/// The screen the app's mode asks for.
///
/// Drawn as a [`StatefulWidget`], it gives the links placed on the frame, for the terminal to
/// print again as hyperlinks.
#[derive(Debug, Clone, Copy)]
pub struct ActiveScreen<'a> {
    app: &'a App,
}

impl<'a> ActiveScreen<'a> {
    /// The screen for `app` as it is now.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on this screen. `^C` quits from anywhere.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(Msg::Quit);
        }
        match self.app.mode() {
            Mode::Board => match self.app.focus() {
                Focus::Board => Board::new(self.app).on_key(key),
                Focus::Sessions => SessionsPanel::new(self.app).on_key(key),
            },
            Mode::Help => Help.on_key(key),
            Mode::History => History::new(self.app).on_key(key),
        }
    }
}

impl StatefulWidget for ActiveScreen<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let area = area.inner(Margin::new(spacing::SCREEN_MARGIN, spacing::SCREEN_MARGIN));
        Board::new(self.app).render(area, buf, links);
        match self.app.mode() {
            Mode::Board => {}
            Mode::Help => {
                Help.render(area, buf);
                links.clear();
            }
            Mode::History => {
                History::new(self.app).render(area, buf);
                links.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_c_quits_from_the_legend() {
        let mut app = App::new(Vec::new());
        crate::app::update(&mut app, Msg::ShowHelp);
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Quit));
    }

    #[test]
    fn the_legend_hides_the_board_links() -> anyhow::Result<()> {
        let mut app = App::new(Vec::new());
        crate::app::update(&mut app, Msg::ShowHelp);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24))?;
        let mut links = vec![
            crate::components::Link::new("#195", "u195")
                .placed_at(ratatui::layout::Position::new(0, 0)),
        ];
        terminal.draw(|frame| {
            frame.render_stateful_widget(ActiveScreen::new(&app), frame.area(), &mut links);
        })?;
        assert_eq!(links, Vec::new());
        Ok(())
    }
}
