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
        Self::best(copies.into_iter().map(|copy| ((), copy)))
    }

    /// One copy per task, the highest ranked then the newest, in task order; on a tie, the one
    /// met first.
    pub fn best<R: Ord>(copies: impl IntoIterator<Item = (R, Self)>) -> Vec<Self> {
        Self::best_with(copies.into_iter().map(|(rank, copy)| (rank, copy, ())))
            .into_iter()
            .map(|(copy, ())| copy)
            .collect()
    }

    /// As [`Listed::best`], each copy kept with what it came with: where it was read.
    pub fn best_with<R: Ord, T>(copies: impl IntoIterator<Item = (R, Self, T)>) -> Vec<(Self, T)> {
        let mut best: BTreeMap<TaskKey, (R, Self, T)> = BTreeMap::new();
        for (rank, copy, with) in copies {
            match best.get(&copy.task.key) {
                Some((kept_rank, kept, _))
                    if (kept_rank, kept.changed_at) >= (&rank, copy.changed_at) => {}
                _ => {
                    best.insert(copy.task.key.clone(), (rank, copy, with));
                }
            }
        }
        best.into_values()
            .map(|(_, copy, with)| (copy, with))
            .collect()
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

    /// [`Self::list`], or none when the source answers as it did on the last call: nothing to
    /// merge.
    ///
    /// # Errors
    /// [`SourceError`] as [`Self::list`].
    fn list_changed(&self, checkouts: &Checkouts) -> Result<Option<Vec<Listed>>, SourceError> {
        self.list(checkouts).map(Some)
    }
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
