use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};

use super::{Holder, JobId, Machine, Session, SessionId, SessionStatus, Task, Workspaces};

/// A lock someone else took longer ago than this is an orphan: the board's default
/// `WA_STALE_AFTER_HOURS`.
const STALE_AFTER: Duration = Duration::from_hours(24);

/// Where ↵ on a task takes the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionTarget {
    /// Its session runs in a terminal tab here: bring the tab to the front.
    Focus {
        /// The session's Claude process.
        pid: u32,
    },
    /// Its session runs in the background here: `claude attach <job>` inside the TUI.
    Attach {
        /// The id `claude --bg` printed.
        job: JobId,
    },
    /// Its session ended here: `claude --bg --resume <session>` in `cwd`, then attached.
    Resume {
        /// The session.
        session: SessionId,
        /// Where it ran.
        cwd: PathBuf,
    },
    /// No session here, or a new one asked: a new background one, then attached.
    Start {
        /// The project's main checkout.
        cwd: PathBuf,
        /// The command it runs first: `/wa-task #12`. None leaves it idle, waiting for one.
        prompt: Option<String>,
    },
    /// The lock is held here but no session is known to hold it: nothing opens, the way out is
    /// releasing the lock.
    Unknown,
}

impl SessionTarget {
    /// Whether the session shows inside the TUI: everything but a focused tab.
    #[must_use]
    pub const fn takes_terminal(&self) -> bool {
        match self {
            Self::Focus { .. } | Self::Unknown => false,
            Self::Attach { .. } | Self::Resume { .. } | Self::Start { .. } => true,
        }
    }
}

/// What a task's row shows beside its state, computed on each sync, never written anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// This machine holds the lock and its session works, whatever the task's state.
    Working,
    /// This machine holds the lock and its session asked the user a question.
    Asking,
    /// This machine holds the lock and its session stopped on a blocker.
    Blocked,
    /// This machine holds the lock, nothing works on it: its session ended, its turn ended with
    /// nothing asked, or no session is known.
    Interrupted,
    /// Someone else holds the lock.
    Held(Holder),
    /// Someone else took the lock long ago: it can be released.
    Orphan(Holder),
    /// Its worktree has work not pushed.
    Unpushed,
}

impl Mark {
    /// Whether its row shows the task's plan: its lock is held here.
    #[must_use]
    pub const fn shows_plan(&self) -> bool {
        matches!(
            self,
            Self::Working | Self::Asking | Self::Blocked | Self::Interrupted
        )
    }
}

/// Who holds a task's lock, as this machine sees it.
#[derive(Clone, Copy)]
enum Hold<'a> {
    Free,
    Here,
    Elsewhere(&'a Holder),
}

/// What this machine knows of a project: who it is, where the project is checked out, the
/// sessions that run in it and the workspaces holding its tasks.
#[derive(Debug, Clone, Copy)]
pub struct Local<'a> {
    /// This machine, none when its name can't be read: no claim is then from it.
    pub machine: Option<&'a Machine>,
    /// The main checkout, then its worktrees.
    pub checkouts: &'a [PathBuf],
    /// The workspaces, as the journal tells them.
    pub workspaces: &'a Workspaces,
    /// Sessions running in the project now, and those ended lately.
    pub sessions: &'a [Session],
    /// The time marks are computed at.
    pub now: SystemTime,
}

/// The mark of a task, and where ↵ takes the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// What its row shows beside its state.
    pub mark: Option<Mark>,
    /// Where ↵ goes, none for a closed task nobody worked on here.
    pub target: Option<SessionTarget>,
}

/// Resolves `task` from what `local` knows of its project.
///
/// The session of the workspace holding the task is its session. A lock held here shows what
/// that session does: works, asks, is blocked; ended, idle or unknown, it is interrupted and ↵
/// never starts a new session. Without a workspace, a session in the worktree the claim names
/// holds it; the main checkout runs too many sessions to tell.
#[must_use]
pub fn resolve(task: &Task, local: &Local) -> Resolution {
    let own = local.checkouts.first().and_then(|root| {
        local
            .workspaces
            .session_of_task(root, &task.key, local.sessions)
    });
    let live = own.filter(|session| !session.ended);
    let hold = hold(task, local, live.is_some());
    let in_claimed_worktree = task.lock.as_ref().and_then(|lock| {
        let folder = lock.holder.folder()?;
        if local.checkouts.first().map(PathBuf::as_path) == Some(folder) {
            return None;
        }
        local
            .sessions
            .iter()
            .find(|session| session.cwd.as_path() == folder)
    });
    let mark = match hold {
        Hold::Elsewhere(holder) if is_stale(holder, local.now) => {
            Some(Mark::Orphan(holder.clone()))
        }
        Hold::Elsewhere(holder) => Some(Mark::Held(holder.clone())),
        Hold::Here => {
            let status = if own.is_some() {
                live.map(|session| session.status)
            } else {
                in_claimed_worktree.map(|session| session.status)
            };
            Some(match status {
                Some(SessionStatus::Running) => Mark::Working,
                Some(SessionStatus::Question) => Mark::Asking,
                Some(SessionStatus::Blocked) => Mark::Blocked,
                Some(SessionStatus::Idle) | None => Mark::Interrupted,
            })
        }
        Hold::Free => task.unpushed.then_some(Mark::Unpushed),
    };
    let target = match (hold, own) {
        (Hold::Here, None) => Some(
            in_claimed_worktree.map_or(SessionTarget::Unknown, Session::target),
        ),
        (Hold::Free | Hold::Here, Some(own)) => Some(own.target()),
        (Hold::Elsewhere(_), _) | (Hold::Free, None) => start(task, local.checkouts),
    };
    Resolution { mark, target }
}

/// The lock is held here when its claim names this machine and one of the project's
/// checkouts, or when it names no machine and the task's workspace has a live session here.
fn hold<'a>(task: &'a Task, local: &Local<'a>, live_here: bool) -> Hold<'a> {
    let Some(lock) = &task.lock else {
        return Hold::Free;
    };
    let names_a_machine = lock.holder.agent.contains(':');
    let on_this_machine = local
        .machine
        .is_some_and(|machine| lock.holder.is_on(machine, local.checkouts));
    if on_this_machine || (live_here && !names_a_machine) {
        Hold::Here
    } else {
        Hold::Elsewhere(&lock.holder)
    }
}

fn is_stale(holder: &Holder, now: SystemTime) -> bool {
    holder.age(now) > STALE_AFTER
}

/// A new idle session in the main checkout, none once the task is closed.
fn start(task: &Task, checkouts: &[PathBuf]) -> Option<SessionTarget> {
    let root = checkouts.first().filter(|_| task.state.is_live())?;
    Some(SessionTarget::Start {
        cwd: root.clone(),
        prompt: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Lock, LockPhase, TaskId, TaskKey, TaskState};

    const ROOT: &str = "/repo";
    const HOUR: Duration = Duration::from_hours(1);
    /// W1 launched in `/repo`, its job run by session `s1`, holding #14 and #15.
    const HOLDING: &str = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"job","ws":"W1","job":"s1"}
{"event":"claim","ws":"W1","task":14,"from":"todo","to":"coding"}
{"event":"claim","ws":"W1","task":15,"from":"todo","to":"coding"}"#;

    fn at(hours: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + HOUR * u32::try_from(hours).unwrap_or(u32::MAX)
    }

    fn now() -> SystemTime {
        at(100)
    }

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), "Link sessions", state)
    }

    fn locked(number: u32, agent: &str, since: SystemTime) -> Task {
        Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: Holder {
                    agent: agent.to_owned(),
                    since,
                },
            }),
            ..task(number, TaskState::Coding)
        }
    }

    fn mine(number: u32) -> Task {
        locked(number, "me-mbp:/repo", at(90))
    }

    /// The session `s1` of W1, its process gone: what `/exit`, a closed terminal, a quit iTerm
    /// and a reboot all leave.
    fn ended() -> Session {
        Session {
            status: SessionStatus::Idle,
            cwd: PathBuf::from("/wt/14"),
            ended: true,
            ..Session::sample()
        }
    }

    fn resolved(task: &Task, sessions: &[Session]) -> Resolution {
        resolved_in("", task, sessions)
    }

    fn resolved_in(journal: &str, task: &Task, sessions: &[Session]) -> Resolution {
        let machine = Machine::new("me-mbp");
        let checkouts = [PathBuf::from(ROOT), PathBuf::from("/wt/14")];
        resolve(
            task,
            &Local {
                machine: Some(&machine),
                checkouts: &checkouts,
                workspaces: &Workspaces::fold(journal),
                sessions,
                now: now(),
            },
        )
    }

    fn resume(session: &str) -> SessionTarget {
        SessionTarget::Resume {
            session: SessionId(session.to_owned()),
            cwd: PathBuf::from("/wt/14"),
        }
    }

    fn start_here() -> SessionTarget {
        SessionTarget::Start {
            cwd: PathBuf::from(ROOT),
            prompt: None,
        }
    }

    #[test]
    fn a_job_of_the_workspace_of_a_free_task_is_attached_again() {
        let job = SessionId("s1".to_owned()).job();
        let running = Session {
            job: Some(job.clone()),
            ..Session::sample()
        };
        assert_eq!(
            resolved_in(HOLDING, &task(14, TaskState::Todo), &[running]),
            Resolution {
                mark: None,
                target: Some(SessionTarget::Attach { job }),
            }
        );
    }

    #[test]
    fn a_workspace_never_holds_a_lock_another_machine_took() {
        let holder = "alice-mbp:/repo";
        assert_eq!(
            resolved_in(HOLDING, &locked(14, holder, at(90)), &[Session::sample()]).mark,
            Some(Mark::Held(Holder {
                agent: holder.to_owned(),
                since: at(90),
            }))
        );
    }

    #[test]
    fn a_gone_process_holding_the_lock_is_interrupted_and_resumes() {
        assert_eq!(
            resolved_in(HOLDING, &mine(14), &[ended()]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
        assert_eq!(
            resolved_in(HOLDING, &mine(15), &[ended()]).target,
            Some(resume("s1"))
        );
    }

    #[test]
    fn exit_after_the_round_ended_resumes_without_a_mark() {
        assert_eq!(
            resolved_in(HOLDING, &task(14, TaskState::ToTest), &[ended()]),
            Resolution {
                mark: None,
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_session_running_in_a_tab_is_focused() {
        let tab = Session {
            pid: 42,
            ..Session::sample()
        };
        assert_eq!(
            resolved_in(HOLDING, &mine(14), &[tab]),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 42 }),
            }
        );
    }

    #[test]
    fn a_task_of_no_workspace_ignores_the_sessions_of_others() {
        let other = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"job","ws":"W1","job":"s1"}
{"event":"claim","ws":"W1","task":15,"from":"todo","to":"coding"}"#;
        assert_eq!(
            resolved_in(other, &task(14, TaskState::Todo), &[Session::sample()]).target,
            Some(start_here())
        );
    }

    #[test]
    fn a_task_held_elsewhere_starts_a_new_session_here() {
        let holder = Holder {
            agent: "alice-mbp:/Users/alice/Dev/repo".to_owned(),
            since: at(98),
        };
        assert_eq!(
            resolved(&locked(14, &holder.agent, holder.since), &[]),
            Resolution {
                mark: Some(Mark::Held(holder)),
                target: Some(start_here()),
            }
        );
    }

    #[test]
    fn a_lock_held_elsewhere_for_days_is_an_orphan() {
        let orphan = locked(14, "alice-mbp:/repo", at(10));
        assert!(matches!(
            resolved(&orphan, &[]).mark,
            Some(Mark::Orphan(holder)) if holder.machine() == "alice-mbp"
        ));
    }

    #[test]
    fn work_not_pushed_shows_when_nothing_else_does() {
        let unpushed = Task {
            unpushed: true,
            ..task(14, TaskState::ToTest)
        };
        assert_eq!(resolved(&unpushed, &[]).mark, Some(Mark::Unpushed));
    }

    #[test]
    fn every_live_state_starts_an_idle_session_in_the_main_checkout() {
        for state in [
            TaskState::Draft,
            TaskState::Todo,
            TaskState::ToTest,
            TaskState::ToClose,
        ] {
            assert_eq!(resolved(&task(9, state), &[]).target, Some(start_here()));
        }
    }

    #[test]
    fn a_closed_task_nobody_worked_on_here_goes_nowhere() {
        assert_eq!(resolved(&task(9, TaskState::Done), &[]).target, None);
    }

    #[test]
    fn focusing_a_tab_keeps_the_terminal() {
        assert!(!SessionTarget::Focus { pid: 1 }.takes_terminal());
        assert!(resume("s1").takes_terminal());
    }

    #[test]
    fn no_task_is_inferred_from_agent_text() {
        let word = concat!("descr", "iption");
        for source in [
            include_str!("session_target.rs"),
            include_str!("../../../scripts/board-hook"),
        ] {
            assert!(!source.contains(word));
        }
    }

    /// The claim `github-board list --owners` prints for a task this machine locked outside any
    /// workspace.
    fn claimed_by(agent: &str, hours_ago: u64) -> Task {
        locked(14, agent, at(100 - hours_ago))
    }

    #[test]
    fn a_claim_of_this_machine_without_workspace_is_interrupted_and_opens_no_new_session() {
        let claimed = claimed_by("Me-MBP:/repo", 1);
        assert_eq!(
            resolved(&claimed, &[]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(SessionTarget::Unknown),
            }
        );
    }

    #[test]
    fn a_session_asking_or_blocked_in_the_claimed_worktree_shows_it() {
        for (status, mark) in [
            (SessionStatus::Question, Mark::Asking),
            (SessionStatus::Blocked, Mark::Blocked),
            (SessionStatus::Idle, Mark::Interrupted),
        ] {
            let there = Session {
                pid: 9,
                cwd: PathBuf::from("/wt/14"),
                status,
                ..Session::sample()
            };
            assert_eq!(
                resolved(&claimed_by("me-mbp:/wt/14", 1), &[there]),
                Resolution {
                    mark: Some(mark),
                    target: Some(SessionTarget::Focus { pid: 9 }),
                }
            );
        }
    }

    #[test]
    fn a_claim_of_this_machine_focuses_the_session_running_where_it_was_taken() {
        let claimed = claimed_by("me-mbp:/wt/14", 1);
        let elsewhere = Session {
            pid: 3,
            ..Session::sample()
        };
        let there = Session {
            pid: 9,
            cwd: PathBuf::from("/wt/14"),
            ..Session::sample()
        };
        assert_eq!(
            resolved(&claimed, &[elsewhere, there]),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 9 }),
            }
        );
    }

    #[test]
    fn a_claim_without_workspace_in_the_main_checkout_is_interrupted_whatever_runs_there() {
        let unrelated = Session {
            id: SessionId("other".to_owned()),
            pid: 9,
            ..Session::sample()
        };
        assert_eq!(
            resolved(&claimed_by("me-mbp:/repo", 1), &[unrelated]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(SessionTarget::Unknown),
            }
        );
    }

    #[test]
    fn an_ended_workspace_session_with_another_running_in_the_claimed_worktree_resumes_its_own() {
        let there = Session {
            id: SessionId("other".to_owned()),
            pid: 9,
            cwd: PathBuf::from("/wt/14"),
            ..Session::sample()
        };
        assert_eq!(
            resolved_in(HOLDING, &claimed_by("me-mbp:/wt/14", 1), &[ended(), there]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_workspace_session_asking_blocked_or_idle_shows_it_and_is_attached() {
        let job = SessionId("s1".to_owned()).job();
        for (status, mark) in [
            (SessionStatus::Blocked, Mark::Blocked),
            (SessionStatus::Question, Mark::Asking),
            (SessionStatus::Idle, Mark::Interrupted),
            (SessionStatus::Running, Mark::Working),
        ] {
            let waiting = Session {
                status,
                job: Some(job.clone()),
                ..Session::sample()
            };
            assert_eq!(
                resolved_in(HOLDING, &mine(14), &[waiting]),
                Resolution {
                    mark: Some(mark),
                    target: Some(SessionTarget::Attach { job: job.clone() }),
                }
            );
        }
    }

    #[test]
    fn an_autopilot_worker_lock_shows_its_parent_session() {
        let worker = Session {
            id: SessionId("agent-21".to_owned()),
            status: SessionStatus::Running,
            parent: Some(SessionId("s1".to_owned())),
            ..Session::sample()
        };
        let parent = Session {
            status: SessionStatus::Question,
            ..Session::sample()
        };
        assert_eq!(
            resolved_in(HOLDING, &mine(14), &[worker, parent]).mark,
            Some(Mark::Asking)
        );
    }

    #[test]
    fn a_lock_held_here_is_working_whatever_the_state_and_unpushed_work() {
        let claimed = Task {
            state: TaskState::ToClose,
            unpushed: true,
            ..mine(14)
        };
        assert_eq!(
            resolved_in(HOLDING, &claimed, &[Session::sample()]).mark,
            Some(Mark::Working)
        );
    }

    #[test]
    fn a_claim_of_another_machine_is_held() {
        let claimed = claimed_by("alice-mbp:/repo", 1);
        assert!(matches!(
            resolved(&claimed, &[]).mark,
            Some(Mark::Held(holder)) if holder.machine() == "alice-mbp"
        ));
    }

    #[test]
    fn a_stale_claim_of_another_machine_is_an_orphan() {
        let claimed = claimed_by("alice-mbp:/repo", 30);
        assert!(matches!(
            resolved(&claimed, &[]).mark,
            Some(Mark::Orphan(_))
        ));
    }

    #[test]
    fn a_claim_of_this_machine_in_another_clone_is_held() {
        let claimed = claimed_by("me-mbp:/tmp/other-clone", 1);
        assert!(matches!(resolved(&claimed, &[]).mark, Some(Mark::Held(_))));
    }

    #[test]
    fn only_work_here_or_stopped_here_shows_a_plan() {
        let holder = Holder {
            agent: "alice-mbp:/repo".to_owned(),
            since: now(),
        };
        assert!(Mark::Working.shows_plan());
        assert!(Mark::Interrupted.shows_plan());
        assert!(!Mark::Held(holder.clone()).shows_plan());
        assert!(!Mark::Orphan(holder).shows_plan());
        assert!(!Mark::Unpushed.shows_plan());
    }
}
