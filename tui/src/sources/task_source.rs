use std::{collections::BTreeMap, io, path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{Checkouts, RunError};
use crate::domain::{Task, TaskKey};

/// A task as a source listed it, with when that source last changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    /// The task.
    pub task: Task,
    /// When the source last changed it: a task file's write, a commit, a board's fetch.
    pub changed_at: SystemTime,
}

impl Listed {
    /// One copy per task, the newest, in task order; on a tie, the one met first.
    pub fn newest(copies: impl IntoIterator<Item = Self>) -> Vec<Self> {
        let mut newest: BTreeMap<TaskKey, Self> = BTreeMap::new();
        for copy in copies {
            match newest.get(&copy.task.key) {
                Some(kept) if kept.changed_at >= copy.changed_at => {}
                _ => {
                    newest.insert(copy.task.key.clone(), copy);
                }
            }
        }
        newest.into_values().collect()
    }
}

/// A source whose tasks could not be listed.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// Its command failed: `gh` offline, token missing.
    #[error(transparent)]
    Run(#[from] RunError),
    /// Its command printed something else than a task list.
    #[error("reading the task list")]
    Parse(#[from] serde_json::Error),
    /// A task folder could not be read.
    #[error("reading {}", .path.display())]
    Read {
        /// The folder or file.
        path: PathBuf,
        /// Why it failed.
        source: io::Error,
    },
}

/// Where a project's task states live: task files, a GitHub board, a Plane project.
pub trait TaskSource: Send + Sync {
    /// The tasks of the project checked out at `checkouts`.
    ///
    /// # Errors
    /// [`SourceError`] when the source can't be read: the caller keeps its last tasks.
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskState};

    fn copy(number: u32) -> Listed {
        Listed {
            task: Task::new(TaskKey::Number(TaskId(number)), "x", TaskState::Todo),
            changed_at: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn the_newest_copies_come_in_task_order() {
        let keys: Vec<TaskKey> = Listed::newest([copy(12), copy(3), copy(7)])
            .into_iter()
            .map(|listed| listed.task.key)
            .collect();
        assert_eq!(
            keys,
            [3, 7, 12].map(|number| TaskKey::Number(TaskId(number)))
        );
    }
}
