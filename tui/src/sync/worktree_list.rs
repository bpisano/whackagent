use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::sources::{Checkouts, Git};

const GIT_FOLDER: &str = ".git";
/// What `git worktree list` reads in the repo's git folder, besides each worktree's.
const HEAD: &str = "HEAD";
const WORKTREES: &str = "worktrees";
/// What it reads in each worktree's folder: where the worktree is, its branch.
const WORKTREE_FILES: [&str; 2] = ["gitdir", "HEAD"];

/// When each file that tells the checkouts was last written.
type Stamps = Vec<(PathBuf, Option<SystemTime>)>;

/// The checkouts of one repo. `git worktree list` runs again only once a worktree is added, moved
/// or removed, or a branch checked out; in a folder that is no repo, only once it becomes one.
#[derive(Debug, Default)]
pub(super) struct WorktreeList {
    read: Read,
}

/// What `git` last answered for.
#[derive(Debug, Default, PartialEq, Eq)]
enum Read {
    /// Nothing yet.
    #[default]
    Never,
    /// A folder that is no repo.
    NoRepo,
    /// A repo whose files had these stamps.
    Repo(Stamps),
}

impl WorktreeList {
    /// The checkouts of the repo at `root`, none when they are the last ones again or `git`
    /// can't tell them.
    pub(super) fn changed(&mut self, git: &Git, root: &Path) -> Option<Checkouts> {
        // Taken before `git` runs: a change landing meanwhile shows next time.
        // A bare repo is its own git folder.
        let read = stamps(&root.join(GIT_FOLDER))
            .or_else(|| stamps(root))
            .map_or(Read::NoRepo, Read::Repo);
        if self.read == read {
            return None;
        }
        let checkouts = git.checkouts(root).ok();
        // In a repo, a failure is tried again.
        if checkouts.is_some() || read == Read::NoRepo {
            self.read = read;
        }
        checkouts
    }
}

/// The stamps of the repo whose git folder is `git_folder`, none when it isn't one.
fn stamps(git_folder: &Path) -> Option<Stamps> {
    let head = git_folder.join(HEAD);
    let head = (head.clone(), Some(modified(&head)?));
    // A repo without worktrees has no such folder.
    let mut worktrees: Vec<PathBuf> = fs::read_dir(git_folder.join(WORKTREES))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    worktrees.sort_unstable();
    let files = worktrees
        .iter()
        .flat_map(|worktree| WORKTREE_FILES.map(|file| worktree.join(file)))
        .map(|file| {
            let modified = modified(&file);
            (file, modified)
        });
    Some(std::iter::once(head).chain(files).collect())
}

/// When `path` was last written, none when it can't be told.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{
        RunError, Runner, SystemRunner,
        testing::{FakeRunner, GitRepo},
    };
    use std::sync::Arc;

    fn branches(checkouts: Option<Checkouts>) -> Option<Vec<Option<String>>> {
        checkouts.map(|checkouts| {
            checkouts
                .worktrees
                .into_iter()
                .map(|worktree| worktree.branch)
                .collect()
        })
    }

    #[test]
    fn a_folder_outside_git_is_asked_once_until_it_becomes_a_repo() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("git"),
            stderr: "not a git repository".to_owned(),
        }));
        let git = Git::new(Arc::clone(&runner) as Arc<dyn Runner>);
        let mut list = WorktreeList::default();
        for _ in 0..3 {
            assert_eq!(list.changed(&git, dir.path()), None);
        }
        assert_eq!(runner.calls().len(), 1);
        crate::sources::testing::git(dir.path(), &["init", "-q"])?;
        list.changed(&git, dir.path());
        assert_eq!(runner.calls().len(), 2);
        Ok(())
    }

    #[test]
    fn git_lists_the_worktrees_again_once_they_change() -> anyhow::Result<()> {
        let repo = GitRepo::new()?;
        let outside = tempfile::tempdir()?;
        let path = outside.path().canonicalize()?.join("wt");
        let folder = path.to_string_lossy().into_owned();
        let git = Git::new(Arc::new(SystemRunner));
        let mut list = WorktreeList::default();
        assert_eq!(branches(list.changed(&git, &repo.path())), Some(Vec::new()));
        assert_eq!(list.changed(&git, &repo.path()), None);

        repo.git(&["worktree", "add", "-q", "-b", "wa/1-x", &folder])?;
        let added = branches(list.changed(&git, &repo.path()));
        assert_eq!(added, Some(vec![Some("wa/1-x".to_owned())]));
        assert_eq!(list.changed(&git, &repo.path()), None);

        repo.git(&["-C", &folder, "checkout", "-q", "-b", "wa/2-y"])?;
        let switched = branches(list.changed(&git, &repo.path()));
        assert_eq!(switched, Some(vec![Some("wa/2-y".to_owned())]));

        repo.git(&["worktree", "remove", "--force", &folder])?;
        assert_eq!(branches(list.changed(&git, &repo.path())), Some(Vec::new()));
        Ok(())
    }
}
