use crate::domain::{JobId, LockPhase, NextStep, TaskId, TaskKey, TaskState};

/// What the user asks for on tasks of the open project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Put these tasks in a sprint, on the board or in their task files.
    SetSprint {
        /// The tasks to move.
        tasks: Vec<TaskKey>,
        /// The sprint they go to.
        sprint: String,
    },
    /// Cancel these tasks, on the board or in their task files.
    Cancel {
        /// The tasks to cancel.
        tasks: Vec<TaskKey>,
    },
    /// Put these canceled tasks back, each in its state: a cancel undone.
    Restore {
        /// The tasks, each with the state it goes back to.
        tasks: Vec<(TaskKey, TaskState)>,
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
    /// Stop this background job: a new request the user left without sending anything.
    Stop(JobId),
}

impl Action {
    /// The tasks it changes that the screen already shows changed, waiting for its answer:
    /// none for an action shown once done.
    #[must_use]
    pub fn shown_ahead(&self) -> Option<Vec<TaskKey>> {
        match self {
            Self::Cancel { tasks } => Some(tasks.clone()),
            Self::Restore { tasks } => Some(tasks.iter().map(|(task, _)| task.clone()).collect()),
            Self::SetSprint { .. }
            | Self::Release { .. }
            | Self::Next(_)
            | Self::Update
            | Self::Stop(_) => None,
        }
    }

    /// Whether it changes task states, which then need a fresh read.
    #[must_use]
    pub fn changes_board(&self) -> bool {
        match self {
            Self::SetSprint { .. }
            | Self::Cancel { .. }
            | Self::Restore { .. }
            | Self::Release { .. } => true,
            Self::Next(step) => !step.merges().is_empty(),
            Self::Update | Self::Stop(_) => false,
        }
    }
}
