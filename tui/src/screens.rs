//! Screens: assemble components and map keys to messages. No style here.

mod board;
mod help;
mod state_badge;

pub use board::Board;
pub use help::Help;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::Rect,
    widgets::Widget,
};

use crate::app::{App, Mode, Msg};

/// The screen the app's mode asks for.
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
            Mode::Board => Board::new(self.app).on_key(key),
            Mode::Help => Help.on_key(key),
        }
    }
}

impl Widget for ActiveScreen<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Board::new(self.app).render(area, buf);
        match self.app.mode() {
            Mode::Board => {}
            Mode::Help => Help.render(area, buf),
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
}
