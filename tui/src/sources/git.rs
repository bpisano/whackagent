use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use super::{RunError, Runner};

const GIT: &str = "git";

/// A checkout of a repo besides its main one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    /// Its folder.
    pub path: PathBuf,
    /// The branch checked out in it, none when detached.
    pub branch: Option<String>,
}

/// Every checkout of one repo: where its task files can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkouts {
    /// The main checkout.
    pub root: PathBuf,
    /// The other ones.
    pub worktrees: Vec<Worktree>,
}

impl Checkouts {
    /// The main checkout at `root` alone.
    #[must_use]
    pub const fn main_only(root: PathBuf) -> Self {
        Self {
            root,
            worktrees: Vec::new(),
        }
    }
}

/// Reads repos through `git`.
#[derive(Clone)]
pub struct Git {
    runner: Arc<dyn Runner>,
}

impl Git {
    /// Runs `git` through `runner`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        Self { runner }
    }

    /// The main checkout of the repo `cwd` is in, worktree or not.
    ///
    /// # Errors
    /// [`RunError`] when `cwd` is in no repo or `git` fails.
    pub fn root_of(&self, cwd: &Path) -> Result<PathBuf, RunError> {
        let common = self.git(
            cwd,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let common = PathBuf::from(common.trim());
        Ok(match common.parent() {
            Some(parent) if common.ends_with(".git") => parent.to_path_buf(),
            _ => common,
        })
    }

    /// The checkouts of the repo whose main checkout is `root`.
    ///
    /// # Errors
    /// [`RunError`] when `git` fails.
    pub fn checkouts(&self, root: &Path) -> Result<Checkouts, RunError> {
        let list = self.git(root, &["worktree", "list", "--porcelain"])?;
        let worktrees = list
            .split("\n\n")
            .filter_map(|entry| {
                let mut path = None;
                let mut branch = None;
                for line in entry.lines() {
                    if let Some(found) = line.strip_prefix("worktree ") {
                        path = Some(PathBuf::from(found));
                    } else if let Some(found) = line.strip_prefix("branch ") {
                        branch = Some(found.trim_start_matches("refs/heads/").to_owned());
                    }
                }
                Some(Worktree {
                    path: path?,
                    branch,
                })
            })
            .filter(|worktree| worktree.path != root)
            .collect();
        Ok(Checkouts {
            root: root.to_path_buf(),
            worktrees,
        })
    }

    fn git(&self, cwd: &Path, args: &[&str]) -> Result<String, RunError> {
        self.runner.run(Path::new(GIT), args, cwd)
    }
}

#[cfg(test)]
impl Checkouts {
    /// `/repo`, no worktree.
    #[must_use]
    pub fn sample() -> Self {
        Self::main_only(PathBuf::from("/repo"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::FakeRunner;

    const PORCELAIN: &str = "worktree /repo\nHEAD 1a0d\nbranch refs/heads/main\n\n\
        worktree /wt/10-add-collection\nHEAD 2b1e\nbranch refs/heads/wa/10-add-collection\n\n\
        worktree /wt/detached\nHEAD 3c2f\ndetached\n";

    #[test]
    fn lists_the_worktrees_beside_the_main_checkout() -> anyhow::Result<()> {
        let git = Git::new(Arc::new(FakeRunner::answering(PORCELAIN)));
        assert_eq!(
            git.checkouts(Path::new("/repo"))?.worktrees,
            vec![
                Worktree {
                    path: PathBuf::from("/wt/10-add-collection"),
                    branch: Some("wa/10-add-collection".to_owned()),
                },
                Worktree {
                    path: PathBuf::from("/wt/detached"),
                    branch: None,
                },
            ]
        );
        Ok(())
    }

    #[test]
    fn the_root_of_a_worktree_is_its_main_checkout() -> anyhow::Result<()> {
        let git = Git::new(Arc::new(FakeRunner::answering("/repo/.git\n")));
        assert_eq!(
            git.root_of(Path::new("/wt/10-add-collection"))?,
            PathBuf::from("/repo")
        );
        Ok(())
    }
}
