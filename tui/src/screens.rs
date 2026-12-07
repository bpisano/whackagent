//! Screens: assemble components and map keys to messages. No style here.

mod board;
mod conversation;
mod help;
mod sessions_panel;

pub use board::Board;
pub use conversation::Conversation;
pub use help::Help;
pub use sessions_panel::{PanelKey, SessionsPanel};

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Margin, Position, Rect, Size},
    widgets::{StatefulWidget, Widget},
};

use crate::{
    app::{App, Focus, Mode, Msg},
    components::{PlacedLink, Scroll, TabScroll},
    theme::spacing,
};

/// What the screens keep from one frame to the next: where each list is scrolled, and the links
/// of the last frame for the terminal to print again as hyperlinks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenState {
    /// Links placed on the last frame: empty them before drawing the next.
    pub links: Vec<PlacedLink>,
    tabs: TabScroll,
    tasks: Scroll,
    sessions: Scroll,
}

/// The screen the app's mode asks for.
///
/// Drawn as a [`StatefulWidget`] over a [`ScreenState`] kept between frames.
#[derive(Debug, Clone, Copy)]
pub struct ActiveScreen<'a> {
    app: &'a App,
    terminal: Option<&'a vt100::Screen>,
}

impl<'a> ActiveScreen<'a> {
    /// The screen for `app` as it is now.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self {
            app,
            terminal: None,
        }
    }

    /// Draws the conversation from `terminal`, its `claude attach` screen.
    #[must_use]
    pub const fn with_terminal(self, terminal: &'a vt100::Screen) -> Self {
        Self {
            terminal: Some(terminal),
            ..self
        }
    }

    /// Where the conversation's terminal goes in a window of `window`.
    #[must_use]
    pub fn conversation_area(window: Rect) -> Rect {
        Conversation::terminal_area(screen_area(window))
    }

    /// The conversation's terminal size in a window of `window`: never under one cell, which
    /// a terminal can't have.
    #[must_use]
    pub fn conversation_size(window: Size) -> Size {
        let area = Self::conversation_area(Rect::from((Position::ORIGIN, window)));
        Size::new(area.width.max(1), area.height.max(1))
    }

    /// The message `key` asks for on this screen. `^C` quits from anywhere but a
    /// conversation, which gets it.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        let control_c =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        match self.app.mode() {
            Mode::Conversation => Conversation::new(self.app, self.terminal).on_key(key),
            Mode::Board | Mode::Help if control_c => Some(Msg::Quit),
            Mode::Board if self.app.field().is_some() => Board::on_field_key(key),
            Mode::Board => match self.app.focus() {
                Focus::Board => Board::new(self.app).on_key(key),
                Focus::Sessions => match SessionsPanel::new(self.app).on_key(key) {
                    PanelKey::Taken(msg) => msg,
                    PanelKey::Passed => Board::new(self.app).on_key(key),
                },
                Focus::Projects => Board::new(self.app).on_tabs_key(key),
            },
            Mode::Help => Help.on_key(key),
        }
    }
}

impl StatefulWidget for ActiveScreen<'_> {
    type State = ScreenState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let area = screen_area(area);
        if self.app.mode() == Mode::Conversation {
            Conversation::new(self.app, self.terminal).render(area, buf);
            state.links.clear();
            return;
        }
        Board::new(self.app).render(area, buf, state);
        match self.app.mode() {
            Mode::Board | Mode::Conversation => {}
            Mode::Help => {
                Help.render(area, buf);
                state.links.clear();
            }
        }
    }
}

/// The window inside its margin.
fn screen_area(window: Rect) -> Rect {
    window.inner(Margin::new(spacing::SCREEN_MARGIN, spacing::SCREEN_MARGIN))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Side, update},
        components::Link,
        domain::{Backend, Project, SessionId, SessionTarget, Task, TaskId, TaskKey, TaskState},
    };
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn control_c_quits_from_the_legend() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Quit));
    }

    #[test]
    fn the_legend_hides_the_board_links() -> anyhow::Result<()> {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        let mut terminal = Terminal::new(TestBackend::new(80, 24))?;
        let mut state = ScreenState {
            links: vec![Link::new("#195", "u195").placed_at(Position::new(0, 0))],
            ..ScreenState::default()
        };
        terminal.draw(|frame| {
            frame.render_stateful_widget(ActiveScreen::new(&app), frame.area(), &mut state);
        })?;
        assert_eq!(state.links, Vec::new());
        Ok(())
    }

    #[test]
    fn the_conversation_keeps_the_screen_margin() {
        assert_eq!(
            ActiveScreen::conversation_area(Rect::new(0, 0, 120, 40)),
            Rect::new(1, 3, 118, 36)
        );
    }

    /// A GitHub project with task #12 to do, the sessions panel shown and focused.
    fn panel_focused_on_github() -> App {
        let mut project = Project::new("/repo");
        project.backend = Backend::Github;
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(12)),
            "Ajouter la connexion",
            TaskState::Todo,
        )];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Focus(Focus::Sessions));
        app
    }

    #[test]
    fn the_field_opened_from_the_panel_gets_every_key() {
        let mut app = panel_focused_on_github();
        let press = |app: &mut App, code: KeyCode| {
            let msg = ActiveScreen::new(app).on_key(KeyEvent::from(code));
            if let Some(msg) = msg.clone() {
                update(app, msg);
            }
            msg
        };
        press(&mut app, KeyCode::Char('s'));
        "hello".chars().for_each(|letter| {
            press(&mut app, KeyCode::Char(letter));
        });
        assert_eq!(
            app.field().map(|field| field.input().value().to_owned()),
            Some("hello".to_owned())
        );
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Enter)),
            Some(Msg::SubmitField)
        );
    }

    #[test]
    fn a_window_too_short_still_gives_the_conversation_a_row() {
        assert_eq!(
            ActiveScreen::conversation_size(Size::new(120, 0)),
            Size::new(1, 1)
        );
    }

    #[test]
    fn control_c_reaches_the_conversation() {
        let mut project = Project::new("/repo");
        let task_key = TaskKey::Number(TaskId(16));
        project.tasks = vec![Task {
            target: Some(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job(),
            }),
            ..Task::new(task_key.clone(), "Embed conversations", TaskState::Coding)
        }];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Open(task_key));
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(ActiveScreen::new(&app).on_key(key), Some(Msg::Input(key)));
    }

    #[test]
    fn the_keys_the_panel_leaves_go_to_the_board() {
        let app = panel_focused_on_github();
        assert_eq!(
            ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Char(']'))),
            Some(Msg::MoveTab(Side::Right))
        );
    }
}
