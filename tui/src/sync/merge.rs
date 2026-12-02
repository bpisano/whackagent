use std::{collections::HashMap, time::SystemTime};

use crate::{
    domain::{Task, TaskKey, TaskState},
    sources::Listed,
};

/// A board's last answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// Its live tasks.
    pub tasks: Vec<Task>,
    /// When it answered.
    pub fetched_at: SystemTime,
}

/// A local state the board doesn't show yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pending {
    state: TaskState,
    over: Option<TaskState>,
}

/// Local-first task states: a task file changed after the board's last answer wins, until the
/// board agrees or moves on its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Merge {
    pending: HashMap<TaskKey, Pending>,
}

impl Merge {
    /// The live tasks to show from `board` and the `local` task files. Without a board, the
    /// task files alone.
    pub fn tasks(&mut self, board: Option<&Board>, local: &[Listed]) -> Vec<Task> {
        let Some(board) = board else {
            let mut tasks: Vec<Task> = local.iter().map(|listed| listed.task.clone()).collect();
            tasks.sort_by(|a, b| a.key.cmp(&b.key));
            return live(tasks);
        };
        let on_board = |key: &TaskKey| {
            board
                .tasks
                .iter()
                .find(|task| task.key == *key)
                .map(|task| task.state)
        };
        for listed in local {
            let task = &listed.task;
            let over = on_board(&task.key);
            let newer = listed.changed_at > board.fetched_at;
            let known = self
                .pending
                .get(&task.key)
                .is_some_and(|pending| pending.state == task.state);
            if newer && over != Some(task.state) && !known {
                self.pending.insert(
                    task.key.clone(),
                    Pending {
                        state: task.state,
                        over,
                    },
                );
            }
        }
        self.pending.retain(|key, pending| {
            let now = on_board(key);
            now != Some(pending.state) && now == pending.over
        });
        let local_of = |key: &TaskKey| local.iter().find(|listed| listed.task.key == *key);
        let shown = board.tasks.iter().map(|task| {
            let mut task = task.clone();
            if let Some(pending) = self.pending.get(&task.key) {
                task.state = pending.state;
            }
            if let Some(listed) = local_of(&task.key) {
                task.branch.clone_from(&listed.task.branch);
                if task.blockers.is_empty() {
                    task.blockers.clone_from(&listed.task.blockers);
                }
            }
            task
        });
        let local_only = local
            .iter()
            .filter(|listed| on_board(&listed.task.key).is_none())
            .filter(|listed| self.pending.contains_key(&listed.task.key))
            .map(|listed| listed.task.clone());
        live(shown.chain(local_only).collect())
    }
}

fn live(tasks: Vec<Task>) -> Vec<Task> {
    tasks
        .into_iter()
        .filter(|task| task.state.is_live())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TaskId;
    use std::time::Duration;

    const TEN: TaskKey = TaskKey::Number(TaskId(10));

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn task(state: TaskState) -> Task {
        Task::new(TEN, "Add task collection", state)
    }

    fn board(state: TaskState, fetched: u64) -> Board {
        Board {
            tasks: vec![task(state)],
            fetched_at: at(fetched),
        }
    }

    fn local(state: TaskState, changed: u64) -> Vec<Listed> {
        vec![Listed {
            task: task(state),
            changed_at: at(changed),
        }]
    }

    fn states(tasks: &[Task]) -> Vec<TaskState> {
        tasks.iter().map(|task| task.state).collect()
    }

    #[test]
    fn a_task_file_changed_after_the_board_wins() {
        let shown = Merge::default().tasks(
            Some(&board(TaskState::Coding, 100)),
            &local(TaskState::ToTest, 110),
        );
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn an_older_task_file_leaves_the_board_state() {
        let shown = Merge::default().tasks(
            Some(&board(TaskState::ToTest, 100)),
            &local(TaskState::Todo, 50),
        );
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn the_local_state_holds_until_the_board_agrees() {
        let mut merge = Merge::default();
        let file = local(TaskState::ToTest, 110);
        merge.tasks(Some(&board(TaskState::Coding, 100)), &file);
        let lagging = merge.tasks(Some(&board(TaskState::Coding, 160)), &file);
        assert_eq!(states(&lagging), vec![TaskState::ToTest]);
        merge.tasks(Some(&board(TaskState::ToTest, 220)), &file);
        assert_eq!(merge.pending, HashMap::new());
    }

    #[test]
    fn a_board_move_after_the_local_change_wins() {
        let mut merge = Merge::default();
        let file = local(TaskState::ToTest, 110);
        merge.tasks(Some(&board(TaskState::Coding, 100)), &file);
        let moved = merge.tasks(Some(&board(TaskState::ToClose, 160)), &file);
        assert_eq!(states(&moved), vec![TaskState::ToClose]);
    }

    #[test]
    fn a_new_local_task_shows_before_the_board_lists_it() {
        let empty = Board {
            tasks: Vec::new(),
            fetched_at: at(100),
        };
        let shown = Merge::default().tasks(Some(&empty), &local(TaskState::Draft, 110));
        assert_eq!(states(&shown), vec![TaskState::Draft]);
    }

    #[test]
    fn a_task_closed_on_the_board_is_gone() {
        let empty = Board {
            tasks: Vec::new(),
            fetched_at: at(100),
        };
        let shown = Merge::default().tasks(Some(&empty), &local(TaskState::ToTest, 50));
        assert_eq!(shown, Vec::new());
    }

    #[test]
    fn the_branch_comes_from_the_worktree_file() {
        let mut file = local(TaskState::Coding, 50);
        file[0].task.branch = Some("wa/10-add-task-collection".to_owned());
        let shown = Merge::default().tasks(Some(&board(TaskState::Coding, 100)), &file);
        assert_eq!(
            shown[0].branch.as_deref(),
            Some("wa/10-add-task-collection")
        );
    }

    #[test]
    fn without_board_the_task_files_show_alone() {
        let shown = Merge::default().tasks(None, &local(TaskState::Coding, 50));
        assert_eq!(states(&shown), vec![TaskState::Coding]);
    }
}
