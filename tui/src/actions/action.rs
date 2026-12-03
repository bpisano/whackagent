use crate::domain::{LockPhase, TaskId, TaskKey};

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
    /// One background autopilot over these tasks.
    Autopilot(Vec<TaskKey>),
    /// One grilling conversation per task.
    Grill(Vec<TaskKey>),
    /// Note this idea as a draft task.
    Draft(String),
    /// One background close over these tasks, one after the other.
    Close(Vec<TaskKey>),
    /// One background `/wa-update`, bringing the project to the installed plugin version.
    Update,
}

impl Action {
    /// Whether it changes the board, which then needs a fresh fetch.
    #[must_use]
    pub const fn changes_board(&self) -> bool {
        match self {
            Self::SetSprint { .. } | Self::Cancel { .. } | Self::Release { .. } => true,
            Self::Autopilot(_)
            | Self::Grill(_)
            | Self::Draft(_)
            | Self::Close(_)
            | Self::Update => false,
        }
    }
}
