use std::{io, path::PathBuf, time::SystemTime};

use super::{Checkouts, RunError};
use crate::domain::Task;

/// A task as a source listed it, with when that source last changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The task.
    pub task: Task,
    /// When the source last changed it: a task file's write, a board's fetch.
    pub changed_at: SystemTime,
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
