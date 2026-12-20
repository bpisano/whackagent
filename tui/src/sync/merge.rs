use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{PrState, PullRequest, Task, TaskKey, TaskState},
    sources::Listed,
};

const DONE_KEPT: Duration = Duration::from_hours(168);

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

/// A merged pull request that already made its task done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SeenMerge {
    key: TaskKey,
    number: u32,
}

/// Local-first task states: a task file changed after the board last moved the task, or a merged
/// pull request, wins until the board agrees or moves on its own. Kept in the snapshot, so a
/// restart keeps what the board doesn't show yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merge {
    board: Option<Board>,
    pending: Vec<Pending>,
    /// Merges seen while their task was on the board: each one moves it once, so a board that
    /// moves the task on its own afterwards wins.
    #[serde(default)]
    merges: Vec<SeenMerge>,
    /// Tasks the board stopped listing, as it last showed them: their task files carry no sprint.
    #[serde(default)]
    unlisted: Vec<Task>,
    /// Tasks done within [`DONE_KEPT`], each with its `done_at`.
    #[serde(default)]
    done: Vec<Task>,
    /// Tasks the board shows done: shown only when a task file or a merge shows them too, they
    /// give them their board fields and keep them done.
    #[serde(default)]
    board_done: Vec<Task>,
}

impl From<Board> for Merge {
    fn from(board: Board) -> Self {
        Self {
            board: Some(board),
            ..Self::default()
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
        let (done, live): (Vec<Task>, Vec<Task>) = tasks
            .into_iter()
            .partition(|task| task.state == TaskState::Done);
        self.board_done = done;
        let board = Board::after(self.board.as_ref(), live, fetched_at);
        if let Some(previous) = &self.board {
            self.unlisted.retain(|task| board.find(&task.key).is_none());
            self.unlisted.extend(
                previous
                    .tasks
                    .iter()
                    .filter(|listed| board.find(&listed.task.key).is_none())
                    .map(|listed| listed.task.clone()),
            );
        }
        self.board = Some(board);
    }

    /// Takes the board answering the same as last time, at `fetched_at`.
    pub fn board_unchanged(&mut self, fetched_at: SystemTime) {
        if let Some(board) = &mut self.board {
            board.fetched_at = fetched_at;
        }
    }

    /// The tasks to show at `now` from the board, the `local` task files and the `prs` of their
    /// branches: live ones, then the ones done within the last week. Without a board, the task
    /// files alone.
    pub fn tasks(
        &mut self,
        local: &[Listed],
        prs: &[(TaskKey, PullRequest)],
        now: SystemTime,
    ) -> Vec<Task> {
        let (done, board_done) = (&self.done, &self.board_done);
        let is_done = |key: &TaskKey| {
            done.iter().chain(board_done).any(|done| done.key == *key)
                || prs
                    .iter()
                    .any(|(pr_key, pr)| pr_key == key && pr.state == PrState::Merged)
        };
        let shown = match &self.board {
            Some(board) => {
                note_local_changes(&mut self.pending, board, local, is_done);
                note_merges(&mut self.pending, &mut self.merges, board, prs);
                self.pending.retain(|pending| {
                    let reopens = pending.state.is_live() && is_done(&pending.key);
                    let now = board.state_of(&pending.key);
                    let still_local = pending.state == TaskState::Done
                        || local.iter().any(|listed| {
                            listed.task.key == pending.key && listed.task.state == pending.state
                        });
                    !reopens && still_local && now != Some(pending.state) && now == pending.over
                });
                self.unlisted
                    .retain(|task| local.iter().any(|listed| listed.task.key == task.key));
                let unlisted = &self.unlisted;
                let board_fields = |key: &TaskKey| {
                    board_done
                        .iter()
                        .chain(unlisted)
                        .find(|task| task.key == *key)
                };
                shown(board, &self.pending, local, board_fields, is_done)
            }
            None => local.iter().map(|listed| listed.task.clone()).collect(),
        };
        self.keep_done(&shown, local, prs, now);
        for done in &mut self.done {
            if let Some(board) = self.board_done.iter().find(|task| task.key == done.key) {
                copy_board_fields(done, board);
            }
        }
        shown
            .into_iter()
            .filter(|task| task.state.is_live())
            .chain(self.done.iter().cloned())
            .collect()
    }

    /// Records the newly done tasks of `shown`, dated by their merge, else their task file's
    /// change, else `now`; forgets the ones live again or done for longer than [`DONE_KEPT`].
    fn keep_done(
        &mut self,
        shown: &[Task],
        local: &[Listed],
        prs: &[(TaskKey, PullRequest)],
        now: SystemTime,
    ) {
        for task in shown.iter().filter(|task| task.state == TaskState::Done) {
            if self.done.iter().any(|done| done.key == task.key) {
                continue;
            }
            let merged_at = prs
                .iter()
                .find(|(key, pr)| *key == task.key && pr.state == PrState::Merged)
                .and_then(|(_, pr)| pr.merged_at);
            let written_at = local
                .iter()
                .find(|listed| listed.task.key == task.key && listed.task.state == TaskState::Done)
                .map(|listed| listed.changed_at);
            self.done.push(Task {
                done_at: Some(merged_at.or(written_at).unwrap_or(now)),
                ..task.clone()
            });
        }
        self.done.retain(|done| {
            let live_again = shown
                .iter()
                .any(|task| task.key == done.key && task.state.is_live());
            let age = done
                .done_at
                .and_then(|at| now.duration_since(at).ok())
                .unwrap_or_default();
            !live_again && age < DONE_KEPT
        });
    }
}

/// Notes each task file changed after the board last moved its task, unless `is_done` says its
/// task is done.
fn note_local_changes(
    pending: &mut Vec<Pending>,
    board: &Board,
    local: &[Listed],
    is_done: impl Fn(&TaskKey) -> bool,
) {
    for listed in local {
        let task = &listed.task;
        if is_done(&task.key) {
            continue;
        }
        let on_board = board.find(&task.key);
        let over = on_board.map(|shown| shown.task.state);
        let moved_at = on_board.map_or(board.fetched_at, |shown| shown.changed_at);
        let settled = pending.iter().any(|pending| {
            pending.key == task.key
                && (pending.state == task.state || pending.state == TaskState::Done)
        });
        if listed.changed_at > moved_at && over != Some(task.state) && !settled {
            pending.retain(|pending| pending.key != task.key);
            pending.push(Pending {
                key: task.key.clone(),
                state: task.state,
                over,
            });
        }
    }
}

/// Notes each task on the board whose pull request was merged as done, once per merge.
fn note_merges(
    pending: &mut Vec<Pending>,
    merges: &mut Vec<SeenMerge>,
    board: &Board,
    prs: &[(TaskKey, PullRequest)],
) {
    for (key, pr) in prs.iter().filter(|(_, pr)| pr.state == PrState::Merged) {
        let Some(over) = board.state_of(key) else {
            continue;
        };
        if merges.iter().any(|seen| seen.number == pr.number) {
            continue;
        }
        merges.push(SeenMerge {
            key: key.clone(),
            number: pr.number,
        });
        if over.is_live() {
            pending.retain(|pending| pending.key != *key);
            pending.push(Pending {
                key: key.clone(),
                state: TaskState::Done,
                over: Some(over),
            });
        }
    }
    merges.retain(|seen| board.find(&seen.key).is_some());
}

/// The board's tasks in their pending states, then the local tasks it doesn't list that are
/// pending or done, with their `board_fields`: done when `is_done` says so.
fn shown<'a>(
    board: &Board,
    pending: &[Pending],
    local: &[Listed],
    board_fields: impl Fn(&TaskKey) -> Option<&'a Task>,
    is_done: impl Fn(&TaskKey) -> bool,
) -> Vec<Task> {
    let pending_of = |key: &TaskKey| pending.iter().find(|pending| pending.key == *key);
    let local_of = |key: &TaskKey| local.iter().find(|listed| listed.task.key == *key);
    let on_board = board.tasks.iter().map(|listed| {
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
        .filter(|listed| {
            let key = &listed.task.key;
            listed.task.state == TaskState::Done || pending_of(key).is_some() || is_done(key)
        })
        .map(|listed| {
            let mut task = listed.task.clone();
            if let Some(board) = board_fields(&task.key) {
                copy_board_fields(&mut task, board);
            }
            if is_done(&task.key) {
                task.state = TaskState::Done;
            }
            task
        });
    on_board.chain(local_only).collect()
}

/// The fields only the board holds: title, size, sprint.
fn copy_board_fields(task: &mut Task, board: &Task) {
    task.title.clone_from(&board.title);
    task.size.clone_from(&board.size);
    task.sprint.clone_from(&board.sprint);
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

    const DAY: u64 = 24 * 60 * 60;

    fn pr(state: PrState, merged_at: Option<u64>) -> Vec<(TaskKey, PullRequest)> {
        vec![(
            TEN,
            PullRequest {
                number: 30,
                state,
                url: "u30".to_owned(),
                merged_at: merged_at.map(at),
                head: String::new(),
                base: String::new(),
            },
        )]
    }

    #[test]
    fn a_merged_pull_request_makes_its_task_done_until_the_week_is_over() -> anyhow::Result<()> {
        let mut merge = board(TaskState::ToClose, 100);
        let merged = pr(PrState::Merged, Some(150));
        assert_eq!(
            states(&merge.tasks(&[], &merged, at(200))),
            vec![TaskState::Done]
        );
        let mut restored: Merge = serde_json::from_str(&serde_json::to_string(&merge)?)?;
        restored.board_answered([task(TaskState::ToClose)], at(300));
        assert_eq!(
            states(&restored.tasks(&[], &[], at(300))),
            vec![TaskState::Done]
        );
        restored.board_answered([], at(400));
        let closed = restored.tasks(&[], &merged, at(400));
        assert_eq!(restored.pending, Vec::new());
        assert_eq!(
            closed
                .iter()
                .map(|task| (task.state, task.done_at))
                .collect::<Vec<_>>(),
            vec![(TaskState::Done, Some(at(150)))]
        );
        assert_eq!(restored.tasks(&[], &merged, at(150 + 8 * DAY)), Vec::new());
        Ok(())
    }

    #[test]
    fn a_pull_request_closed_unmerged_leaves_the_board_state() {
        let shown = board(TaskState::ToClose, 100).tasks(&[], &pr(PrState::Closed, None), at(200));
        assert_eq!(states(&shown), vec![TaskState::ToClose]);
    }

    #[test]
    fn a_board_move_after_the_merge_wins() {
        let mut merge = board(TaskState::ToClose, 100);
        let merged = pr(PrState::Merged, Some(150));
        merge.tasks(&[], &merged, at(200));
        merge.board_answered([task(TaskState::Coding)], at(300));
        assert_eq!(
            states(&merge.tasks(&[], &merged, at(300))),
            vec![TaskState::Coding]
        );
    }

    #[test]
    fn a_merge_without_date_is_done_from_when_it_is_seen() {
        let mut merge = board(TaskState::ToClose, 100);
        let shown = merge.tasks(&[], &pr(PrState::Merged, None), at(200));
        assert_eq!(
            shown.iter().map(|task| task.done_at).collect::<Vec<_>>(),
            vec![Some(at(200))]
        );
    }

    #[test]
    fn a_task_the_board_stops_listing_keeps_its_sprint() -> anyhow::Result<()> {
        let mut merge = Merge::from(Board::new(
            [Task {
                sprint: Some("Conventions".to_owned()),
                ..task(TaskState::ToClose)
            }],
            at(100),
        ));
        let file = local(TaskState::Done, 50);
        merge.tasks(&file, &[], at(100));
        merge.board_answered([], at(200));
        merge.tasks(&file, &[], at(200));
        let mut restored: Merge = serde_json::from_str(&serde_json::to_string(&merge)?)?;
        let shown = restored.tasks(&file, &[], at(300));
        assert_eq!(
            shown
                .iter()
                .map(|task| (task.state, task.sprint.as_deref()))
                .collect::<Vec<_>>(),
            vec![(TaskState::Done, Some("Conventions"))]
        );
        Ok(())
    }

    #[test]
    fn a_task_file_changed_after_the_board_wins() {
        let shown =
            board(TaskState::Coding, 100).tasks(&local(TaskState::ToTest, 110), &[], at(1_000));
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn an_older_task_file_leaves_the_board_state() {
        let shown =
            board(TaskState::ToTest, 100).tasks(&local(TaskState::Todo, 50), &[], at(1_000));
        assert_eq!(states(&shown), vec![TaskState::ToTest]);
    }

    #[test]
    fn the_local_state_holds_until_the_board_agrees() {
        let mut merge = board(TaskState::Coding, 100);
        let file = local(TaskState::ToTest, 110);
        merge.tasks(&file, &[], at(1_000));
        merge.board_answered([task(TaskState::Coding)], at(160));
        assert_eq!(
            states(&merge.tasks(&file, &[], at(1_000))),
            vec![TaskState::ToTest]
        );
        merge.board_answered([task(TaskState::ToTest)], at(220));
        merge.tasks(&file, &[], at(1_000));
        assert_eq!(merge.pending, Vec::new());
    }

    #[test]
    fn a_board_move_after_the_local_change_wins() {
        let mut merge = board(TaskState::Coding, 100);
        let file = local(TaskState::ToTest, 110);
        merge.tasks(&file, &[], at(1_000));
        merge.board_answered([task(TaskState::ToClose)], at(160));
        assert_eq!(
            states(&merge.tasks(&file, &[], at(1_000))),
            vec![TaskState::ToClose]
        );
    }

    #[test]
    fn a_change_first_seen_after_a_lagging_fetch_still_wins() {
        let mut merge = board(TaskState::Coding, 100);
        merge.board_answered([task(TaskState::Coding)], at(160));
        let shown = merge.tasks(&local(TaskState::ToTest, 130), &[], at(1_000));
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
        merge.tasks(&local(TaskState::ToTest, 110), &[], at(1_000));
        let mut restored: Merge = serde_json::from_str(&serde_json::to_string(&merge)?)?;
        restored.board_answered([task(TaskState::Coding)], at(500));
        assert_eq!(
            states(&restored.tasks(&local(TaskState::ToTest, 110), &[], at(1_000))),
            vec![TaskState::ToTest]
        );
        Ok(())
    }

    #[test]
    fn a_local_state_no_task_file_shows_anymore_is_dropped() -> anyhow::Result<()> {
        let mut merge = board(TaskState::ToTest, 100);
        merge.tasks(&local(TaskState::Todo, 110), &[], at(1_000));
        let mut restored: Merge = serde_json::from_str(&serde_json::to_string(&merge)?)?;
        restored.board_answered([task(TaskState::ToTest)], at(500));
        assert_eq!(
            states(&restored.tasks(&local(TaskState::ToTest, 90), &[], at(1_000))),
            vec![TaskState::ToTest]
        );
        assert_eq!(restored.pending, Vec::new());
        Ok(())
    }

    #[test]
    fn a_merged_pull_request_beats_the_task_file_of_an_unlisted_task() {
        let mut merge = Merge::from(Board::new([], at(100)));
        let shown = merge.tasks(
            &local(TaskState::ToClose, 110),
            &pr(PrState::Merged, Some(105)),
            at(1_000),
        );
        assert_eq!(
            shown
                .iter()
                .map(|task| (task.state, task.done_at))
                .collect::<Vec<_>>(),
            vec![(TaskState::Done, Some(at(105)))]
        );
    }

    #[test]
    fn a_merged_task_stays_done_when_its_pull_requests_are_offline() {
        let mut merge = Merge::from(Board::new([], at(100)));
        let file = local(TaskState::ToClose, 110);
        merge.tasks(&file, &pr(PrState::Merged, Some(105)), at(1_000));
        assert_eq!(
            states(&merge.tasks(&file, &[], at(2_000))),
            vec![TaskState::Done]
        );
    }

    #[test]
    fn a_newer_task_file_never_reopens_a_task_done_on_the_board() {
        let mut merge = Merge::default();
        merge.board_answered([task(TaskState::Done)], at(100));
        let shown = merge.tasks(&local(TaskState::ToClose, 110), &[], at(1_000));
        assert_eq!(states(&shown), vec![TaskState::Done]);
    }

    fn in_conventions(state: TaskState) -> Task {
        Task {
            sprint: Some("Conventions".to_owned()),
            ..task(state)
        }
    }

    fn sprints(tasks: &[Task]) -> Vec<(TaskState, Option<&str>)> {
        tasks
            .iter()
            .map(|task| (task.state, task.sprint.as_deref()))
            .collect()
    }

    #[test]
    fn a_merged_task_gets_the_sprint_the_board_shows_it_done_in() {
        let mut merge = Merge::default();
        merge.board_answered([in_conventions(TaskState::Done)], at(100));
        let shown = merge.tasks(
            &local(TaskState::ToClose, 50),
            &pr(PrState::Merged, Some(60)),
            at(1_000),
        );
        assert_eq!(
            sprints(&shown),
            vec![(TaskState::Done, Some("Conventions"))]
        );
    }

    #[test]
    fn a_task_kept_done_without_sprint_gets_it_from_the_board() {
        let mut merge = Merge::from(Board::new([], at(100)));
        let file = local(TaskState::ToClose, 50);
        let merged = pr(PrState::Merged, Some(60));
        merge.tasks(&file, &merged, at(1_000));
        merge.board_answered([in_conventions(TaskState::Done)], at(1_100));
        assert_eq!(
            sprints(&merge.tasks(&file, &merged, at(1_200))),
            vec![(TaskState::Done, Some("Conventions"))]
        );
    }

    #[test]
    fn a_task_done_on_the_board_alone_stays_hidden() {
        let mut merge = Merge::default();
        merge.board_answered([in_conventions(TaskState::Done)], at(100));
        assert_eq!(merge.tasks(&[], &[], at(1_000)), Vec::new());
    }

    #[test]
    fn a_new_local_task_shows_before_the_board_lists_it() {
        let mut merge = Merge::from(Board::new([], at(100)));
        let shown = merge.tasks(&local(TaskState::Draft, 110), &[], at(1_000));
        assert_eq!(states(&shown), vec![TaskState::Draft]);
    }

    #[test]
    fn a_task_closed_on_the_board_is_gone() {
        let mut merge = Merge::from(Board::new([], at(100)));
        assert_eq!(
            merge.tasks(&local(TaskState::ToTest, 50), &[], at(1_000)),
            Vec::new()
        );
    }

    #[test]
    fn the_branch_comes_from_the_worktree_file() {
        let mut file = local(TaskState::Coding, 50);
        for copy in &mut file {
            copy.task.branch = Some("wa/10-add-task-collection".to_owned());
        }
        let shown = board(TaskState::Coding, 100).tasks(&file, &[], at(1_000));
        assert_eq!(
            shown
                .iter()
                .map(|task| task.branch.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("wa/10-add-task-collection")]
        );
    }

    #[test]
    fn without_board_the_task_files_show_alone() {
        let shown = Merge::default().tasks(&local(TaskState::Coding, 50), &[], at(1_000));
        assert_eq!(states(&shown), vec![TaskState::Coding]);
    }
}
