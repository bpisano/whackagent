use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::sources::Git;

const GIT_ENTRY: &str = ".git";

/// What `git` answered for a folder.
#[derive(Debug, Clone)]
struct Answer {
    /// The `.git` the folder was under when `git` was asked, none outside git.
    entry: Option<PathBuf>,
    /// The main checkout, the folder itself when `git` failed.
    root: PathBuf,
    failed: bool,
}

/// The main checkout of each folder asked about. One `git` run a folder: it is asked again only
/// once the folder sits under another `.git`.
#[derive(Debug, Default)]
pub(super) struct Roots {
    answers: HashMap<PathBuf, Answer>,
}

impl Roots {
    /// The main checkout of the repo `cwd` is in; `cwd` itself outside git.
    pub(super) fn of(&mut self, git: &Git, cwd: &Path) -> PathBuf {
        let entry = git_entry(cwd);
        if let Some(known) = self.answers.get(cwd).filter(|known| known.entry == entry) {
            return known.root.clone();
        }
        let answer = git.root_of(cwd);
        let failed = answer.is_err();
        let root = answer.unwrap_or_else(|_| cwd.to_path_buf());
        self.answers.insert(
            cwd.to_path_buf(),
            Answer {
                entry,
                root: root.clone(),
                failed,
            },
        );
        root
    }

    /// Asks `git` again for the folders in a repo it failed on.
    pub(super) fn retry_failed(&mut self) {
        self.answers
            .retain(|_, answer| !answer.failed || answer.entry.is_none());
    }
}

/// The `.git` folder or file `cwd` is under, none outside git.
fn git_entry(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .map(|folder| folder.join(GIT_ENTRY))
        .find(|entry| entry.exists())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{
        RunError, Runner,
        testing::{FakeRunner, GitRepo},
    };
    use std::{fs, sync::Arc};

    fn git(runner: &Arc<FakeRunner>) -> Git {
        Git::new(Arc::clone(runner) as Arc<dyn Runner>)
    }

    #[test]
    fn a_folder_is_asked_to_git_once() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        let runner = Arc::new(FakeRunner::answering("/main/.git\n"));
        let mut roots = Roots::default();
        for _ in 0..3 {
            assert_eq!(
                roots.of(&git(&runner), &repo.path()),
                PathBuf::from("/main")
            );
            roots.retry_failed();
        }
        assert_eq!(runner.calls().len(), 1);
        Ok(())
    }

    #[test]
    fn a_folder_put_in_a_repo_is_asked_again() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::answering("/main/.git\n"));
        let mut roots = Roots::default();
        roots.of(&git(&runner), dir.path());
        fs::create_dir(dir.path().join(".git"))?;
        roots.of(&git(&runner), dir.path());
        assert_eq!(runner.calls().len(), 2);
        Ok(())
    }

    #[test]
    fn a_failure_is_retried_in_a_repo_only() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        let outside = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("git"),
            stderr: String::new(),
        }));
        let mut roots = Roots::default();
        for _ in 0..2 {
            assert_eq!(roots.of(&git(&runner), &repo.path()), repo.path());
            assert_eq!(roots.of(&git(&runner), outside.path()), outside.path());
            roots.retry_failed();
        }
        assert_eq!(runner.calls().len(), 3);
        Ok(())
    }
}
