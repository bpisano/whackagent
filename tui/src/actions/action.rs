use crate::domain::{LockPhase, NextStep, TaskId};

/// What the user asks for on tasks of the open project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Put these tasks in a sprint, on the board.
    SetSprint {
        /// The tasks to move.
        tasks: Vec<TaskId>,
        /// The sprint they go to.
        sprint: String,
    },
    /// Cancel these tasks, on the board.
    Cancel {
        /// The tasks to cancel.
        tasks: Vec<TaskId>,
        /// Why, as the user typed it.
        reason: String,
    },
    /// Release the orphan lock of this task, on the board.
    Release {
        /// The task.
        task: TaskId,
        /// The step its lock was taken for.
        phase: LockPhase,
    },
    /// The next step of tasks: their sessions started, then their pull requests merged.
    Next(NextStep),
    /// One background `/wa-update`, bringing the project to the installed plugin version.
    Update,
}

impl Action {
    /// Whether it changes the board, which then needs a fresh fetch.
    #[must_use]
    pub fn changes_board(&self) -> bool {
        match self {
            Self::SetSprint { .. } | Self::Cancel { .. } | Self::Release { .. } => true,
            Self::Next(step) => !step.merges().is_empty(),
            Self::Update => false,
        }
    }
}
