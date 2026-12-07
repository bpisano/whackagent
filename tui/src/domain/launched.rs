use std::time::{Duration, Instant};

use super::{Mark, Task, TaskState};

/// A task ⇥ just started a session on, shown in progress before its agent claims it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launched {
    /// When ⇥ started it.
    pub at: Instant,
    /// The task as the sync last showed it.
    pub real: Task,
}

impl Launched {
    /// How long it shows in progress without the sync confirming it: an agent stuck on a
    /// question before its claim, or a close that takes no lock, never does.
    pub const TIMEOUT: Duration = Duration::from_secs(120);

    /// `real`, started at `at`.
    #[must_use]
    pub const fn new(real: Task, at: Instant) -> Self {
        Self { at, real }
    }

    /// The task as the board shows it meanwhile, where its claim will put it: a draft grilled,
    /// a task to do coded, any other in place. It spins.
    #[must_use]
    pub fn shown(&self) -> Task {
        let state = match self.real.state {
            TaskState::Draft => TaskState::Grilling,
            TaskState::Todo => TaskState::Coding,
            state => state,
        };
        Task {
            state,
            mark: Some(Mark::Working),
            ..self.real.clone()
        }
    }

    /// Whether `synced`, the same task fresh from the sync, shows the work started: in progress,
    /// or past the state it was launched from.
    #[must_use]
    pub fn is_confirmed_by(&self, synced: &Task) -> bool {
        synced.is_in_progress() || synced.state != self.real.state
    }

    /// Whether it went unconfirmed too long at `now`.
    #[must_use]
    pub fn has_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) >= Self::TIMEOUT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskKey};

    fn launched(state: TaskState, at: Instant) -> Launched {
        Launched::new(
            Task::new(TaskKey::Number(TaskId(12)), "Add login", state),
            at,
        )
    }

    fn synced(state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(12)), "Add login", state)
    }

    #[test]
    fn a_draft_shows_grilled_and_a_task_to_do_coded() {
        assert_eq!(
            launched(TaskState::Draft, Instant::now()).shown().state,
            TaskState::Grilling
        );
        assert_eq!(
            launched(TaskState::Todo, Instant::now()).shown().state,
            TaskState::Coding
        );
    }

    #[test]
    fn a_task_to_test_or_to_close_stays_in_place_and_spins() {
        for state in [TaskState::ToTest, TaskState::ToClose] {
            let shown = launched(state, Instant::now()).shown();
            assert_eq!(shown.state, state);
            assert!(shown.is_in_progress());
        }
    }

    #[test]
    fn the_sync_confirms_it_once_work_goes_on_or_its_state_moves() {
        let todo = launched(TaskState::Todo, Instant::now());
        assert!(!todo.is_confirmed_by(&synced(TaskState::Todo)));
        assert!(todo.is_confirmed_by(&synced(TaskState::Coding)));
        assert!(todo.is_confirmed_by(&synced(TaskState::ToTest)));
        let held = Task {
            mark: Some(Mark::Working),
            ..synced(TaskState::ToTest)
        };
        assert!(launched(TaskState::ToTest, Instant::now()).is_confirmed_by(&held));
        assert!(
            launched(TaskState::ToClose, Instant::now()).is_confirmed_by(&synced(TaskState::Done))
        );
    }

    #[test]
    fn expires_after_two_minutes() {
        let now = Instant::now();
        let todo = launched(TaskState::Todo, now);
        assert!(!todo.has_expired(now + Duration::from_secs(119)));
        assert!(todo.has_expired(now + Launched::TIMEOUT));
    }
}
