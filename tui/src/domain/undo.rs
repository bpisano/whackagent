//! What `u` undoes and `r` redoes: the reversible actions taken in the TUI, on one stack for the
//! whole TUI, kept in memory only.

use std::path::{Path, PathBuf};

use super::{JournalEvent, Task, TaskKey, WorkspaceId};

/// A task given to another workspace, or taken out of any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMove {
    /// The task.
    pub task: TaskKey,
    /// The workspace that held it, none for a task no workspace held.
    pub from: Option<WorkspaceId>,
    /// The workspace it goes to, none to take it out of any.
    pub to: Option<WorkspaceId>,
}

/// The tab of a project, and its place among the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectTab {
    /// The project's main checkout.
    pub root: PathBuf,
    /// Its place, the first tab's being 0.
    pub at: usize,
}

/// An action the TUI can take back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reversible {
    /// These tasks canceled, each with its project's main checkout, as it was before.
    Cancel(Vec<(PathBuf, Task)>),
    /// These canceled tasks put back, each with its project's main checkout, in the state it
    /// goes back to.
    Restore(Vec<(PathBuf, Task)>),
    /// These workspaces archived.
    Archive(Vec<WorkspaceId>),
    /// These archived workspaces back in the inbox.
    Unarchive(Vec<WorkspaceId>),
    /// These tasks moved between workspaces.
    Move(Vec<TaskMove>),
    /// This project's tab taken out.
    RemoveProject(ProjectTab),
    /// This project's tab put back at its place.
    AddProject(ProjectTab),
}

impl Reversible {
    /// The action taking this one back.
    #[must_use]
    pub fn inverse(&self) -> Self {
        match self {
            Self::Cancel(tasks) => Self::Restore(tasks.clone()),
            Self::Restore(tasks) => Self::Cancel(tasks.clone()),
            Self::Archive(ids) => Self::Unarchive(ids.clone()),
            Self::Unarchive(ids) => Self::Archive(ids.clone()),
            Self::Move(moves) => Self::Move(
                moves
                    .iter()
                    .map(|moved| TaskMove {
                        task: moved.task.clone(),
                        from: moved.to.clone(),
                        to: moved.from.clone(),
                    })
                    .collect(),
            ),
            Self::RemoveProject(tab) => Self::AddProject(tab.clone()),
            Self::AddProject(tab) => Self::RemoveProject(tab.clone()),
        }
    }
}

impl Reversible {
    /// The tasks whose state it changes, each with its project's main checkout, and whether it
    /// cancels them. None when it changes no task state.
    #[must_use]
    pub fn changed_tasks(&self) -> Option<(&[(PathBuf, Task)], bool)> {
        match self {
            Self::Cancel(tasks) => Some((tasks, true)),
            Self::Restore(tasks) => Some((tasks, false)),
            Self::Archive(_)
            | Self::Unarchive(_)
            | Self::Move(_)
            | Self::RemoveProject(_)
            | Self::AddProject(_) => None,
        }
    }

    /// Takes the task `key` of the project at `root` out of it, none when it changes no such
    /// task's state.
    fn take(&mut self, root: &Path, key: &TaskKey) -> Option<(PathBuf, Task)> {
        let (Self::Cancel(tasks) | Self::Restore(tasks)) = self else {
            return None;
        };
        let at = tasks
            .iter()
            .position(|(changed_in, task)| changed_in == root && task.key == *key)?;
        Some(tasks.remove(at))
    }

    /// Whether it changes nothing any more.
    fn is_empty(&self) -> bool {
        match self {
            Self::Cancel(tasks) | Self::Restore(tasks) => tasks.is_empty(),
            Self::Archive(ids) | Self::Unarchive(ids) => ids.is_empty(),
            Self::Move(moves) => moves.is_empty(),
            Self::RemoveProject(_) | Self::AddProject(_) => false,
        }
    }

    /// The workspace journal lines telling it. The board scripts journal the task states, the
    /// TUI only that it asks for canceled tasks back. The tabs are saved apart.
    pub(crate) fn journal(&self) -> Vec<JournalEvent> {
        match self {
            Self::Cancel(_) | Self::RemoveProject(_) | Self::AddProject(_) => Vec::new(),
            Self::Restore(tasks) => tasks
                .iter()
                .map(|(root, task)| JournalEvent::restoring(root, &task.key))
                .collect(),
            Self::Archive(ids) => ids
                .iter()
                .map(|ws| JournalEvent::Archive { ws: ws.clone() })
                .collect(),
            Self::Unarchive(ids) => ids
                .iter()
                .map(|ws| JournalEvent::Unarchive { ws: ws.clone() })
                .collect(),
            Self::Move(moves) => moves
                .iter()
                .map(|moved| JournalEvent::Move {
                    task: (&moved.task).into(),
                    from: moved.from.clone(),
                    to: moved.to.clone(),
                })
                .collect(),
        }
    }
}

/// What tells an action of the stack apart, undone or done again: the higher, the later it was
/// first done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UndoId(u64);

/// The reversible actions done, the last one on top, and the ones undone since, ready to redo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoStack {
    done: Vec<(UndoId, Reversible)>,
    undone: Vec<(UndoId, Reversible)>,
    recorded: u64,
}

impl UndoStack {
    /// Keeps `action`, just done, for `u`: what was undone before can't be redone any more.
    pub fn record(&mut self, action: Reversible) -> UndoId {
        let id = UndoId(self.recorded);
        self.recorded += 1;
        self.done.push((id, action));
        self.undone.clear();
        id
    }

    /// What takes back the last action done, none when nothing is left to undo. It goes to the
    /// redo side.
    pub fn undo(&mut self) -> Option<(UndoId, Reversible)> {
        let (id, action) = self.done.pop()?;
        let inverse = action.inverse();
        self.undone.push((id, action));
        Some((id, inverse))
    }

    /// The last action undone, to run again, none when nothing is left to redo. It goes back to
    /// the undo side.
    pub fn redo(&mut self) -> Option<(UndoId, Reversible)> {
        let (id, action) = self.undone.pop()?;
        self.done.push((id, action.clone()));
        Some((id, action))
    }

    /// `applied` didn't go through: an undo that failed can be tried again, a new action or a
    /// redo that failed is no longer there to undo.
    pub fn failed(&mut self, applied: &Reversible) {
        if self
            .undone
            .last()
            .is_some_and(|(_, last)| last.inverse() == *applied)
        {
            self.done.extend(self.undone.pop());
        } else if self.done.last().is_some_and(|(_, last)| last == applied) {
            self.done.pop();
        }
    }

    /// The board refused what the action `id` changed of the task `key` of the project at `root`:
    /// that task is no longer there to undo, nor to redo. When the board refused its `undoing`,
    /// it can be undone again. The other tasks of the action stay as they are.
    pub fn refused(&mut self, id: UndoId, undoing: bool, root: &Path, key: &TaskKey) {
        if !undoing {
            take(&mut self.done, id, root, key);
            take(&mut self.undone, id, root, key);
        } else if let Some(task) = take(&mut self.undone, id, root, key) {
            let again = self.done.iter_mut().find(|(done, _)| *done == id);
            if let Some((_, Reversible::Cancel(tasks) | Reversible::Restore(tasks))) = again {
                tasks.push(task);
            } else {
                let at = self.done.partition_point(|(done, _)| *done < id);
                self.done.insert(at, (id, Reversible::Cancel(vec![task])));
            }
        }
    }
}

/// Takes the task `key` of the project at `root` out of the action `id` of `stack`, the action
/// too once it changes nothing else.
fn take(
    stack: &mut Vec<(UndoId, Reversible)>,
    id: UndoId,
    root: &Path,
    key: &TaskKey,
) -> Option<(PathBuf, Task)> {
    let at = stack.iter().position(|(stacked, _)| *stacked == id)?;
    let taken = stack[at].1.take(root, key)?;
    if stack[at].1.is_empty() {
        stack.remove(at);
    }
    Some(taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskState};

    fn cancel_42() -> Reversible {
        Reversible::Cancel(vec![(
            PathBuf::from("/repo"),
            Task::new(TaskKey::Number(TaskId(42)), "Add login", TaskState::Todo),
        )])
    }

    fn move_42() -> Reversible {
        Reversible::Move(vec![TaskMove {
            task: TaskKey::Number(TaskId(42)),
            from: Some(WorkspaceId("W16".to_owned())),
            to: Some(WorkspaceId("W17".to_owned())),
        }])
    }

    #[test]
    fn undo_takes_back_the_last_action_and_redo_runs_it_again() {
        let mut stack = UndoStack::default();
        stack.record(cancel_42());
        let action = |taken: Option<(UndoId, Reversible)>| taken.map(|(_, action)| action);
        assert_eq!(action(stack.undo()), Some(cancel_42().inverse()));
        assert_eq!(stack.undo(), None);
        assert_eq!(action(stack.redo()), Some(cancel_42()));
        assert_eq!(stack.redo(), None);
        assert_eq!(action(stack.undo()), Some(cancel_42().inverse()));
    }

    #[test]
    fn a_new_action_drops_what_was_undone() {
        let mut stack = UndoStack::default();
        stack.record(cancel_42());
        stack.undo();
        stack.record(move_42());
        assert_eq!(stack.redo(), None);
    }

    #[test]
    fn a_move_goes_back_where_it_came_from() {
        assert_eq!(
            move_42().inverse(),
            Reversible::Move(vec![TaskMove {
                task: TaskKey::Number(TaskId(42)),
                from: Some(WorkspaceId("W17".to_owned())),
                to: Some(WorkspaceId("W16".to_owned())),
            }])
        );
    }

    #[test]
    fn a_failed_action_leaves_nothing_to_undo_and_a_failed_undo_stays_undoable() {
        let mut stack = UndoStack::default();
        stack.record(cancel_42());
        stack.failed(&cancel_42());
        assert_eq!(stack.undo(), None);

        stack.record(cancel_42());
        let undo = stack.undo();
        stack.failed(&cancel_42().inverse());
        assert_eq!(stack.undo(), undo);
    }

    fn task(number: u32) -> (PathBuf, Task) {
        (
            PathBuf::from("/repo"),
            Task::new(TaskKey::Number(TaskId(number)), "Add login", TaskState::Todo),
        )
    }

    #[test]
    fn only_the_refused_task_of_an_action_leaves_the_stack() {
        let mut stack = UndoStack::default();
        let id = stack.record(Reversible::Cancel(vec![task(42), task(43)]));
        stack.refused(id, false, Path::new("/repo"), &TaskKey::Number(TaskId(42)));
        assert_eq!(stack.undo(), Some((id, Reversible::Restore(vec![task(43)]))));
    }

    #[test]
    fn only_the_task_whose_undo_is_refused_can_be_undone_again() {
        let mut stack = UndoStack::default();
        let id = stack.record(Reversible::Cancel(vec![task(42), task(43)]));
        stack.undo();
        stack.refused(id, true, Path::new("/repo"), &TaskKey::Number(TaskId(42)));
        assert_eq!(stack.undo(), Some((id, Reversible::Restore(vec![task(42)]))));
        stack.redo();
        assert_eq!(stack.redo(), Some((id, Reversible::Cancel(vec![task(43)]))));
    }
}
