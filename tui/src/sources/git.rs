use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use super::{RunError, Runner};

const GIT: &str = "git";
const REF_FORMAT: &str = "--format=%(objectname) %(committerdate:unix) %(refname)";
const MISSING: &str = " missing";
const AHEAD: &str = "# branch.ab ";
const UPSTREAM: &str = "# branch.upstream ";

/// A branch tip, local or remote-tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ref {
    /// Its full name: `refs/heads/wa/10-add-collection`.
    pub name: String,
    /// The commit it points to.
    pub commit: String,
    /// When that commit was made.
    pub committed_at: SystemTime,
}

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
    /// The branch checked out in the main checkout, none when detached or unknown.
    pub branch: Option<String>,
    /// The other ones.
    pub worktrees: Vec<Worktree>,
}

impl Checkouts {
    /// The main checkout at `root` alone.
    #[must_use]
    pub const fn main_only(root: PathBuf) -> Self {
        Self {
            root,
            branch: None,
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
        let (main, worktrees): (Vec<Worktree>, Vec<Worktree>) = list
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
            .partition(|worktree| worktree.path == root);
        Ok(Checkouts {
            root: root.to_path_buf(),
            branch: main.into_iter().find_map(|main| main.branch),
            worktrees,
        })
    }

    /// The branch tips of the repo at `root` matching `patterns`, such as `refs/heads/wa/*`.
    ///
    /// # Errors
    /// [`RunError`] when `root` is in no repo or `git` fails.
    pub fn refs(&self, root: &Path, patterns: &[&str]) -> Result<Vec<Ref>, RunError> {
        let args: Vec<&str> = ["for-each-ref", REF_FORMAT]
            .into_iter()
            .chain(patterns.iter().copied())
            .collect();
        let list = self.git(root, &args)?;
        Ok(list
            .lines()
            .filter_map(|line| {
                let mut fields = line.splitn(3, ' ');
                let commit = fields.next()?;
                let seconds = fields.next()?.parse().ok()?;
                Some(Ref {
                    commit: commit.to_owned(),
                    committed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
                    name: fields.next()?.to_owned(),
                })
            })
            .collect())
    }

    /// The text of each file `<commit>:<path>` in `objects`, in order, none where it doesn't
    /// exist. One `git` run for all of them.
    ///
    /// # Errors
    /// [`RunError`] when `root` is in no repo or `git` fails.
    pub fn files(&self, root: &Path, objects: &[String]) -> Result<Vec<Option<String>>, RunError> {
        if objects.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = objects.join("\n");
        input.push('\n');
        let output = self.runner.run_with_input(
            Path::new(GIT),
            &["cat-file", "--batch"],
            root,
            Some(&input),
        )?;
        let mut rest = output.as_str();
        Ok(objects.iter().map(|_| next_file(&mut rest)).collect())
    }

    /// Updates the remote-tracking branches of the repo at `root` from `origin`.
    ///
    /// # Errors
    /// [`RunError`] when `origin` can't be reached or `git` fails.
    pub fn fetch(&self, root: &Path) -> Result<(), RunError> {
        self.git(root, &["fetch", "--quiet", "--prune", "origin"])
            .map(drop)
    }

    /// Whether the checkout at `path` has commits its upstream lacks: files changed but not
    /// committed never count, there is nothing to push yet. A branch never pushed has commits no
    /// remote has.
    ///
    /// # Errors
    /// [`RunError`] when `path` is in no repo or `git` fails.
    pub fn unpushed(&self, path: &Path) -> Result<bool, RunError> {
        let status = self.git(
            path,
            &["status", "--porcelain=v2", "--branch", "--untracked-files=no"],
        )?;
        let ahead = status.lines().any(|line| {
            line.strip_prefix(AHEAD)
                .is_some_and(|counts| !counts.starts_with("+0 "))
        });
        if ahead || status.lines().any(|line| line.starts_with(UPSTREAM)) {
            return Ok(ahead);
        }
        let off_remotes = self.git(path, &["rev-list", "--count", "HEAD", "--not", "--remotes"])?;
        Ok(off_remotes.trim() != "0")
    }

    fn git(&self, cwd: &Path, args: &[&str]) -> Result<String, RunError> {
        self.runner.run(Path::new(GIT), args, cwd)
    }
}

/// The next file of `git cat-file --batch`'s `rest`, none when missing, taken off `rest`.
/// Output that can't be read leaves `rest` empty: every later file reads as missing.
fn next_file(rest: &mut &str) -> Option<String> {
    let (header, after) = rest.split_once('\n')?;
    if header.ends_with(MISSING) {
        *rest = after;
        return None;
    }
    let Some((text, next)) = split_file(header, after) else {
        *rest = "";
        return None;
    };
    *rest = next;
    Some(text.to_owned())
}

/// `<object> blob <size>` and what follows → the file's text and the output after it.
fn split_file<'a>(header: &str, after: &'a str) -> Option<(&'a str, &'a str)> {
    let size = header.rsplit(' ').next()?.parse().ok()?;
    Some((after.get(..size)?, after.get(size..)?.strip_prefix('\n')?))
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

    fn unpushed(status: &str) -> Result<bool, RunError> {
        Git::new(Arc::new(FakeRunner::answering(status))).unpushed(Path::new("/wt/14"))
    }

    #[test]
    fn a_checkout_in_step_with_its_upstream_is_pushed() -> anyhow::Result<()> {
        assert!(!unpushed(
            "# branch.oid 1a0d\n# branch.head wa/14\n# branch.upstream origin/wa/14\n# branch.ab +0 -2\n"
        )?);
        Ok(())
    }

    #[test]
    fn a_commit_ahead_of_the_upstream_is_unpushed() -> anyhow::Result<()> {
        assert!(unpushed("# branch.head wa/14\n# branch.ab +1 -0\n")?);
        Ok(())
    }

    fn never_pushed(off_remotes: &'static str) -> Result<bool, RunError> {
        let runner = FakeRunner::with(move |command| {
            Ok(if command.starts_with("git rev-list") {
                off_remotes.to_owned()
            } else {
                "# branch.oid 1a0d\n# branch.head wa/14\n".to_owned()
            })
        });
        Git::new(Arc::new(runner)).unpushed(Path::new("/wt/14"))
    }

    #[test]
    fn a_branch_never_pushed_with_its_own_commits_is_unpushed() -> anyhow::Result<()> {
        assert!(never_pushed("2\n")?);
        Ok(())
    }

    #[test]
    fn a_branch_never_pushed_without_its_own_commits_is_pushed() -> anyhow::Result<()> {
        assert!(!never_pushed("0\n")?);
        Ok(())
    }

    #[test]
    fn a_changed_file_on_a_pushed_branch_is_pushed() -> anyhow::Result<()> {
        assert!(!unpushed(
            "# branch.head wa/14\n# branch.upstream origin/wa/14\n# branch.ab +0 -0\n1 .M N... 100644 100644 100644 a b tui/src/app.rs\n? x.snap.new\n"
        )?);
        Ok(())
    }

    #[test]
    fn lists_the_worktrees_beside_the_main_checkout() -> anyhow::Result<()> {
        let git = Git::new(Arc::new(FakeRunner::answering(PORCELAIN)));
        let checkouts = git.checkouts(Path::new("/repo"))?;
        assert_eq!(checkouts.branch.as_deref(), Some("main"));
        assert_eq!(
            checkouts.worktrees,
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

    #[test]
    fn reads_each_file_and_tells_the_missing_ones() -> anyhow::Result<()> {
        let output = "a1 blob 21\n---\nstatus: todo\n---\n\nb2:x.md missing\nc3 blob 3\nend\n";
        let git = Git::new(Arc::new(FakeRunner::answering(output)));
        let objects = ["a1:t.md", "b2:x.md", "c3:y.md"].map(str::to_owned);
        assert_eq!(
            git.files(Path::new("/repo"), &objects)?,
            vec![
                Some("---\nstatus: todo\n---\n".to_owned()),
                None,
                Some("end".to_owned()),
            ]
        );
        Ok(())
    }

    #[test]
    fn unreadable_output_reads_as_missing_files() -> anyhow::Result<()> {
        let git = Git::new(Arc::new(FakeRunner::answering("a1 blob 999\nshort\n")));
        let objects = ["a1:t.md", "b2:x.md"].map(str::to_owned);
        assert_eq!(git.files(Path::new("/repo"), &objects)?, vec![None, None]);
        Ok(())
    }

    #[test]
    fn lists_branch_tips_with_their_commit_time() -> anyhow::Result<()> {
        let git = Git::new(Arc::new(FakeRunner::answering(
            "1a0d 1700000000 refs/remotes/origin/wa/10-add-collection\n",
        )));
        assert_eq!(
            git.refs(Path::new("/repo"), &["refs/remotes/origin/wa/*"])?,
            vec![Ref {
                name: "refs/remotes/origin/wa/10-add-collection".to_owned(),
                commit: "1a0d".to_owned(),
                committed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            }]
        );
        Ok(())
    }
}
