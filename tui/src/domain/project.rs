use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Backend, Session, SessionStatus, Task};

/// A repo with whackagent tasks or Claude sessions, shown as one tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    name: String,
    root: PathBuf,
    /// Where its task states live.
    pub backend: Backend,
    /// Its live tasks.
    pub tasks: Vec<Task>,
    /// Claude sessions running in it.
    pub sessions: Vec<Session>,
    /// A source failed on its last run: the tasks shown are the last ones it gave.
    pub stale: bool,
}

impl Project {
    /// The project checked out at `root`, named after its folder, nothing in it yet.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let name = root
            .file_name()
            .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
            .into_owned();
        Self {
            name,
            root,
            backend: Backend::default(),
            tasks: Vec::new(),
            sessions: Vec::new(),
            stale: false,
        }
    }

    /// The name its tab shows.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its main checkout.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether something goes on: a session at work or waiting on the user, or a PR to merge.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.sessions
            .iter()
            .any(|session| session.status != SessionStatus::Idle)
            || self.tasks.iter().any(Task::has_pr_to_merge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey, TaskState};

    #[test]
    fn is_named_after_its_folder() {
        assert_eq!(Project::new("/Users/me/Dev/weathr").name(), "weathr");
    }

    #[test]
    fn an_idle_session_leaves_it_quiet() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session {
            status: SessionStatus::Idle,
            ..Session::sample()
        }];
        assert!(!project.is_active());
    }

    #[test]
    fn a_session_at_work_makes_it_active() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session::sample()];
        assert!(project.is_active());
    }

    #[test]
    fn a_pr_to_merge_makes_it_active() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task {
            pr: Some(PullRequest {
                number: 195,
                state: PrState::Open,
                url: "u195".to_owned(),
                merged_at: None,
            }),
            ..Task::new(
                TaskKey::Number(TaskId(194)),
                "Add badges",
                TaskState::ToClose,
            )
        }];
        assert!(project.is_active());
    }
}
