use std::{fmt, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{Lock, Mark, Plan, PrState, PullRequest, SessionTarget, TaskState};

/// Number of a task, as in `#9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TaskId(pub u32);

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// What tells a task apart: its number on a board, else its slug.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TaskKey {
    /// A board task, or a task file that names its issue.
    Number(TaskId),
    /// A task file of the `files` backend, by its kebab-case slug.
    Slug(String),
}

impl TaskKey {
    /// The key a branch or file stem names: `wa/12-add-login` or `12-add-login` → `#12`,
    /// `add-login` → the slug.
    #[must_use]
    pub fn from_stem(stem: &str) -> Self {
        let last = stem.rsplit('/').next().unwrap_or(stem);
        let digits = last.chars().take_while(char::is_ascii_digit).count();
        let (number, rest) = last.split_at(digits);
        match number.parse() {
            Ok(number) if rest.is_empty() || rest.starts_with('-') => Self::Number(TaskId(number)),
            _ => Self::Slug(last.to_owned()),
        }
    }

    /// The key a `blocked_by` entry names: `#194` or `9` → its number, else its slug.
    #[must_use]
    pub fn from_blocker(blocker: &str) -> Self {
        Self::from_stem(blocker.trim().trim_start_matches('#'))
    }
}

impl fmt::Display for TaskKey {
    /// `#14`, or the slug.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(id) => id.fmt(f),
            Self::Slug(slug) => f.write_str(slug),
        }
    }
}

/// One unit of work: one state, one branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// What tells it apart.
    pub key: TaskKey,
    /// Its title, verb first.
    pub title: String,
    /// What is left to do.
    pub state: TaskState,
    /// Its size, as the board names it.
    pub size: Option<String>,
    /// The sprint it belongs to.
    pub sprint: Option<String>,
    /// The branch of the worktree it is coded in.
    pub branch: Option<String>,
    /// The pull request of its branch.
    pub pr: Option<PullRequest>,
    /// Tasks whose code must land first, as their task files name them.
    pub blockers: Vec<String>,
    /// When it was done: its pull request's merge, else the first sign of it.
    #[serde(default)]
    pub done_at: Option<SystemTime>,
    /// Its board lock.
    #[serde(default)]
    pub lock: Option<Lock>,
    /// Its branch has commits not pushed.
    #[serde(default)]
    pub unpushed: bool,
    /// What its row shows beside its state, computed from this machine's sessions.
    #[serde(default)]
    pub mark: Option<Mark>,
    /// Where ↵ on it leads, computed with its mark.
    #[serde(default)]
    pub target: Option<SessionTarget>,
    /// The plan of its coding round, while its lock is held here or interrupted.
    #[serde(default)]
    pub plan: Option<Plan>,
    /// Its `id:`, set once by `wa ids`: what a `files` project shows it by.
    #[serde(default)]
    pub display_index: Option<usize>,
    /// Changed here ahead of its board, which hasn't answered yet: it spins, its row among the
    /// tasks in this state.
    #[serde(skip)]
    pub pending: Option<TaskState>,
}

impl Task {
    /// A task `key` titled `title` in `state`, nothing else known.
    #[must_use]
    pub fn new(key: TaskKey, title: impl Into<String>, state: TaskState) -> Self {
        Self {
            key,
            title: title.into(),
            state,
            size: None,
            sprint: None,
            branch: None,
            pr: None,
            blockers: Vec::new(),
            done_at: None,
            lock: None,
            unpushed: false,
            mark: None,
            target: None,
            plan: None,
            display_index: None,
            pending: None,
        }
    }

    /// Its number, when it has one.
    #[must_use]
    pub const fn id(&self) -> Option<TaskId> {
        match self.key {
            TaskKey::Number(id) => Some(id),
            TaskKey::Slug(_) => None,
        }
    }

    /// What its number column shows: `3`, its `id:` on a `files` project, else `#12`, its
    /// number. None for a `files` task not numbered yet.
    #[must_use]
    pub fn reference(&self) -> Option<String> {
        self.display_index
            .map(|index| index.to_string())
            .or_else(|| self.id().map(|id| id.to_string()))
    }

    /// The state whose tasks its row goes among: its own, unless its board hasn't answered yet.
    #[must_use]
    pub fn placed_in(&self) -> TaskState {
        self.pending.unwrap_or(self.state)
    }

    /// Whether work on it goes on: grilled or coded, or its lock held here by a working session.
    #[must_use]
    pub fn is_in_progress(&self) -> bool {
        matches!(self.state, TaskState::Grilling | TaskState::Coding)
            || self.mark == Some(Mark::Working)
    }

    /// Whether its pull request waits for a merge: reviewed, still open.
    #[must_use]
    pub fn has_pr_to_merge(&self) -> bool {
        self.state == TaskState::ToClose && self.has_open_pr()
    }

    /// Whether its branch has a pull request open.
    #[must_use]
    pub fn has_open_pr(&self) -> bool {
        self.pr.as_ref().is_some_and(|pr| pr.state == PrState::Open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numbered_key_reads_as_its_number() {
        assert_eq!(TaskKey::Number(TaskId(14)).to_string(), "#14");
    }

    #[test]
    fn a_slug_key_reads_as_its_slug() {
        assert_eq!(
            TaskKey::Slug("add-login".to_owned()).to_string(),
            "add-login"
        );
    }

    #[test]
    fn a_branch_names_its_task_number() {
        assert_eq!(
            TaskKey::from_stem("wa/12-add-login"),
            TaskKey::Number(TaskId(12))
        );
    }

    #[test]
    fn a_stem_without_number_is_a_slug() {
        assert_eq!(
            TaskKey::from_stem("add-login"),
            TaskKey::Slug("add-login".to_owned())
        );
    }

    #[test]
    fn digits_inside_a_word_are_no_number() {
        assert_eq!(
            TaskKey::from_stem("2fa-login"),
            TaskKey::Slug("2fa-login".to_owned())
        );
    }

    #[test]
    fn a_blocker_names_its_task_with_or_without_hash() {
        assert_eq!(TaskKey::from_blocker("#194"), TaskKey::Number(TaskId(194)));
        assert_eq!(TaskKey::from_blocker("9"), TaskKey::Number(TaskId(9)));
        assert_eq!(
            TaskKey::from_blocker("add-login"),
            TaskKey::Slug("add-login".to_owned())
        );
    }

    #[test]
    fn a_task_shows_its_backlog_position_else_its_number() {
        let numbered = Task::new(TaskKey::Number(TaskId(12)), "Add login", TaskState::Todo);
        assert_eq!(numbered.reference().as_deref(), Some("#12"));
        let listed = Task {
            display_index: Some(3),
            ..Task::new(
                TaskKey::Slug("add-login".to_owned()),
                "Add login",
                TaskState::Todo,
            )
        };
        assert_eq!(listed.reference().as_deref(), Some("3"));
        assert_eq!(
            Task::new(
                TaskKey::Slug("add-login".to_owned()),
                "Add login",
                TaskState::Todo
            )
            .reference(),
            None
        );
    }

    #[test]
    fn a_task_held_here_is_in_progress_whatever_its_state() {
        let held = Task {
            mark: Some(Mark::Working),
            ..Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToTest)
        };
        assert!(held.is_in_progress());
        assert!(
            !Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToTest)
                .is_in_progress()
        );
    }

    #[test]
    fn shows_its_number_with_a_hash() {
        assert_eq!(TaskId(9).to_string(), "#9");
    }
}
