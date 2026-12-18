//! What `u` undoes and `r` redoes: the reversible actions taken in the TUI, on one stack for the
//! whole TUI, kept in memory only.

use std::path::PathBuf;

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
        }
    }
}

impl Reversible {
    /// The workspace journal lines telling it, none for a change of task states: the board
    /// scripts journal those.
    pub(crate) fn journal(&self) -> Vec<JournalEvent> {
        match self {
            Self::Cancel(_) | Self::Restore(_) => Vec::new(),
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

/// The reversible actions done, the last one on top, and the ones undone since, ready to redo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoStack {
    done: Vec<Reversible>,
    undone: Vec<Reversible>,
}

impl UndoStack {
    /// Keeps `action`, just done, for `u`: what was undone before can't be redone any more.
    pub fn record(&mut self, action: Reversible) {
        self.done.push(action);
        self.undone.clear();
    }

    /// What takes back the last action done, none when nothing is left to undo. It goes to the
    /// redo side.
    pub fn undo(&mut self) -> Option<Reversible> {
        let action = self.done.pop()?;
        let inverse = action.inverse();
        self.undone.push(action);
        Some(inverse)
    }

    /// The last action undone, to run again, none when nothing is left to redo. It goes back to
    /// the undo side.
    pub fn redo(&mut self) -> Option<Reversible> {
        let action = self.undone.pop()?;
        self.done.push(action.clone());
        Some(action)
    }

    /// `applied` didn't go through: an undo that failed can be tried again, a new action or a
    /// redo that failed is no longer there to undo.
    pub fn failed(&mut self, applied: &Reversible) {
        if self
            .undone
            .last()
            .is_some_and(|last| last.inverse() == *applied)
        {
            self.done.extend(self.undone.pop());
        } else if self.done.last() == Some(applied) {
            self.done.pop();
        }
    }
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
        assert_eq!(stack.undo(), Some(cancel_42().inverse()));
        assert_eq!(stack.undo(), None);
        assert_eq!(stack.redo(), Some(cancel_42()));
        assert_eq!(stack.redo(), None);
        assert_eq!(stack.undo(), Some(cancel_42().inverse()));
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
}
