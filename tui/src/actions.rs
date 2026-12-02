//! What the user asks the TUI to do outside it: bring a session's tab to the front, or attach
//! its background job inside the TUI, started first when none runs; or act on tasks, through a
//! skill in a background Claude session or the plugin's board script, never a direct write. Run
//! from the event loop on an update's result, never from a widget; actions on tasks on a worker
//! thread.

mod action;
mod background;
mod open_session;
mod terminal_tab;

pub use action::Action;
pub use open_session::{OpenError, Opened, open};
pub use terminal_tab::FocusError;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    domain::{Backend, TaskKey},
    sources::{BoardScript, RunError, Runner},
};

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
    /// failure.
    ///
    /// # Errors
    /// [`ActionError::NoBoard`] for a board change without a script, [`ActionError::Run`] when
    /// a command fails.
    pub fn run(&self, request: &Request) -> Result<(), ActionError> {
        let root = request.root.as_path();
        match &request.action {
            Action::SetSprint { tasks, sprint } => {
                let board = self.board(request.backend)?;
                tasks
                    .iter()
                    .try_for_each(|&task| board.set_sprint(task, sprint, root))?;
            }
            Action::Cancel { tasks, reason } => {
                let board = self.board(request.backend)?;
                tasks
                    .iter()
                    .try_for_each(|&task| board.cancel(task, reason, root))?;
            }
            Action::Autopilot(tasks) => {
                self.launch(&format!("/wa-autopilot {}", joined(tasks)), root)?;
            }
            Action::Grill(tasks) => tasks
                .iter()
                .try_for_each(|task| self.launch(&format!("/wa-task {task}"), root))?,
            Action::Draft(idea) => self.launch(&format!("/wa-draft {idea}"), root)?,
            Action::Close(task) => self.launch(&format!("/wa-close {task}"), root)?,
        }
        Ok(())
    }

    fn board(&self, backend: Backend) -> Result<BoardScript, ActionError> {
        let plugin_root = self.plugin_root.as_deref().ok_or(ActionError::NoBoard)?;
        BoardScript::of(Arc::clone(&self.runner), plugin_root, backend).ok_or(ActionError::NoBoard)
    }

    /// Starts `command` in a background session of its own, to attach it from the sessions
    /// panel.
    fn launch(&self, command: &str, root: &Path) -> Result<(), RunError> {
        background::start(self.runner.as_ref(), command, root)?;
        Ok(())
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
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::{
        app::{App, Flow, update},
        domain::{Project, Task, TaskId, TaskState},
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

    /// The commands `requests` run, as `program args @ cwd`, a new session's id as `<id>`.
    fn commands(requests: &[Request]) -> anyhow::Result<Vec<String>> {
        let runner = Arc::new(FakeRunner::answering("{}"));
        let actions = Actions::new(runner.clone(), Some(PathBuf::from("/plugin")));
        for request in requests {
            actions.run(request)?;
        }
        Ok(runner.calls().iter().map(|call| without_id(call)).collect())
    }

    fn without_id(call: &str) -> String {
        let Some((before, after)) = call.split_once("--session-id ") else {
            return call.to_owned();
        };
        let (id, rest) = after.split_once(' ').unwrap_or((after, ""));
        assert!(uuid::Uuid::parse_str(id).is_ok(), "{call}");
        format!("{before}--session-id <id> {rest}")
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

    #[test]
    fn autopilot_on_two_picked_tasks_is_one_session() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Char('a')]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg --session-id <id> /wa-autopilot #12,#13 @ /repo/weathr"]
        );
        Ok(())
    }

    #[test]
    fn without_selection_g_grills_the_cursor_task() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[DOWN, KeyCode::Char('g')]);
        assert_eq!(
            commands(&requests)?,
            ["claude --bg --session-id <id> /wa-task #13 @ /repo/weathr"]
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
                "claude --bg --session-id <id> /wa-task #12 @ /repo/weathr",
                "claude --bg --session-id <id> /wa-task #13 @ /repo/weathr",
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
            ["claude --bg --session-id <id> /wa-draft Partager une ville @ /repo/weathr"]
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
            ["claude --bg --session-id <id> /wa-close #12 @ /repo/weathr"]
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
            action: Action::Close(TaskKey::Number(TaskId(12))),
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
