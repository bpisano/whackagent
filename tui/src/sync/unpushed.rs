use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::sources::{Git, Worktree};

/// How long a worktree whose branch didn't move keeps its answer: [`Tips`] doesn't show an upstream
/// of another name, nor its commits reaching a remote through another branch.
const KEPT: Duration = Duration::from_secs(30);
/// Most worktrees read again at once because their answer is old: they take turns.
const OLD_AT_ONCE: usize = 4;

/// Where a branch stands, here and on `origin`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Tips {
    local: Option<String>,
    pushed: Option<String>,
}

/// What `git` said of one worktree.
#[derive(Debug, Clone)]
struct Answer {
    tips: Tips,
    asked_at: Instant,
    unpushed: bool,
}

/// Which worktrees have commits not pushed. `git status` runs in one only when its branch moved, or
/// when its answer is old.
#[derive(Debug, Default)]
pub(super) struct Unpushed {
    answers: HashMap<PathBuf, Answer>,
}

impl Unpushed {
    /// The branches among those of `worktrees`, checkouts of the repo at `root`, with work not
    /// pushed, as of `now`.
    pub(super) fn branches<'a>(
        &mut self,
        git: &Git,
        root: &Path,
        worktrees: impl Iterator<Item = &'a Worktree>,
        now: Instant,
    ) -> Vec<String> {
        let checked_out: Vec<(&Path, &str)> = worktrees
            .filter_map(|worktree| Some((worktree.path.as_path(), worktree.branch.as_deref()?)))
            .collect();
        self.answers
            .retain(|path, _| checked_out.iter().any(|(kept, _)| kept == path));
        if checked_out.is_empty() {
            return Vec::new();
        }
        let tips = tips(git, root, &checked_out);
        let mut old: Vec<(Instant, &Path)> = checked_out
            .iter()
            .filter_map(|(path, _)| Some((self.answers.get(*path)?.asked_at, *path)))
            .filter(|(asked_at, _)| now.saturating_duration_since(*asked_at) >= KEPT)
            .collect();
        old.sort_unstable();
        old.truncate(OLD_AT_ONCE);
        for ((path, _), tips) in checked_out.iter().zip(tips) {
            let moved = self
                .answers
                .get(*path)
                .is_none_or(|answer| answer.tips != tips);
            if moved || old.iter().any(|(_, old)| old == path) {
                let answer = Answer {
                    tips,
                    asked_at: now,
                    // A worktree git can't read shows no mark: its work is unknown, not unpushed.
                    unpushed: git.unpushed(path).unwrap_or(false),
                };
                self.answers.insert(path.to_path_buf(), answer);
            }
        }
        checked_out
            .into_iter()
            .filter(|(path, _)| {
                self.answers
                    .get(*path)
                    .is_some_and(|answer| answer.unpushed)
            })
            .map(|(_, branch)| branch.to_owned())
            .collect()
    }

    /// Reads every worktree again at the next call.
    pub(super) fn forget(&mut self) {
        self.answers.clear();
    }
}

/// The tips of each branch of `checked_out`, in order, in one `git` run.
fn tips(git: &Git, root: &Path, checked_out: &[(&Path, &str)]) -> Vec<Tips> {
    let names: Vec<[String; 2]> = checked_out
        .iter()
        .map(|(_, branch)| {
            [
                format!("refs/heads/{branch}"),
                format!("refs/remotes/origin/{branch}"),
            ]
        })
        .collect();
    let patterns: Vec<&str> = names.iter().flatten().map(String::as_str).collect();
    // Unread tips look unmoved: the answers still get old.
    let refs: HashMap<String, String> = git
        .refs(root, &patterns)
        .unwrap_or_default()
        .into_iter()
        .map(|tip| (tip.name, tip.commit))
        .collect();
    names
        .iter()
        .map(|[local, pushed]| Tips {
            local: refs.get(local).cloned(),
            pushed: refs.get(pushed).cloned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{Runner, testing::FakeRunner};
    use std::sync::{Arc, Mutex, PoisonError};

    /// Six worktrees, the first one's branch at the commit `tip` holds, none with work to push.
    struct Repo {
        tip: Arc<Mutex<String>>,
        runner: Arc<FakeRunner>,
        worktrees: Vec<Worktree>,
    }

    impl Repo {
        fn new() -> Self {
            let tip = Arc::new(Mutex::new("a1".to_owned()));
            let read = Arc::clone(&tip);
            let runner = FakeRunner::with(move |command| {
                Ok(if command.starts_with("git for-each-ref") {
                    let tip = read.lock().unwrap_or_else(PoisonError::into_inner);
                    format!("{tip} 1 refs/heads/wa/0\n")
                } else {
                    "# branch.upstream origin/wa\n# branch.ab +1 -0\n".to_owned()
                })
            });
            Self {
                tip,
                runner: Arc::new(runner),
                worktrees: (0..6)
                    .map(|index| Worktree {
                        path: PathBuf::from(format!("/wt/{index}")),
                        branch: Some(format!("wa/{index}")),
                    })
                    .collect(),
            }
        }

        fn ask(&self, unpushed: &mut Unpushed, now: Instant) -> Vec<String> {
            let git = Git::new(Arc::clone(&self.runner) as Arc<dyn Runner>);
            unpushed.branches(&git, Path::new("/repo"), self.worktrees.iter(), now)
        }

        fn statuses(&self) -> usize {
            self.runner
                .calls()
                .iter()
                .filter(|call| call.starts_with("git status"))
                .count()
        }
    }

    #[test]
    fn unmoved_branches_run_no_status() {
        let (repo, mut unpushed, now) = (Repo::new(), Unpushed::default(), Instant::now());
        let first = repo.ask(&mut unpushed, now);
        assert_eq!((first.len(), repo.statuses()), (6, 6));
        assert_eq!(
            repo.ask(&mut unpushed, now + Duration::from_secs(10)),
            first
        );
        assert_eq!(repo.statuses(), 6);
    }

    #[test]
    fn a_moved_branch_is_read_again_alone() {
        let (repo, mut unpushed, now) = (Repo::new(), Unpushed::default(), Instant::now());
        repo.ask(&mut unpushed, now);
        "b2".clone_into(&mut repo.tip.lock().unwrap_or_else(PoisonError::into_inner));
        repo.ask(&mut unpushed, now);
        assert_eq!(repo.statuses(), 7);
    }

    #[test]
    fn old_answers_are_read_again_in_turns() {
        let (repo, mut unpushed, now) = (Repo::new(), Unpushed::default(), Instant::now());
        repo.ask(&mut unpushed, now);
        repo.ask(&mut unpushed, now + KEPT);
        assert_eq!(repo.statuses(), 6 + OLD_AT_ONCE);
        repo.ask(&mut unpushed, now + KEPT);
        assert_eq!(repo.statuses(), 12);
    }

    #[test]
    fn a_refresh_reads_every_worktree_again() {
        let (repo, mut unpushed, now) = (Repo::new(), Unpushed::default(), Instant::now());
        repo.ask(&mut unpushed, now);
        unpushed.forget();
        repo.ask(&mut unpushed, now);
        assert_eq!(repo.statuses(), 12);
    }
}
