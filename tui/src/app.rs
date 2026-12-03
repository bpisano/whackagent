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

/// Slow work in flight: board and pull request fetches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncProgress {
    /// Fetches finished.
    pub done: usize,
    /// Fetches started.
    pub total: usize,
}

/// A change asked by the user or brought by the sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Show the legend.
    ShowHelp,
    /// Back to the board.
    HideHelp,
    /// Fetch every source now.
    Refresh,
    /// Leave the TUI.
    Quit,
    /// The projects as the sync sees them now: the cached snapshot first, then live data.
    Projects(Vec<Project>),
    /// Slow work in flight, none once it all landed.
    Progress(Option<SyncProgress>),
}

/// The sync's progress as shown: only the first sync after launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launch {
    /// Every project not yet answered once.
    Syncing(Option<SyncProgress>),
    /// Every project answered once: later refreshes are silent.
    Synced,
}

/// What the event loop does after an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Draw the next frame.
    Continue,
    /// Ask the sync to fetch every source now, then draw.
    Refresh,
    /// Restore the terminal and exit.
    Quit,
}

/// Everything the TUI shows, owned in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    projects: Option<Vec<Project>>,
    open: Option<usize>,
    mode: Mode,
    launch: Launch,
}

impl App {
    /// The board of `projects`, the first one open.
    #[must_use]
    pub fn new(projects: Vec<Project>) -> Self {
        Self {
            open: (!projects.is_empty()).then_some(0),
            projects: Some(projects),
            mode: Mode::Board,
            launch: Launch::Syncing(None),
        }
    }

    /// The board before the sync sent anything.
    #[must_use]
    pub const fn loading() -> Self {
        Self {
            projects: None,
            open: None,
            mode: Mode::Board,
            launch: Launch::Syncing(None),
        }
    }

    /// Projects, in tab order.
    #[must_use]
    pub fn projects(&self) -> &[Project] {
        self.projects.as_deref().unwrap_or_default()
    }

    /// Whether the sync has sent no project yet.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        self.projects.is_none()
    }

    /// Index of the open project, none when there is no project.
    #[must_use]
    pub const fn open(&self) -> Option<usize> {
        self.open
    }

    /// The open project.
    #[must_use]
    pub fn open_project(&self) -> Option<&Project> {
        self.projects().get(self.open?)
    }

    /// What fills the screen.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Slow work in flight during the first sync after launch, none after it.
    #[must_use]
    pub const fn progress(&self) -> Option<SyncProgress> {
        match self.launch {
            Launch::Syncing(progress) => progress,
            Launch::Synced => None,
        }
    }

    fn set_projects(&mut self, projects: Vec<Project>) {
        let open_root = self
            .open_project()
            .map(|project| project.root().to_path_buf());
        let kept = open_root.and_then(|root| {
            projects
                .iter()
                .position(|project| project.root() == root.as_path())
        });
        self.open = kept.or_else(|| (!projects.is_empty()).then_some(0));
        self.projects = Some(projects);
    }
}

/// Applies `msg` to `app`.
pub fn update(app: &mut App, msg: Msg) -> Flow {
    match msg {
        Msg::ShowHelp => app.mode = Mode::Help,
        Msg::HideHelp => app.mode = Mode::Board,
        Msg::Refresh => return Flow::Refresh,
        Msg::Quit => return Flow::Quit,
        Msg::Projects(projects) => app.set_projects(projects),
        Msg::Progress(progress) => {
            app.launch = match (app.launch, progress) {
                (Launch::Syncing(_), Some(progress)) => Launch::Syncing(Some(progress)),
                (Launch::Syncing(_), None) | (Launch::Synced, _) => Launch::Synced,
            };
        }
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

    #[test]
    fn refresh_asks_the_sync() {
        assert_eq!(
            update(&mut App::new(Vec::new()), Msg::Refresh),
            Flow::Refresh
        );
    }

    #[test]
    fn the_first_projects_end_the_loading() {
        let mut app = App::loading();
        update(&mut app, Msg::Projects(vec![Project::new("weathr")]));
        assert!(!app.is_loading());
        assert_eq!(app.open(), Some(0));
    }

    #[test]
    fn new_projects_keep_the_open_tab() {
        let mut app = App::new(vec![Project::new("weathr"), Project::new("whackagent")]);
        app.open = Some(1);
        update(
            &mut app,
            Msg::Projects(vec![
                Project::new("api"),
                Project::new("weathr"),
                Project::new("whackagent"),
            ]),
        );
        assert_eq!(app.open_project().map(Project::name), Some("whackagent"));
    }

    #[test]
    fn progress_shows_until_the_sync_lands() {
        let mut app = App::loading();
        let progress = SyncProgress { done: 1, total: 3 };
        update(&mut app, Msg::Progress(Some(progress)));
        assert_eq!(app.progress(), Some(progress));
        update(&mut app, Msg::Progress(None));
        assert_eq!(app.progress(), None);
    }

    #[test]
    fn the_sync_progress_shows_at_launch_only() {
        let mut app = App::loading();
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 2 })),
        );
        update(&mut app, Msg::Progress(None));
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 1 })),
        );
        assert_eq!(app.progress(), None);
    }
}
