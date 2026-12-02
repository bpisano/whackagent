//! App state, the messages that change it, and the one `update` applying them.

use crate::domain::Project;

/// What fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The open project's board.
    Board,
    /// The legend, over the board.
    Help,
}

/// A change asked by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    /// Show the legend.
    ShowHelp,
    /// Back to the board.
    HideHelp,
    /// Leave the TUI.
    Quit,
}

/// Whether the event loop goes on after an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Draw the next frame.
    Continue,
    /// Restore the terminal and exit.
    Quit,
}

/// Everything the TUI shows, owned in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    projects: Vec<Project>,
    open: Option<usize>,
    mode: Mode,
}

impl App {
    /// The board of `projects`, the first one open.
    #[must_use]
    pub fn new(projects: Vec<Project>) -> Self {
        let open = (!projects.is_empty()).then_some(0);
        Self {
            projects,
            open,
            mode: Mode::Board,
        }
    }

    /// Projects, in tab order.
    #[must_use]
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// Index of the open project, none when there is no project.
    #[must_use]
    pub const fn open(&self) -> Option<usize> {
        self.open
    }

    /// What fills the screen.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }
}

/// Applies `msg` to `app`.
pub fn update(app: &mut App, msg: Msg) -> Flow {
    match msg {
        Msg::ShowHelp => app.mode = Mode::Help,
        Msg::HideHelp => app.mode = Mode::Board,
        Msg::Quit => return Flow::Quit,
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_first_project() {
        let app = App::new(vec![Project::new("weathr"), Project::new("whackagent")]);
        assert_eq!(app.open(), Some(0));
    }

    #[test]
    fn opens_nothing_without_projects() {
        assert_eq!(App::new(Vec::new()).open(), None);
    }

    #[test]
    fn show_help_switches_to_the_legend() {
        let mut app = App::new(Vec::new());
        assert_eq!(update(&mut app, Msg::ShowHelp), Flow::Continue);
        assert_eq!(app.mode(), Mode::Help);
    }

    #[test]
    fn hide_help_goes_back_to_the_board() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        update(&mut app, Msg::HideHelp);
        assert_eq!(app.mode(), Mode::Board);
    }

    #[test]
    fn quit_stops_the_loop() {
        assert_eq!(update(&mut App::new(Vec::new()), Msg::Quit), Flow::Quit);
    }
}
