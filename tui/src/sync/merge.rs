use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::{
    domain::{Task, TaskKey, TaskState},
    sources::Listed,
};

/// A board's last answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// Its live tasks, each dated by the first answer that showed it in its current state.
    pub tasks: Vec<Listed>,
    /// When it answered.
    pub fetched_at: SystemTime,
}

impl Board {
    /// The board showing `tasks`, each one as of `fetched_at`.
    #[must_use]
    pub fn new(tasks: impl IntoIterator<Item = Task>, fetched_at: SystemTime) -> Self {
        Self {
            tasks: tasks
                .into_iter()
                .map(|task| Listed {
                    task,
                    changed_at: fetched_at,
                })
                .collect(),
            fetched_at,
        }
    }

    /// The board answering `tasks` at `fetched_at` after `previous`: a task still in the state
    /// `previous` showed keeps its date, so a board slow to catch up doesn't look newer than a
    /// local change it hasn't seen.
    fn after(
        previous: Option<&Self>,
        tasks: impl IntoIterator<Item = Task>,
        fetched_at: SystemTime,
    ) -> Self {
        let mut board = Self::new(tasks, fetched_at);
        for listed in &mut board.tasks {
            if let Some(kept) = previous
                .and_then(|previous| previous.find(&listed.task.key))
                .filter(|kept| kept.task.state == listed.task.state)
            {
                listed.changed_at = kept.changed_at;
            }
        }
        board
    }

    fn find(&self, key: &TaskKey) -> Option<&Listed> {
        self.tasks.iter().find(|listed| listed.task.key == *key)
    }

    fn state_of(&self, key: &TaskKey) -> Option<TaskState> {
        self.find(key).map(|listed| listed.task.state)
    }
}

/// A local state the board doesn't show yet, over the state it showed then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    key: TaskKey,
    state: TaskState,
    over: Option<TaskState>,
}

/// Local-first task states: a task file changed after the board last moved the task wins, until
/// the board agrees or moves on its own. Kept in the snapshot, so a restart keeps what the board
/// doesn't show yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merge {
    board: Option<Board>,
    pending: Vec<Pending>,
}

impl From<Board> for Merge {
    fn from(board: Board) -> Self {
        Self {
            board: Some(board),
            pending: Vec::new(),
        }
    }
}

impl Merge {
    /// Takes the board's answer `tasks`, fetched at `fetched_at`.
    pub fn board_answered(
        &mut self,
        tasks: impl IntoIterator<Item = Task>,
        fetched_at: SystemTime,
    ) {
        self.board = Some(Board::after(self.board.as_ref(), tasks, fetched_at));
    }

    /// The live tasks to show from the board and the `local` task files. Without a board, the
    /// task files alone.
    pub fn tasks(&mut self, local: &[Listed]) -> Vec<Task> {
        let Some(board) = &self.board else {
            let mut tasks: Vec<Task> = local.iter().map(|listed| listed.task.clone()).collect();
            tasks.sort_by(|a, b| a.key.cmp(&b.key));
            return live(tasks);
        };
        for listed in local {
            let task = &listed.task;
            let on_board = board.find(&task.key);
            let over = on_board.map(|shown| shown.task.state);
            let moved_at = on_board.map_or(board.fetched_at, |shown| shown.changed_at);
            let known = self
                .pending
                .iter()
                .any(|pending| pending.key == task.key && pending.state == task.state);
            if listed.changed_at > moved_at && over != Some(task.state) && !known {
                self.pending.retain(|pending| pending.key != task.key);
                self.pending.push(Pending {
                    key: task.key.clone(),
                    state: task.state,
                    over,
                });
            }
        }
        self.pending.retain(|pending| {
            let now = board.state_of(&pending.key);
            now != Some(pending.state) && now == pending.over
        });
        let pending_of = |key: &TaskKey| self.pending.iter().find(|pending| pending.key == *key);
        let local_of = |key: &TaskKey| local.iter().find(|listed| listed.task.key == *key);
        let shown = board.tasks.iter().map(|listed| {
            let mut task = listed.task.clone();
            if let Some(pending) = pending_of(&task.key) {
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
            .filter(|listed| board.find(&listed.task.key).is_none())
            .filter(|listed| pending_of(&listed.task.key).is_some())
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

    fn board(state: TaskState, fetched: u64) -> Merge {
        Merge::from(Board::new([task(state)], at(fetched)))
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
        let shown = board(TaskState::Coding, 100).tasks(&local(TaskState::ToTest, 110));
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn an_older_task_file_leaves_the_board_state() {
        let shown = board(TaskState::ToTest, 100).tasks(&local(TaskState::Todo, 50));
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn the_local_state_holds_until_the_board_agrees() {
        let mut merge = board(TaskState::Coding, 100);
        let file = local(TaskState::ToTest, 110);
        merge.tasks(&file);
        merge.board_answered([task(TaskState::Coding)], at(160));
        assert_eq!(states(&merge.tasks(&file)), vec![TaskState::ToTest]);
        merge.board_answered([task(TaskState::ToTest)], at(220));
        merge.tasks(&file);
        assert_eq!(merge.pending, Vec::new());
    }

    #[test]
    fn a_board_move_after_the_local_change_wins() {
        let mut merge = board(TaskState::Coding, 100);
        let file = local(TaskState::ToTest, 110);
        merge.tasks(&file);
        merge.board_answered([task(TaskState::ToClose)], at(160));
        assert_eq!(states(&merge.tasks(&file)), vec![TaskState::ToClose]);
    }

    #[test]
    fn a_change_first_seen_after_a_lagging_fetch_still_wins() {
        let mut merge = board(TaskState::Coding, 100);
        merge.board_answered([task(TaskState::Coding)], at(160));
        let shown = merge.tasks(&local(TaskState::ToTest, 130));
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn the_board_keeps_the_date_of_a_state_until_it_moves() {
        let mut merge = board(TaskState::Coding, 100);
        merge.board_answered([task(TaskState::Coding)], at(160));
        merge.board_answered([task(TaskState::ToTest)], at(220));
        let dates: Vec<SystemTime> = merge
            .board
            .iter()
            .flat_map(|board| &board.tasks)
            .map(|listed| listed.changed_at)
            .collect();
        assert_eq!(dates, vec![at(220)]);
    }

    #[test]
    fn a_restored_merge_keeps_its_local_state() -> anyhow::Result<()> {
        let mut merge = board(TaskState::Coding, 100);
        merge.tasks(&local(TaskState::ToTest, 110));
        let mut restored: Merge = serde_json::from_str(&serde_json::to_string(&merge)?)?;
        restored.board_answered([task(TaskState::Coding)], at(500));
        assert_eq!(
            states(&restored.tasks(&local(TaskState::Coding, 50))),
            vec![TaskState::ToTest]
        );
        Ok(())
    }

    #[test]
    fn a_new_local_task_shows_before_the_board_lists_it() {
        let mut merge = Merge::from(Board::new([], at(100)));
        let shown = merge.tasks(&local(TaskState::Draft, 110));
        assert_eq!(states(&shown), vec![TaskState::Draft]);
    }

    #[test]
    fn a_task_closed_on_the_board_is_gone() {
        let mut merge = Merge::from(Board::new([], at(100)));
        assert_eq!(merge.tasks(&local(TaskState::ToTest, 50)), Vec::new());
    }

    #[test]
    fn the_branch_comes_from_the_worktree_file() {
        let mut file = local(TaskState::Coding, 50);
        file[0].task.branch = Some("wa/10-add-task-collection".to_owned());
        let shown = board(TaskState::Coding, 100).tasks(&file);
        assert_eq!(
            shown[0].branch.as_deref(),
            Some("wa/10-add-task-collection")
        );
    }

    #[test]
    fn without_board_the_task_files_show_alone() {
        let shown = Merge::default().tasks(&local(TaskState::Coding, 50));
        assert_eq!(states(&shown), vec![TaskState::Coding]);
    }
}
