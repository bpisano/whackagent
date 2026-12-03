use std::collections::BTreeSet;

use super::TaskKey;

/// Tasks the user picked to act on together, in task order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection(BTreeSet<TaskKey>);

impl Selection {
    /// Adds `task`, or takes it out when it is already in.
    pub fn toggle(&mut self, task: TaskKey) {
        if !self.0.remove(&task) {
            self.0.insert(task);
        }
    }

    /// Keeps only the tasks `keep` accepts.
    pub fn retain(&mut self, keep: impl FnMut(&TaskKey) -> bool) {
        self.0.retain(keep);
    }

    /// Whether `task` is picked.
    #[must_use]
    pub fn contains(&self, task: &TaskKey) -> bool {
        self.0.contains(task)
    }

    /// How many tasks are picked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nothing is picked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The picked tasks, in task order.
    pub fn tasks(&self) -> impl Iterator<Item = &TaskKey> {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TaskId;

    const LOGIN: TaskKey = TaskKey::Number(TaskId(12));

    #[test]
    fn toggling_twice_leaves_it_out() {
        let mut selection = Selection::default();
        selection.toggle(LOGIN);
        assert!(selection.contains(&LOGIN));
        selection.toggle(LOGIN);
        assert!(selection.is_empty());
    }

    #[test]
    fn lists_its_tasks_in_order() {
        let mut selection = Selection::default();
        selection.toggle(TaskKey::Number(TaskId(13)));
        selection.toggle(LOGIN);
        let tasks: Vec<&TaskKey> = selection.tasks().collect();
        assert_eq!(tasks, [&LOGIN, &TaskKey::Number(TaskId(13))]);
    }
}
