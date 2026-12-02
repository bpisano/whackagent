use std::{
    cmp::Reverse,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};

use super::{Holder, Running, SessionId, SessionLink, Task, TaskKey, TaskState};

/// A lock someone else took longer ago than this is an orphan: the board's default
/// `WA_STALE_AFTER_HOURS`.
const STALE_AFTER: Duration = Duration::from_hours(24);

/// Where ↵ on a task takes the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionTarget {
    /// Its session runs in a terminal tab here: bring the tab to the front.
    Focus {
        /// The session's Claude process.
        pid: u32,
    },
    /// Its session runs in the background here: `claude attach <job>`.
    Attach {
        /// The id `claude --bg` printed.
        job: String,
    },
    /// Its session ended here: `claude --resume <session>` in `cwd`.
    Resume {
        /// The session.
        session: SessionId,
        /// Where it ran.
        cwd: PathBuf,
    },
    /// No session here: a new one running the command of the task's state.
    Start {
        /// `/wa-code #14`.
        command: String,
        /// The project's main checkout.
        cwd: PathBuf,
    },
}

impl SessionTarget {
    /// Whether the TUI hands the terminal over until it ends: everything but a focused tab.
    #[must_use]
    pub const fn takes_terminal(&self) -> bool {
        match self {
            Self::Focus { .. } => false,
            Self::Attach { .. } | Self::Resume { .. } | Self::Start { .. } => true,
        }
    }
}

/// What a task's row shows beside its state, computed on each sync, never written anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// Its session here ended, the lock is still held.
    Interrupted,
    /// Someone else holds the lock.
    Held(Holder),
    /// Someone else took the lock long ago: it can be released.
    Orphan(Holder),
    /// Its worktree has work not pushed.
    Unpushed,
}

/// Who holds a task's lock, as this machine sees it.
#[derive(Clone, Copy)]
enum Hold<'a> {
    Free,
    /// A session here, by its latest link for the lock's step.
    Here(&'a SessionLink),
    Elsewhere(&'a Holder),
}

/// The mark of `task` in the project checked out at `root`, and where ↵ takes the user, from
/// the sessions `links` of this machine, at `now`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// What its row shows beside its state.
    pub mark: Option<Mark>,
    /// Where ↵ goes, none for a closed task nobody worked on here.
    pub target: Option<SessionTarget>,
}

/// Resolves `task` from the `links` of its project, checked out at `root`, at `now`.
///
/// Several sessions → the latest. An autopilot worker's link names its parent session.
#[must_use]
pub fn resolve(task: &Task, links: &[SessionLink], root: &Path, now: SystemTime) -> Resolution {
    let latest = links_of(&task.key, links).max_by_key(|link| link.at);
    let hold = hold(task, links);
    let mark = match hold {
        Hold::Elsewhere(holder) if is_stale(holder, now) => Some(Mark::Orphan(holder.clone())),
        Hold::Elsewhere(holder) => Some(Mark::Held(holder.clone())),
        Hold::Here(link) if link.running.is_none() => Some(Mark::Interrupted),
        Hold::Free | Hold::Here(_) => task.unpushed.then_some(Mark::Unpushed),
    };
    let target = match (hold, latest) {
        (Hold::Free | Hold::Here(_), Some(link)) => Some(target_of(link)),
        (Hold::Elsewhere(_), _) | (_, None) => start(task, root),
    };
    Resolution { mark, target }
}

/// Sessions of this machine that worked on `key`, newest first, each once.
#[must_use]
pub fn history<'a>(key: &TaskKey, links: &'a [SessionLink]) -> Vec<&'a SessionLink> {
    let mut sessions: Vec<&SessionLink> = Vec::new();
    for link in links_of(key, links) {
        match sessions
            .iter_mut()
            .find(|kept| kept.session == link.session)
        {
            Some(kept) if kept.at < link.at => *kept = link,
            Some(_) => {}
            None => sessions.push(link),
        }
    }
    sessions.sort_by_key(|link| Reverse(link.at));
    sessions
}

fn links_of<'a, 'k>(
    key: &'k TaskKey,
    links: &'a [SessionLink],
) -> impl Iterator<Item = &'a SessionLink> + Clone + use<'a, 'k> {
    links.iter().filter(move |link| link.task == *key)
}

/// The lock is held here when the latest link of its step here still holds it.
fn hold<'a>(task: &'a Task, links: &'a [SessionLink]) -> Hold<'a> {
    let Some(lock) = &task.lock else {
        return Hold::Free;
    };
    links_of(&task.key, links)
        .filter(|link| link.phase == lock.phase)
        .max_by_key(|link| link.at)
        .filter(|link| link.event.holds())
        .map_or(Hold::Elsewhere(&lock.holder), Hold::Here)
}

fn is_stale(holder: &Holder, now: SystemTime) -> bool {
    now.duration_since(holder.since)
        .is_ok_and(|age| age > STALE_AFTER)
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

/// A new session running the skill of the task's state, none once it is closed.
fn start(task: &Task, root: &Path) -> Option<SessionTarget> {
    let skill = match task.state {
        TaskState::Draft | TaskState::Grilling => "/wa-task",
        TaskState::Todo | TaskState::Coding => "/wa-code",
        TaskState::ToTest => "/wa-feedback",
        TaskState::ToClose => "/wa-close",
        TaskState::Done | TaskState::Canceled => return None,
    };
    let task = match &task.key {
        TaskKey::Number(id) => id.to_string(),
        TaskKey::Slug(slug) => slug.clone(),
    };
    Some(SessionTarget::Start {
        command: format!("{skill} {task}"),
        cwd: root.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AgentId, LinkEvent, Lock, LockPhase, TaskId};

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
        resolve(task, links, Path::new(ROOT), now())
    }

    fn resume(session: &str) -> SessionTarget {
        SessionTarget::Resume {
            session: SessionId(session.to_owned()),
            cwd: PathBuf::from("/wt/14"),
        }
    }

    fn start_code(number: u32) -> SessionTarget {
        SessionTarget::Start {
            command: format!("/wa-code #{number}"),
            cwd: PathBuf::from(ROOT),
        }
    }

    /// A session whose process is gone with the lock still held: what `/exit`, a closed
    /// terminal, a quit iTerm and a reboot all leave.
    fn ended_while_holding() -> Resolution {
        resolved(&mine(14), &[link(14, "s1", LinkEvent::Claim, 90)])
    }

    #[test]
    fn exit_with_the_lock_held_is_interrupted_and_resumes() {
        assert_eq!(
            ended_while_holding(),
            Resolution {
                mark: Some(Mark::Interrupted),
                target: Some(resume("s1")),
            }
        );
    }

    #[test]
    fn a_closed_terminal_is_interrupted_and_resumes() {
        assert_eq!(ended_while_holding().mark, Some(Mark::Interrupted));
        assert_eq!(ended_while_holding().target, Some(resume("s1")));
    }

    #[test]
    fn a_quit_iterm_is_interrupted_and_resumes() {
        assert_eq!(ended_while_holding().mark, Some(Mark::Interrupted));
        assert_eq!(ended_while_holding().target, Some(resume("s1")));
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
                mark: None,
                target: Some(SessionTarget::Focus { pid: 42 }),
            }
        );
    }

    #[test]
    fn a_background_session_is_attached_by_its_job_id() {
        let links = [SessionLink {
            running: Some(Running::Background {
                job: "110c2922".to_owned(),
            }),
            ..link(14, "110c2922-255f-49cb", LinkEvent::Claim, 90)
        }];
        assert_eq!(
            resolved(&mine(14), &links).target,
            Some(SessionTarget::Attach {
                job: "110c2922".to_owned()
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
                mark: None,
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
                target: Some(start_code(14)),
            }
        );
    }

    #[test]
    fn a_take_over_lists_the_new_session_in_the_history() {
        let mut links = vec![link(14, "mine-before", LinkEvent::Release, 50)];
        let taken = task(14, TaskState::Todo);
        assert_eq!(resolved(&taken, &links).target, Some(resume("mine-before")));
        let elsewhere = locked(14, "alice-mbp:/repo", at(60));
        assert_eq!(resolved(&elsewhere, &links).target, Some(start_code(14)));

        links.push(running(link(14, "taken-over", LinkEvent::Claim, 95), 7));
        let mine_now = locked(14, "me-mbp:/repo", at(95));
        let sessions: Vec<&str> = history(&mine_now.key, &links)
            .iter()
            .map(|link| link.session.0.as_str())
            .collect();
        assert_eq!(sessions, ["taken-over", "mine-before"]);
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
    fn each_state_starts_its_own_skill() {
        let command = |state| match resolved(&task(9, state), &[]).target {
            Some(SessionTarget::Start { command, .. }) => command,
            other => format!("{other:?}"),
        };
        assert_eq!(command(TaskState::Draft), "/wa-task #9");
        assert_eq!(command(TaskState::Todo), "/wa-code #9");
        assert_eq!(command(TaskState::ToTest), "/wa-feedback #9");
        assert_eq!(command(TaskState::ToClose), "/wa-close #9");
    }

    #[test]
    fn a_closed_task_nobody_worked_on_here_goes_nowhere() {
        assert_eq!(resolved(&task(9, TaskState::Done), &[]).target, None);
    }

    #[test]
    fn the_history_keeps_each_session_once_newest_first() {
        let links = [
            link(14, "s1", LinkEvent::Claim, 10),
            link(14, "s2", LinkEvent::Claim, 20),
            link(14, "s1", LinkEvent::Release, 30),
            link(15, "s3", LinkEvent::Claim, 40),
        ];
        let sessions: Vec<(&str, LinkEvent)> = history(&TaskKey::Number(TaskId(14)), &links)
            .iter()
            .map(|link| (link.session.0.as_str(), link.event))
            .collect();
        assert_eq!(
            sessions,
            [("s1", LinkEvent::Release), ("s2", LinkEvent::Claim)]
        );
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
}
