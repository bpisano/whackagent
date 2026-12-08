use super::{Task, TaskKey, TaskState};

/// The open blockers of a task, by what its row shows them as: done and canceled ones left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blockers {
    /// Blockers not delivered yet, `⛔ #46 #47`: the task waits on them.
    pub pending: Vec<String>,
    /// Blockers coded and waiting on the user, `⇡ #41`: the task can stack on their branch.
    pub delivered: Vec<String>,
}

impl Blockers {
    /// The open blockers of `task` among `tasks`, each by its reference. A blocker none of
    /// `tasks` is stays as written, still pending.
    #[must_use]
    pub fn of(task: &Task, tasks: &[Task]) -> Self {
        let mut blockers = Self::default();
        for blocker in &task.blockers {
            let key = TaskKey::from_blocker(blocker);
            let found = tasks.iter().find(|other| other.key == key);
            let label = found
                .and_then(Task::reference)
                .unwrap_or_else(|| blocker.trim().to_owned());
            match found.map(|other| other.state) {
                Some(TaskState::Done | TaskState::Canceled) => {}
                Some(TaskState::ToTest | TaskState::ToClose) => blockers.delivered.push(label),
                _ => blockers.pending.push(label),
            }
        }
        blockers
    }

    /// Whether a blocker not delivered yet holds the task back.
    #[must_use]
    pub fn is_blocked(&self) -> bool {
        !self.pending.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TaskId;

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), "Task", state)
    }

    fn blocked_by(blockers: &[&str]) -> Task {
        Task {
            blockers: blockers.iter().map(|&blocker| blocker.to_owned()).collect(),
            ..task(48, TaskState::Todo)
        }
    }

    #[test]
    fn names_open_blockers_by_their_number() {
        let tasks = [task(46, TaskState::Todo), task(47, TaskState::Coding)];
        let blockers = Blockers::of(&blocked_by(&["#46", "47"]), &tasks);
        assert_eq!(blockers.pending, ["#46", "#47"]);
        assert_eq!(blockers.delivered, Vec::<String>::new());
        assert!(blockers.is_blocked());
    }

    #[test]
    fn leaves_done_and_canceled_blockers_out() {
        let tasks = [task(46, TaskState::Done), task(47, TaskState::Canceled)];
        let blockers = Blockers::of(&blocked_by(&["#46", "#47"]), &tasks);
        assert_eq!(blockers, Blockers::default());
        assert!(!blockers.is_blocked());
    }

    #[test]
    fn a_delivered_blocker_leaves_the_task_ready() {
        let tasks = [task(41, TaskState::ToTest), task(42, TaskState::ToClose)];
        let blockers = Blockers::of(&blocked_by(&["#41", "#42"]), &tasks);
        assert_eq!(blockers.delivered, ["#41", "#42"]);
        assert!(!blockers.is_blocked());
    }

    #[test]
    fn mixed_states_split_pending_from_delivered() {
        let tasks = [
            task(41, TaskState::ToTest),
            task(46, TaskState::Todo),
            task(47, TaskState::Done),
        ];
        let blockers = Blockers::of(&blocked_by(&["#41", "#46", "#47"]), &tasks);
        assert_eq!(blockers.pending, ["#46"]);
        assert_eq!(blockers.delivered, ["#41"]);
    }

    #[test]
    fn an_unknown_blocker_stays_as_written() {
        let blockers = Blockers::of(&blocked_by(&["add-login"]), &[]);
        assert_eq!(blockers.pending, ["add-login"]);
    }

    #[test]
    fn a_files_blocker_reads_as_its_backlog_position() {
        let listed = Task {
            display_index: Some(3),
            ..Task::new(
                TaskKey::Slug("add-login".to_owned()),
                "Add login",
                TaskState::Todo,
            )
        };
        let blockers = Blockers::of(&blocked_by(&["add-login"]), &[listed]);
        assert_eq!(blockers.pending, ["3"]);
    }
}
