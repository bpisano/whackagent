use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};

use super::{
    Holder, JobId, Machine, Running, Session, SessionId, SessionLink, SessionStatus, Task, TaskKey,
};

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
    /// This machine, with the latest link of the lock's step here when the board script linked
    /// the claim.
    Here(Option<&'a SessionLink>),
    Elsewhere(&'a Holder),
}

/// What this machine knows of a project: who it is, where the project is checked out, the
/// sessions that run in it and those linked to its tasks.
#[derive(Debug, Clone, Copy)]
pub struct Local<'a> {
    /// This machine, none when its name can't be read: no claim is then from it.
    pub machine: Option<&'a Machine>,
    /// The main checkout, then its worktrees.
    pub checkouts: &'a [PathBuf],
    /// Sessions of this machine linked to the project's tasks.
    pub links: &'a [SessionLink],
    /// Sessions running in the project now.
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
/// Several sessions → the latest. An autopilot worker's link names its parent session. A lock
/// held here shows what the session holding it does: works, asks, is blocked; ended, idle or
/// unknown, it is interrupted and ↵ never starts a new session. Without a link, a session in the
/// worktree the claim names holds it; the main checkout runs too many sessions to tell.
#[must_use]
pub fn resolve(task: &Task, local: &Local) -> Resolution {
    let latest = links_of(&task.key, local.links).max_by_key(|link| link.at);
    let hold = hold(task, local);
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
        Hold::Here(link) => {
            let status = link.map_or_else(
                || in_claimed_worktree.map(|session| session.status),
                |link| status_of(link, local.sessions),
            );
            Some(match status {
                Some(SessionStatus::Running) => Mark::Working,
                Some(SessionStatus::Question) => Mark::Asking,
                Some(SessionStatus::Blocked) => Mark::Blocked,
                Some(SessionStatus::Idle) | None => Mark::Interrupted,
            })
        }
        Hold::Free => task.unpushed.then_some(Mark::Unpushed),
    };
    let target = match (hold, latest) {
        (Hold::Here(Some(link)), _) | (Hold::Here(_), Some(link)) if link.running.is_some() => {
            Some(target_of(link))
        }
        (Hold::Here(None), _) if in_claimed_worktree.is_some() => {
            in_claimed_worktree.map(Session::target)
        }
        (Hold::Free | Hold::Here(_), Some(link)) => Some(target_of(link)),
        (Hold::Here(_), None) => Some(SessionTarget::Unknown),
        (Hold::Elsewhere(_), _) | (Hold::Free, None) => start(task, local.checkouts),
    };
    Resolution { mark, target }
}

/// What the session of `link` does, none once it ended. Running but not seen in the sessions
/// yet, it works.
fn status_of(link: &SessionLink, sessions: &[Session]) -> Option<SessionStatus> {
    link.running.as_ref()?;
    Some(
        sessions
            .iter()
            .find(|session| session.id == link.session && session.parent.is_none())
            .map_or(SessionStatus::Running, |session| session.status),
    )
}

fn links_of<'a, 'k>(
    key: &'k TaskKey,
    links: &'a [SessionLink],
) -> impl Iterator<Item = &'a SessionLink> + Clone + use<'a, 'k> {
    links.iter().filter(move |link| link.task == *key)
}

/// The lock is held here when its claim names this machine and one of the project's
/// checkouts, or when the latest link of its step here still holds it and the claim names no
/// machine.
fn hold<'a>(task: &'a Task, local: &Local<'a>) -> Hold<'a> {
    let Some(lock) = &task.lock else {
        return Hold::Free;
    };
    let link = links_of(&task.key, local.links)
        .filter(|link| link.phase == lock.phase && link.event.is_lock())
        .max_by_key(|link| link.at)
        .filter(|link| link.event.holds());
    let names_a_machine = lock.holder.agent.contains(':');
    let on_this_machine = local
        .machine
        .is_some_and(|machine| lock.holder.is_on(machine, local.checkouts));
    if on_this_machine || (link.is_some() && !names_a_machine) {
        Hold::Here(link)
    } else {
        Hold::Elsewhere(&lock.holder)
    }
}

fn is_stale(holder: &Holder, now: SystemTime) -> bool {
    holder.age(now) > STALE_AFTER
}

fn session_target(running: &Running) -> SessionTarget {
    match running {
        Running::Terminal { pid } => SessionTarget::Focus { pid: *pid },
        Running::Background { job } => SessionTarget::Attach { job: job.clone() },
    }
}

fn target_of(link: &SessionLink) -> SessionTarget {
    link.running.as_ref().map_or_else(
        || SessionTarget::Resume {
            session: link.session.clone(),
            cwd: link.cwd.clone(),
        },
        session_target,
    )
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
    use crate::domain::{AgentId, LinkEvent, Lock, LockPhase, TaskId, TaskState};

    const ROOT: &str = "/repo";
    const HOUR: Duration = Duration::from_hours(1);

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

    fn link(number: u32, session: &str, event: LinkEvent, hour: u64) -> SessionLink {
        SessionLink {
            task: TaskKey::Number(TaskId(number)),
            session: SessionId(session.to_owned()),
            event,
            at: at(hour),
            ..SessionLink::sample()
        }
    }

    fn running(link: SessionLink, pid: u32) -> SessionLink {
        SessionLink {
            running: Some(Running::Terminal { pid }),
            ..link
        }
    }

    fn resolved(task: &Task, links: &[SessionLink]) -> Resolution {
        resolved_with(task, links, &[])
    }

    fn resolved_with(task: &Task, links: &[SessionLink], sessions: &[Session]) -> Resolution {
        let machine = Machine::new("me-mbp");
        let checkouts = [PathBuf::from(ROOT), PathBuf::from("/wt/14")];
        resolve(
            task,
            &Local {
                machine: Some(&machine),
                checkouts: &checkouts,
                links,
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

    /// A session whose process is gone with the lock still held: what `/exit`, a closed
    /// terminal, a quit iTerm and a reboot all leave.
    fn ended_while_holding() -> Resolution {
        resolved(&mine(14), &[link(14, "s1", LinkEvent::Claim, 90)])
    }

    #[test]
    fn a_job_opened_here_for_a_free_task_is_attached_again() {
        let opened = SessionLink {
            running: Some(Running::Background {
                job: SessionId("bf7a0cc4".to_owned()).job(),
            }),
            ..link(14, "bf7a0cc4-1d2e", LinkEvent::Open, 95)
        };
        assert_eq!(
            resolved(&task(14, TaskState::Todo), &[opened]),
            Resolution {
                mark: None,
                target: Some(SessionTarget::Attach {
                    job: SessionId("bf7a0cc4".to_owned()).job()
                }),
            }
        );
    }

    #[test]
    fn a_job_opened_here_never_holds_a_lock() {
        let links = [link(14, "s1", LinkEvent::Open, 95)];
        assert_eq!(
            resolved(&locked(14, "teammate", at(90)), &links).mark,
            Some(Mark::Held(Holder {
                agent: "teammate".to_owned(),
                since: at(90),
            }))
        );
    }

    #[test]
    fn a_gone_process_holding_the_lock_is_interrupted_however_it_ended() {
        assert_eq!(
            ended_while_holding(),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_reboot_is_interrupted_and_resumes() {
        let links = [
            link(14, "s1", LinkEvent::Claim, 80),
            link(15, "s2", LinkEvent::Claim, 85),
        ];
        assert_eq!(
            resolved(&mine(14), &links),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
        assert_eq!(resolved(&mine(15), &links).target, Some(resume("s2")));
    }

    #[test]
    fn exit_after_the_round_ended_resumes_without_a_mark() {
        let links = [
            link(14, "s1", LinkEvent::Claim, 80),
            link(14, "s1", LinkEvent::Release, 81),
        ];
        assert_eq!(
            resolved(&task(14, TaskState::ToTest), &links),
            Resolution {
                mark: None,
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_session_running_in_a_tab_is_focused() {
        let links = [running(link(14, "s1", LinkEvent::Claim, 90), 42)];
        assert_eq!(
            resolved(&mine(14), &links),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 42 }),
            }
        );
    }

    #[test]
    fn a_running_lock_holder_is_focused_over_a_newer_ended_link() {
        let links = [
            running(link(14, "s1", LinkEvent::Claim, 90), 42),
            link(14, "s2", LinkEvent::Open, 95),
        ];
        assert_eq!(
            resolved(&mine(14), &links),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 42 }),
            }
        );
    }

    #[test]
    fn a_background_session_is_attached_by_its_job_id() {
        let links = [SessionLink {
            running: Some(Running::Background {
                job: SessionId("110c2922".to_owned()).job(),
            }),
            ..link(14, "110c2922-255f-49cb", LinkEvent::Claim, 90)
        }];
        assert_eq!(
            resolved(&mine(14), &links).target,
            Some(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job()
            })
        );
    }

    #[test]
    fn clear_hands_the_task_to_the_new_session() {
        let links = [
            link(14, "before-clear", LinkEvent::Claim, 80),
            running(link(14, "after-clear", LinkEvent::Clear, 81), 42),
        ];
        assert_eq!(
            resolved(&mine(14), &links),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 42 }),
            }
        );
    }

    #[test]
    fn a_killed_autopilot_leaves_its_undelivered_tasks_interrupted_on_the_parent() {
        let worker = |number: u32, event, hour| SessionLink {
            agent: Some(AgentId(format!("agent-{number}"))),
            ..link(number, "parent", event, hour)
        };
        let links = [
            worker(21, LinkEvent::Claim, 80),
            worker(22, LinkEvent::Claim, 80),
            worker(22, LinkEvent::Release, 82),
        ];
        assert_eq!(
            resolved(&mine(21), &links),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("parent")),
            }
        );
        assert_eq!(
            resolved(&task(22, TaskState::ToTest), &links),
            Resolution {
                mark: None,
                target: Some(resume("parent")),
            }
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
    fn a_take_over_resumes_the_new_session() {
        let mut links = vec![link(14, "mine-before", LinkEvent::Release, 50)];
        let taken = task(14, TaskState::Todo);
        assert_eq!(resolved(&taken, &links).target, Some(resume("mine-before")));
        let elsewhere = locked(14, "alice-mbp:/repo", at(60));
        assert_eq!(resolved(&elsewhere, &links).target, Some(start_here()));

        links.push(running(link(14, "taken-over", LinkEvent::Claim, 95), 7));
        let mine_now = locked(14, "me-mbp:/repo", at(95));
        assert_eq!(
            resolved(&mine_now, &links).target,
            Some(SessionTarget::Focus { pid: 7 })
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
            include_str!("session_link.rs"),
            include_str!("../sources/links.rs"),
            include_str!("../../../scripts/board-hook"),
        ] {
            assert!(!source.contains(word));
        }
    }

    /// The claim `github-board list --owners` prints for a task this machine locked before the
    /// hook was installed: no link.
    fn claimed_by(agent: &str, hours_ago: u64) -> Task {
        locked(14, agent, at(100 - hours_ago))
    }

    #[test]
    fn a_claim_of_this_machine_without_link_is_interrupted_and_opens_no_new_session() {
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
                resolved_with(&claimed_by("me-mbp:/wt/14", 1), &[], &[there]),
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
            resolved_with(&claimed, &[], &[elsewhere, there]),
            Resolution {
                mark: Some(Mark::Working),
                target: Some(SessionTarget::Focus { pid: 9 }),
            }
        );
    }

    #[test]
    fn a_claim_without_link_in_the_main_checkout_is_interrupted_whatever_runs_there() {
        let unrelated = Session {
            id: SessionId("other".to_owned()),
            pid: 9,
            ..Session::sample()
        };
        assert_eq!(
            resolved_with(&claimed_by("me-mbp:/repo", 1), &[], &[unrelated]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(SessionTarget::Unknown),
            }
        );
    }

    #[test]
    fn a_dead_linked_session_with_another_running_at_the_claim_is_interrupted() {
        let there = Session {
            id: SessionId("other".to_owned()),
            pid: 9,
            ..Session::sample()
        };
        let links = [link(14, "s1", LinkEvent::Claim, 90)];
        assert_eq!(
            resolved_with(&mine(14), &links, &[there]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_dead_linked_session_with_another_running_in_the_claimed_worktree_resumes_its_own() {
        let there = Session {
            id: SessionId("other".to_owned()),
            pid: 9,
            cwd: PathBuf::from("/wt/14"),
            ..Session::sample()
        };
        let links = [link(14, "s1", LinkEvent::Claim, 99)];
        assert_eq!(
            resolved_with(&claimed_by("me-mbp:/wt/14", 1), &links, &[there]),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_linked_session_asking_blocked_or_idle_shows_it_and_is_attached() {
        let job = SessionId("f3da2455".to_owned()).job();
        let links = [SessionLink {
            running: Some(Running::Background { job: job.clone() }),
            ..link(14, "f3da2455-d5fa", LinkEvent::Claim, 90)
        }];
        for (status, mark) in [
            (SessionStatus::Blocked, Mark::Blocked),
            (SessionStatus::Question, Mark::Asking),
            (SessionStatus::Idle, Mark::Interrupted),
            (SessionStatus::Running, Mark::Working),
        ] {
            let waiting = Session {
                id: SessionId("f3da2455-d5fa".to_owned()),
                status,
                job: Some(job.clone()),
                ..Session::sample()
            };
            assert_eq!(
                resolved_with(&mine(14), &links, &[waiting]),
                Resolution {
                    mark: Some(mark),
                    target: Some(SessionTarget::Attach { job: job.clone() }),
                }
            );
        }
    }

    #[test]
    fn an_autopilot_worker_lock_shows_its_parent_session() {
        let links = [SessionLink {
            agent: Some(AgentId("agent-21".to_owned())),
            ..running(link(14, "parent", LinkEvent::Claim, 90), 42)
        }];
        let worker = Session {
            id: SessionId("agent-21".to_owned()),
            status: SessionStatus::Running,
            parent: Some(SessionId("parent".to_owned())),
            ..Session::sample()
        };
        let parent = Session {
            id: SessionId("parent".to_owned()),
            status: SessionStatus::Question,
            ..Session::sample()
        };
        assert_eq!(
            resolved_with(&mine(14), &links, &[worker, parent]).mark,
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
        let links = [running(link(14, "s1", LinkEvent::Claim, 90), 42)];
        assert_eq!(resolved(&claimed, &links).mark, Some(Mark::Working));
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
