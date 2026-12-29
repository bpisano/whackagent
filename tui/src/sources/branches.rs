use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use super::{
    Checkouts, Git, Listed, SourceError, TaskSource,
    files::{TASK_EXTENSION, parse_task},
};

const LOCAL: &str = "refs/heads/";
const REMOTE: &str = "refs/remotes/origin/";

/// Task files as committed on the task branches, local and fetched from `origin`, read from git
/// without a checkout or the network: the newest copy of a task wins, dated by its commit.
#[derive(Clone)]
pub struct TaskBranches {
    git: Git,
    prefix: String,
    tasks: PathBuf,
    last: Arc<Mutex<LastRead>>,
}

/// The files last read, each `<commit>:<path>`, and what they listed: a commit never changes.
#[derive(Default)]
struct LastRead {
    objects: Vec<String>,
    listed: Vec<Listed>,
}

impl TaskBranches {
    /// Reads `git`'s branches starting with `prefix`, the task folder `tasks` inside each.
    #[must_use]
    pub fn new(git: Git, prefix: impl Into<String>, tasks: impl Into<PathBuf>) -> Self {
        Self {
            git,
            prefix: prefix.into(),
            tasks: tasks.into(),
            last: Arc::default(),
        }
    }
}

impl TaskSource for TaskBranches {
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        if self.tasks.is_absolute() {
            return Ok(Vec::new());
        }
        let patterns = [LOCAL, REMOTE].map(|kind| format!("{kind}{}*", self.prefix));
        let refs = self
            .git
            .refs(&checkouts.root, &patterns.each_ref().map(String::as_str))?;
        let tips: Vec<_> = refs
            .iter()
            .filter_map(|tip| {
                let branch = [LOCAL, REMOTE]
                    .iter()
                    .find_map(|kind| tip.name.strip_prefix(kind))?;
                Some((tip, branch, branch.strip_prefix(&self.prefix)?))
            })
            .collect();
        let objects: Vec<String> = tips
            .iter()
            .map(|(tip, _, key)| {
                let file = self.tasks.join(format!("{key}.{TASK_EXTENSION}"));
                format!("{}:{}", tip.commit, file.display())
            })
            .collect();
        if let Ok(last) = self.last.lock()
            && last.objects == objects
        {
            return Ok(last.listed.clone());
        }
        let files = self.git.files(&checkouts.root, &objects)?;
        let copies = tips
            .into_iter()
            .zip(files)
            .filter_map(|((tip, branch, key), text)| {
                let mut task = parse_task(key, &text?)?;
                task.branch = Some(branch.to_owned());
                Some(Listed {
                    task,
                    changed_at: tip.committed_at,
                })
            });
        let listed = Listed::newest(copies);
        if let Ok(mut last) = self.last.lock() {
            *last = LastRead {
                objects,
                listed: listed.clone(),
            };
        }
        Ok(listed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{TaskId, TaskKey, TaskState},
        sources::{
            Runner, SystemRunner,
            testing::{FakeRunner, GitRepo},
        },
    };
    use std::sync::Arc;

    const TASK: &str = ".whackagent/tasks/10-add-collection.md";
    const BRANCH: &str = "wa/10-add-collection";

    fn branches() -> TaskBranches {
        TaskBranches::new(Git::new(Arc::new(SystemRunner)), "wa/", ".whackagent/tasks")
    }

    fn states(listed: &[Listed]) -> Vec<(TaskKey, TaskState, Option<&str>)> {
        listed
            .iter()
            .map(|listed| {
                (
                    listed.task.key.clone(),
                    listed.task.state,
                    listed.task.branch.as_deref(),
                )
            })
            .collect()
    }

    #[test]
    fn reads_the_task_file_committed_on_its_branch() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        repo.git(&["checkout", "-q", "-b", BRANCH])?;
        repo.commit(TASK, "---\nissue: 10\nstatus: to-test\n---\n")?;
        repo.git(&["checkout", "-q", "main"])?;
        let listed = branches().list(&Checkouts::main_only(repo.path()))?;
        assert_eq!(
            states(&listed),
            vec![(TaskKey::Number(TaskId(10)), TaskState::ToTest, Some(BRANCH))]
        );
        Ok(())
    }

    #[test]
    fn a_pushed_branch_newer_than_the_local_one_wins() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        repo.git(&["checkout", "-q", "-b", BRANCH])?;
        repo.commit_at(TASK, "---\nissue: 10\nstatus: coding\n---\n", 1_000)?;
        repo.git(&[
            "update-ref",
            "refs/remotes/origin/wa/10-add-collection",
            "HEAD",
        ])?;
        repo.commit_at(TASK, "---\nissue: 10\nstatus: to-test\n---\n", 2_000)?;
        repo.git(&[
            "update-ref",
            "refs/remotes/origin/wa/10-add-collection",
            "HEAD",
        ])?;
        repo.git(&["reset", "-q", "--hard", "HEAD~1"])?;
        let listed = branches().list(&Checkouts::main_only(repo.path()))?;
        assert_eq!(
            states(&listed),
            vec![(TaskKey::Number(TaskId(10)), TaskState::ToTest, Some(BRANCH))]
        );
        Ok(())
    }

    #[test]
    fn unmoved_branches_read_no_file() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::with(|command| {
            Ok(if command.starts_with("git for-each-ref") {
                "1a0d 1 refs/heads/wa/10-add-collection\n".to_owned()
            } else {
                "1a0d blob 25\n---\nstatus: to-test\n---\n\n\n".to_owned()
            })
        }));
        let branches = TaskBranches::new(
            Git::new(Arc::clone(&runner) as Arc<dyn Runner>),
            "wa/",
            ".whackagent/tasks",
        );
        let first = branches.list(&Checkouts::sample())?;
        assert_eq!(first.len(), 1);
        assert_eq!(branches.list(&Checkouts::sample())?, first);
        let reads = runner.calls();
        assert_eq!(
            reads
                .iter()
                .filter(|call| call.contains("cat-file"))
                .count(),
            1
        );
        Ok(())
    }

    #[test]
    fn a_branch_without_its_task_file_lists_nothing() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        repo.git(&["checkout", "-q", "-b", "wa/12-show-board"])?;
        repo.commit("README.md", "board\n")?;
        repo.git(&["checkout", "-q", "-b", "feature/10-add-collection"])?;
        repo.commit(TASK, "---\nissue: 10\nstatus: to-test\n---\n")?;
        assert_eq!(
            branches().list(&Checkouts::main_only(repo.path()))?,
            Vec::new()
        );
        Ok(())
    }
}
