use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use serde::Deserialize;

use super::{Checkouts, Listed, Runner, SourceError};
use crate::domain::{Task, TaskId, TaskKey, TaskState};

const LIVE_STATES: &str = "draft,grilling,todo,coding,to-test,to-close";

/// One ticket of `<backend>-board list`.
#[derive(Debug, Deserialize)]
struct Ticket {
    number: Option<u32>,
    title: String,
    state: Option<TaskState>,
    size: Option<String>,
    sprint: Option<String>,
}

impl Ticket {
    fn into_task(self) -> Option<Task> {
        let number = self.number?;
        let state = self.state.unwrap_or(TaskState::Draft);
        Some(Task {
            size: self.size,
            sprint: self.sprint.filter(|sprint| !sprint.is_empty()),
            ..Task::new(TaskKey::Number(TaskId(number)), self.title, state)
        })
    }
}

/// A plugin board script (`scripts/github-board`, `scripts/plane-board`): both print the same list.
#[derive(Clone)]
pub(super) struct BoardScript {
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

    /// The board's live tasks, stamped with the time they were fetched.
    pub(super) fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        let output = self.runner.run(
            &self.path,
            &["list", "--state", LIVE_STATES],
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{RunError, testing::FakeRunner};

    const LIST: &str = r#"[
        {"number": 10, "title": "Add conversation and task collection", "state": "coding",
         "size": "L", "sprint": "TUI", "url": "https://github.com/o/r/issues/10"},
        {"draft": true, "title": "Idea without issue"},
        {"number": 11, "title": "Show the board", "state": null, "size": null, "sprint": ""}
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
                "/plugin/scripts/plane-board list --state {LIVE_STATES} @ /repo"
            )]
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
