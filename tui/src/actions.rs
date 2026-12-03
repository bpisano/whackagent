//! What the user asks the TUI to do outside it: bring a session's tab to the front, or attach
//! its background job inside the TUI, started first when none runs; or act on tasks, through a
//! skill in a background Claude session or the plugin's board script, never a direct write. Run
//! from the event loop on an update's result, never from a widget; actions on tasks on a worker
//! thread.

mod action;
mod background;
mod link_job;
mod open_session;
mod terminal_tab;

pub use action::Action;
pub use link_job::{JobLink, JobLinker, LinkError};
pub use open_session::{OpenError, attach, background_job};
pub use terminal_tab::FocusError;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    domain::{Backend, JobId, TaskKey},
    sources::{BoardScript, RunError, Runner},
};

/// Why the TUI releases a lock, as the board's comment says it.
const RELEASE_REASON: &str = "released from the TUI";
/// The skill that brings a project to the installed plugin version.
const UPDATE: &str = "/wa-update";

/// An action on the project checked out at `root`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The project's main checkout, where every command runs.
    pub root: PathBuf,
    /// Where its task states live.
    pub backend: Backend,
    /// What to do.
    pub action: Action,
}

/// An action that didn't go through.
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    /// The project's board has no script: task files, or the plugin wasn't found.
    #[error("script du board introuvable")]
    NoBoard,
    /// A command failed.
    #[error(transparent)]
    Run(#[from] RunError),
}

/// Runs actions with real or fake processes.
#[derive(Clone)]
pub struct Actions {
    runner: Arc<dyn Runner>,
    plugin_root: Option<PathBuf>,
}

impl Actions {
    /// Runs through `runner`, the board scripts taken from the plugin at `plugin_root`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>, plugin_root: Option<PathBuf>) -> Self {
        Self {
            runner,
            plugin_root,
        }
    }

    /// Runs `request`, one command per task when the command takes one. Stops at the first
    /// failure. The background job it started, when it started a single one.
    ///
    /// # Errors
    /// [`ActionError::NoBoard`] for a board change without a script, [`ActionError::Run`] when
    /// a command fails.
    pub fn run(&self, request: &Request) -> Result<Option<JobId>, ActionError> {
        let root = request.root.as_path();
        let job = match &request.action {
            Action::SetSprint { tasks, sprint } => {
                let board = self.board(request.backend)?;
                tasks
                    .iter()
                    .try_for_each(|&task| board.set_sprint(task, sprint, root))?;
                None
            }
            Action::Cancel { tasks, reason } => {
                let board = self.board(request.backend)?;
                tasks
                    .iter()
                    .try_for_each(|&task| board.cancel(task, reason, root))?;
                None
            }
            Action::Release { task, phase } => {
                self.board(request.backend)?
                    .release(*task, *phase, RELEASE_REASON, root)?;
                None
            }
            Action::Autopilot(tasks) => {
                self.launch(&format!("/wa-autopilot {}", joined(tasks)), root)?
            }
            Action::Grill(tasks) => {
                tasks.iter().try_for_each(|task| {
                    self.launch(&format!("/wa-task {task}"), root).map(drop)
                })?;
                None
            }
            Action::Draft(idea) => self.launch(&format!("/wa-draft {idea}"), root)?,
            Action::Close(tasks) => self.launch(&format!("/wa-close {}", joined(tasks)), root)?,
            Action::Update => self.launch(UPDATE, root)?,
        };
        Ok(job)
    }

    fn board(&self, backend: Backend) -> Result<BoardScript, ActionError> {
        let plugin_root = self.plugin_root.as_deref().ok_or(ActionError::NoBoard)?;
        BoardScript::of(Arc::clone(&self.runner), plugin_root, backend).ok_or(ActionError::NoBoard)
    }

    /// Starts `command` in a background session of its own, to attach it from the sessions
    /// panel. Its job, when `claude --bg` named it.
    fn launch(&self, command: &str, root: &Path) -> Result<Option<JobId>, RunError> {
        background::start(self.runner.as_ref(), command, root)
            .map(|printed| background::job_of(&printed))
    }
}

/// `#12,#13`.
fn joined(tasks: &[TaskKey]) -> String {
    tasks
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::{
        app::{App, Flow, update},
        domain::{Holder, Lock, LockPhase, Mark, Project, Task, TaskId, TaskState},
        screens::ActiveScreen,
        sources::testing::FakeRunner,
    };

    fn task(number: u32, title: &str) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, TaskState::Todo)
    }

    fn weathr() -> App {
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![
            task(12, "Ajouter la connexion"),
            task(13, "Ajouter la déconnexion"),
            task(14, "Changer le mot de passe"),
        ];
        App::new(vec![project])
    }

    fn typed(text: &str) -> Vec<KeyCode> {
        text.chars().map(KeyCode::Char).collect()
    }

    /// Presses `keys` in order, and the requests the board hands to the event loop.
    fn press(app: &mut App, keys: &[KeyCode]) -> Vec<Request> {
        let mut requests = Vec::new();
        for &code in keys {
            let key = KeyEvent::new(code, KeyModifiers::NONE);
            let Some(msg) = ActiveScreen::new(app).on_key(key) else {
                continue;
            };
            if let Flow::Act(request) = update(app, msg) {
                requests.push(request);
            }
        }
        requests
    }

    /// The commands `requests` run, as `program args @ cwd`.
    fn commands(requests: &[Request]) -> anyhow::Result<Vec<String>> {
        let runner = Arc::new(FakeRunner::answering("{}"));
        let actions = Actions::new(runner.clone(), Some(PathBuf::from("/plugin")));
        for request in requests {
            actions.run(request)?;
        }
        Ok(runner.calls())
    }

    const SPACE: KeyCode = KeyCode::Char(' ');
    const DOWN: KeyCode = KeyCode::Char('j');

    #[test]
    fn three_picked_tasks_go_to_the_typed_sprint() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut keys = vec![SPACE, DOWN, SPACE, DOWN, SPACE, KeyCode::Char('s')];
        keys.extend(typed("Login"));
        keys.push(KeyCode::Enter);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            [12, 13, 14].map(|number| format!(
                "/plugin/scripts/github-board set-field {number} sprint Login @ /repo/weathr"
            ))
        );
        assert_eq!((app.field(), app.selection()), (None, None));
        Ok(())
    }

    #[test]
    fn a_blank_reason_cancels_nothing() {
        let mut app = weathr();
        let requests = press(&mut app, &[KeyCode::Char('x'), KeyCode::Enter]);
        assert_eq!(requests, Vec::new());
        assert!(app.field().is_some());
    }

    #[test]
    fn escape_leaves_the_reason_field_without_change() {
        let mut app = weathr();
        let picked = press(&mut app, &[SPACE]);
        let mut keys = vec![KeyCode::Char('x')];
        keys.extend(typed("doublon"));
        keys.push(KeyCode::Esc);
        let requests = press(&mut app, &keys);
        assert_eq!((picked, requests), (Vec::new(), Vec::new()));
        assert_eq!(app.field(), None);
        assert_eq!(app.selection().map(crate::domain::Selection::len), Some(1));
    }

    #[test]
    fn a_reason_cancels_the_cursor_task() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut keys = vec![KeyCode::Char('x')];
        keys.extend(typed("doublon de #13"));
        keys.push(KeyCode::Enter);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            ["/plugin/scripts/github-board cancel 12 --reason doublon de #13 @ /repo/weathr"]
        );
        Ok(())
    }

    /// Weathr on GitHub, task 12 locked in coding by alice, marked by `mark`.
    fn locked_by_alice(mark: fn(Holder) -> Mark) -> App {
        let holder = Holder {
            agent: "alice-mbp:/Users/alice/weathr".to_owned(),
            since: SystemTime::UNIX_EPOCH,
        };
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: holder.clone(),
            }),
            mark: Some(mark(holder)),
            ..task(12, "Ajouter la connexion")
        }];
        App::new(vec![project])
    }

    #[test]
    fn a_confirmed_release_frees_the_orphan_lock() -> anyhow::Result<()> {
        let mut app = locked_by_alice(Mark::Orphan);
        let requests = press(&mut app, &[KeyCode::Char('R'), KeyCode::Enter]);
        assert_eq!(
            commands(&requests)?,
            [
                "/plugin/scripts/github-board release 12 coding --reason released from the TUI @ /repo/weathr"
            ]
        );
        Ok(())
    }

    #[test]
    fn r_on_a_lock_still_fresh_releases_nothing() {
        let mut app = locked_by_alice(Mark::Held);
        let requests = press(&mut app, &[KeyCode::Char('R'), KeyCode::Enter]);
        assert_eq!((requests, app.field()), (Vec::new(), None));
    }

    #[test]
    fn autopilot_on_two_picked_tasks_is_one_session() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Char('a')]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg /wa-autopilot #12,#13 @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn without_selection_g_grills_the_cursor_task() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[DOWN, KeyCode::Char('g')]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg /wa-task #13 @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn g_grills_each_picked_task_in_its_own_session() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Char('g')]);
        assert_eq!(
            commands(&requests)?,
            [
                "claude --bg /wa-task #12 @ /repo/weathr",
                "claude --bg /wa-task #13 @ /repo/weathr",
            ]
        );
        Ok(())
    }

    #[test]
    fn an_idea_becomes_a_draft() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut keys = vec![KeyCode::Char('n')];
        keys.extend(typed("Partager une ville"));
        keys.push(KeyCode::Enter);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg /wa-draft Partager une ville @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn c_closes_only_a_task_to_close() -> anyhow::Result<()> {
        let mut app = weathr();
        assert_eq!(press(&mut app, &[KeyCode::Char('c')]), Vec::new());
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(12)),
            "Ajouter la connexion",
            TaskState::ToClose,
        )];
        update(&mut app, crate::app::Msg::Projects(vec![project]));
        let requests = press(&mut app, &[KeyCode::Char('c')]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg /wa-close #12 @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn enter_on_the_update_row_runs_wa_update_once_in_the_background() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![task(12, "Ajouter la connexion")];
        project.versions = Some(crate::domain::PluginVersions {
            stamp: Some("0.41.0".to_owned()),
            installed: Some("0.42.1".to_owned()),
        });
        update(&mut app, crate::app::Msg::Projects(vec![project]));
        let requests = press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg /wa-update @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn tab_completes_a_live_sprint() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![Task {
            sprint: Some("Login".to_owned()),
            ..task(12, "Ajouter la connexion")
        }];
        update(&mut app, crate::app::Msg::Projects(vec![project]));
        let mut keys = vec![KeyCode::Char('s')];
        keys.extend(typed("lo"));
        keys.extend([KeyCode::Tab, KeyCode::Enter]);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            ["/plugin/scripts/github-board set-field 12 sprint Login @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn task_files_offer_no_board_change() {
        let mut project = Project::new("/repo/notes");
        project.tasks = vec![task(12, "Ajouter la connexion")];
        let mut app = App::new(vec![project]);
        let requests = press(&mut app, &[KeyCode::Char('s'), KeyCode::Char('x')]);
        assert_eq!(requests, Vec::new());
        assert_eq!(app.field(), None);
    }

    #[test]
    fn a_failing_command_says_why() {
        let runner = Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("claude"),
            stderr: "not logged in".to_owned(),
        }));
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Close(vec![TaskKey::Number(TaskId(12))]),
        };
        let error = Actions::new(runner, None).run(&request);
        assert!(matches!(error, Err(ActionError::Run(_))));
    }

    #[test]
    fn a_board_change_without_the_plugin_says_so() {
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Cancel {
                tasks: vec![TaskId(12)],
                reason: "doublon".to_owned(),
            },
        };
        let error = Actions::new(Arc::new(FakeRunner::answering("{}")), None).run(&request);
        assert!(matches!(error, Err(ActionError::NoBoard)));
    }
}
