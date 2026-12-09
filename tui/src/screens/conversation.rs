use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::Color,
    widgets::Widget,
};
use tui_term::widget::PseudoTerminal;

use crate::{
    app::{App, Msg, Subject},
    components::{Badge, NavBar, Shortcut},
    theme::{Tone, glyphs, spacing},
};

const DETACH: Shortcut = Shortcut::new(glyphs::CONTROL_Z, "quitter");
const STARTING: &str = "démarrage de la session…";
const NEW: &str = "nouvelle conversation";

/// A task's conversation: the nav bar, then its `claude attach` screen.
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

    /// Where the conversation's screen goes in a window of `area`.
    #[must_use]
    pub fn terminal_area(area: Rect) -> Rect {
        let [_, _, terminal] = Self::layout(area);
        terminal
    }

    /// The message `key` asks for: `ctrl+z` leaves, every other key goes to the conversation.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        Some(
            if key.code == KeyCode::Char('z') && key.modifiers.contains(KeyModifiers::CONTROL) {
                Msg::Detach
            } else {
                Msg::Input(key)
            },
        )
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

impl Widget for Conversation<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [nav, _, body] = Self::layout(area);
        let conversation = self.app.conversation();
        let title = conversation.map_or("", |(project, _)| project.name());
        let hue = conversation.map_or(Color::Reset, |(project, _)| self.app.hue(project).color());
        let subtitle = conversation.map(|(_, subject)| match subject {
            Subject::Task(task) => format!("{} {}", task.key, task.title),
            Subject::Session(session) => session.title.clone(),
            Subject::New => NEW.to_owned(),
        });
        let mut nav_bar = NavBar::in_project(title, hue).with_shortcut(DETACH);
        if let Some(subtitle) = &subtitle {
            nav_bar = nav_bar.with_subtitle(subtitle);
        }
        let failure = self
            .app
            .attach_failed()
            .map(|code| format!("claude attach s'est arrêté (code {code})"));
        if let Some(failure) = &failure {
            nav_bar = nav_bar.with_notice(Badge::new(failure, Tone::Danger));
        } else if self.app.is_starting() {
            nav_bar = nav_bar.with_notice(Badge::new(STARTING, Tone::Dim));
        }
        nav_bar.render(nav, buf);
        if let Some(terminal) = self.terminal {
            PseudoTerminal::new(terminal).render(body, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Flow, Mode, ReleaseMsg, update},
        domain::{Project, SessionId, SessionTarget, Task, TaskId, TaskKey, TaskState},
    };
    use ratatui::{Terminal, backend::TestBackend, style::Modifier};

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
            frame.render_widget(Conversation::new(&app, None), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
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
            frame.render_widget(Conversation::new(&app, Some(parser.screen())), frame.area());
        })?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn the_terminal_fills_the_window_under_the_nav_bar() {
        assert_eq!(
            Conversation::terminal_area(Rect::new(0, 0, 120, 40)),
            Rect::new(0, 2, 120, 38)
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
            frame.render_widget(Conversation::new(&app, None), frame.area());
        })?;
        let nav: String = (0..90)
            .map(|x| terminal.backend().buffer()[(x, 0)].symbol().to_owned())
            .collect();
        assert!(!nav.contains("disponible"));
        Ok(())
    }
}
