use std::time::Instant;

use super::{Launched, Task, TaskState};

/// One change of tasks sent to the boards, told apart from the ones before and after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChangeId(pub u64);

/// A task put in a new state on screen ahead of its board: it shows there at once, spinning
/// until the board answers, then until the sync shows it there too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTask {
    /// The change its board has to answer.
    pub change: ChangeId,
    /// When the change was made.
    pub at: Instant,
    /// The task as the sync last showed it, else as it was when the change was made.
    pub real: Task,
    /// Whether the sync lists it: a board lists no canceled task.
    pub listed: bool,
    /// The state it shows in meanwhile.
    pub state: TaskState,
    /// Whether the board answered: it spins no more.
    pub settled: bool,
}

impl PendingTask {
    /// `real`, listed by the sync or not, shown in `state` from `at` on, by `change`.
    #[must_use]
    pub const fn new(
        change: ChangeId,
        real: Task,
        listed: bool,
        state: TaskState,
        at: Instant,
    ) -> Self {
        Self {
            change,
            at,
            real,
            listed,
            state,
            settled: false,
        }
    }

    /// The task as the screen shows it meanwhile: among the tasks it was with until the board
    /// answers, a canceled one put back among those of its new state.
    #[must_use]
    pub fn shown(&self) -> Task {
        let place = if self.real.state.is_live() {
            self.real.state
        } else {
            self.state
        };
        Task {
            state: self.state,
            pending: (!self.settled).then_some(place),
            ..self.real.clone()
        }
    }

    /// Whether `synced`, the same task fresh from the sync, none when it lists it no more,
    /// shows the change once the board answered: in its new state, or gone once closed.
    #[must_use]
    pub fn is_confirmed_by(&self, synced: Option<&Task>) -> bool {
        self.settled
            && synced.map_or(!self.state.is_live(), |synced| synced.state == self.state)
    }

    /// Whether it went unconfirmed too long at `now`, as long as a launch may.
    #[must_use]
    pub fn has_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) >= Launched::TIMEOUT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskKey};

    fn task(state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(42)), "Add login", state)
    }

    fn canceled() -> PendingTask {
        PendingTask::new(
            ChangeId(0),
            task(TaskState::Todo),
            true,
            TaskState::Canceled,
            Instant::now(),
        )
    }

    #[test]
    fn shows_its_new_state_spinning_until_the_board_answers() {
        let mut pending = canceled();
        assert_eq!(pending.shown().state, TaskState::Canceled);
        assert_eq!(pending.shown().placed_in(), TaskState::Todo);
        pending.settled = true;
        assert_eq!(pending.shown().pending, None);
        assert_eq!(pending.shown().placed_in(), TaskState::Canceled);
    }

    #[test]
    fn only_the_sync_after_the_answer_confirms_it() {
        let mut pending = canceled();
        assert!(!pending.is_confirmed_by(Some(&task(TaskState::Canceled))));
        pending.settled = true;
        assert!(!pending.is_confirmed_by(Some(&task(TaskState::Todo))));
        assert!(pending.is_confirmed_by(Some(&task(TaskState::Canceled))));
        assert!(pending.is_confirmed_by(None));
    }

    #[test]
    fn a_task_put_back_needs_the_sync_to_list_it() {
        let mut pending =
            PendingTask::new(
                ChangeId(0),
                task(TaskState::Todo),
                false,
                TaskState::Todo,
                Instant::now(),
            );
        pending.settled = true;
        assert!(!pending.is_confirmed_by(None));
        assert!(pending.is_confirmed_by(Some(&task(TaskState::Todo))));
    }
}
