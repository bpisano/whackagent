use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use serde::Deserialize;

use super::{Checkouts, Listed, RunError, Runner, SourceError};
use crate::domain::{Backend, Holder, Lock, LockPhase, Task, TaskId, TaskKey, TaskState};

/// The live states, and done for the sprint of the tasks done since.
const LISTED_STATES: &str = "draft,grilling,todo,coding,to-test,to-close,done";
/// Board script of a GitHub Project.
pub(super) const GITHUB: &str = "github-board";
/// Board script of a Plane project.
pub(super) const PLANE: &str = "plane-board";

/// One ticket of `<backend>-board list`.
#[derive(Debug, Deserialize)]
struct Ticket {
    number: Option<u32>,
    title: String,
    state: Option<TaskState>,
    size: Option<String>,
    sprint: Option<String>,
    #[serde(default)]
    claims: Vec<Claim>,
}

/// A lock on a ticket, with its owner as `list --owners` resolves it.
#[derive(Debug, Deserialize)]
struct Claim {
    phase: LockPhase,
    agent: Option<String>,
    since: Option<String>,
}

impl Claim {
    fn into_lock(self) -> Option<Lock> {
        Some(Lock {
            phase: self.phase,
            holder: Holder {
                agent: self.agent?,
                since: utc(&self.since?)?,
            },
        })
    }
}

impl Ticket {
    fn into_task(self) -> Option<Task> {
        let number = self.number?;
        let state = self.state.unwrap_or(TaskState::Draft);
        let lock = self.claims.into_iter().find_map(Claim::into_lock);
        Some(Task {
            lock,
            size: self.size,
            sprint: self.sprint.filter(|sprint| !sprint.is_empty()),
            ..Task::new(TaskKey::Number(TaskId(number)), self.title, state)
        })
    }
}

/// A plugin board script (`scripts/github-board`, `scripts/plane-board`): both print the same list.
#[derive(Clone)]
pub(crate) struct BoardScript {
    runner: Arc<dyn Runner>,
    path: PathBuf,
}

impl BoardScript {
    /// The script `name` in the plugin's `scripts/`.
    pub(super) fn new(runner: Arc<dyn Runner>, plugin_root: &Path, name: &str) -> Self {
        Self {
            runner,
            path: plugin_root.join("scripts").join(name),
        }
    }

    /// The script `backend` keeps its tasks with, none for task files.
    pub(crate) fn of(
        runner: Arc<dyn Runner>,
        plugin_root: &Path,
        backend: Backend,
    ) -> Option<Self> {
        let name = match backend {
            Backend::Files => return None,
            Backend::Github => GITHUB,
            Backend::Plane => PLANE,
        };
        Some(Self::new(runner, plugin_root, name))
    }

    /// Puts `task` in `sprint`, run from the project at `root`.
    ///
    /// # Errors
    /// [`RunError`] when the script fails.
    pub(crate) fn set_sprint(
        &self,
        task: TaskId,
        sprint: &str,
        root: &Path,
    ) -> Result<(), RunError> {
        let number = task.0.to_string();
        self.runner
            .run(&self.path, &["set-field", &number, "sprint", sprint], root)?;
        Ok(())
    }

    /// Cancels `task` for `reason`, run from the project at `root`.
    ///
    /// # Errors
    /// [`RunError`] when the script fails.
    pub(crate) fn cancel(&self, task: TaskId, reason: &str, root: &Path) -> Result<(), RunError> {
        let number = task.0.to_string();
        self.runner
            .run(&self.path, &["cancel", &number, "--reason", reason], root)?;
        Ok(())
    }

    /// Puts the canceled `task` back in `state`, its issue reopened, run from the project at
    /// `root`.
    ///
    /// # Errors
    /// [`RunError`] when the script fails.
    pub(crate) fn restore(
        &self,
        task: TaskId,
        state: TaskState,
        root: &Path,
    ) -> Result<(), RunError> {
        let number = task.0.to_string();
        self.runner.run(
            &self.path,
            &["set-state", &number, state.name(), "--reopen"],
            root,
        )?;
        Ok(())
    }

    /// Releases the `phase` lock on `task` for `reason`, run from the project at `root`.
    ///
    /// # Errors
    /// [`RunError`] when the script fails.
    pub(crate) fn release(
        &self,
        task: TaskId,
        phase: LockPhase,
        reason: &str,
        root: &Path,
    ) -> Result<(), RunError> {
        let number = task.0.to_string();
        self.runner.run(
            &self.path,
            &["release", &number, phase.name(), "--reason", reason],
            root,
        )?;
        Ok(())
    }

    /// The board's live and done tasks, stamped with the time they were fetched.
    pub(super) fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        let output = self.runner.run(
            &self.path,
            &["list", "--state", LISTED_STATES, "--owners"],
            &checkouts.root,
        )?;
        let tickets: Vec<Ticket> = serde_json::from_str(&output)?;
        let changed_at = SystemTime::now();
        Ok(tickets
            .into_iter()
            .filter_map(Ticket::into_task)
            .map(|task| Listed { task, changed_at })
            .collect())
    }
}

/// `2026-12-02T10:30:00Z`, as GitHub dates commits.
fn utc(text: &str) -> Option<SystemTime> {
    humantime::parse_rfc3339(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{RunError, testing::FakeRunner};
    use std::time::Duration;

    const LIST: &str = r#"[
        {"number": 10, "title": "Add conversation and task collection", "state": "coding",
         "size": "L", "sprint": "TUI", "url": "https://github.com/o/r/issues/10"},
        {"draft": true, "title": "Idea without issue"},
        {"number": 11, "title": "Show the board", "state": null, "size": null, "sprint": ""},
        {"number": 14, "title": "Link sessions", "state": "coding", "claims": [
            {"phase": "coding", "agent": "alice-mbp:/Users/alice/repo", "since": "2026-12-02T10:30:00Z"}
        ]}
    ]"#;

    fn script(runner: FakeRunner) -> BoardScript {
        BoardScript::new(Arc::new(runner), Path::new("/plugin"), "github-board")
    }

    #[test]
    fn lists_numbered_tickets() -> anyhow::Result<()> {
        let listed = script(FakeRunner::answering(LIST)).list(&Checkouts::sample())?;
        let tasks: Vec<_> = listed.into_iter().map(|listed| listed.task).collect();
        assert_eq!(
            tasks,
            vec![
                Task {
                    size: Some("L".to_owned()),
                    sprint: Some("TUI".to_owned()),
                    ..Task::new(
                        TaskKey::Number(TaskId(10)),
                        "Add conversation and task collection",
                        TaskState::Coding
                    )
                },
                Task::new(
                    TaskKey::Number(TaskId(11)),
                    "Show the board",
                    TaskState::Draft
                ),
                Task {
                    lock: Some(Lock {
                        phase: LockPhase::Coding,
                        holder: Holder {
                            agent: "alice-mbp:/Users/alice/repo".to_owned(),
                            since: SystemTime::UNIX_EPOCH + Duration::from_mins(29_936_790),
                        },
                    }),
                    ..Task::new(
                        TaskKey::Number(TaskId(14)),
                        "Link sessions",
                        TaskState::Coding
                    )
                },
            ]
        );
        Ok(())
    }

    #[test]
    fn asks_the_script_for_live_states_in_the_project() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::answering("[]"));
        let script = BoardScript::new(runner.clone(), Path::new("/plugin"), "plane-board");
        script.list(&Checkouts::sample())?;
        assert_eq!(
            runner.calls(),
            vec![format!(
                "/plugin/scripts/plane-board list --state {LISTED_STATES} --owners @ /repo"
            )]
        );
        Ok(())
    }

    #[test]
    fn reads_a_github_date() {
        assert_eq!(
            utc("1970-01-02T00:00:01Z"),
            Some(SystemTime::UNIX_EPOCH + Duration::from_secs(86_401))
        );
        assert_eq!(
            utc("2000-03-01T00:00:00Z"),
            Some(SystemTime::UNIX_EPOCH + Duration::from_hours(264_408))
        );
        assert_eq!(utc("yesterday"), None);
        assert_eq!(utc("2026-13-45T00:00:00Z"), None);
    }

    #[test]
    fn task_files_have_no_script() {
        let runner = Arc::new(FakeRunner::answering("{}"));
        assert!(BoardScript::of(runner, Path::new("/plugin"), Backend::Files).is_none());
    }

    #[test]
    fn sets_a_sprint_in_the_project() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::answering("{}"));
        let script = BoardScript::of(runner.clone(), Path::new("/plugin"), Backend::Plane)
            .ok_or_else(|| anyhow::anyhow!("a Plane project has a script"))?;
        script.set_sprint(TaskId(12), "Login", Path::new("/repo"))?;
        assert_eq!(
            runner.calls(),
            ["/plugin/scripts/plane-board set-field 12 sprint Login @ /repo"]
        );
        Ok(())
    }

    #[test]
    fn cancels_with_its_reason() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::answering("{}"));
        BoardScript::new(runner.clone(), Path::new("/plugin"), GITHUB).cancel(
            TaskId(12),
            "plus utile",
            Path::new("/repo"),
        )?;
        assert_eq!(
            runner.calls(),
            ["/plugin/scripts/github-board cancel 12 --reason plus utile @ /repo"]
        );
        Ok(())
    }

    #[test]
    fn releases_a_lock_with_its_reason() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::answering("{}"));
        BoardScript::new(runner.clone(), Path::new("/plugin"), GITHUB).release(
            TaskId(12),
            LockPhase::Coding,
            "released from the TUI",
            Path::new("/repo"),
        )?;
        assert_eq!(
            runner.calls(),
            [
                "/plugin/scripts/github-board release 12 coding --reason released from the TUI @ /repo"
            ]
        );
        Ok(())
    }

    #[test]
    fn a_failing_script_is_an_error() {
        let failing = FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("gh"),
            stderr: "offline".to_owned(),
        });
        assert!(matches!(
            script(failing).list(&Checkouts::sample()),
            Err(SourceError::Run(_))
        ));
    }
}
