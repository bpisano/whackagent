use std::{fmt, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{Project, RECENTS_KEPT, SessionId, TaskKey, command_name};

/// The `/wa-close` command by its name: its thread hears about a pull request it landed and
/// the merge pass held.
pub const CLOSE: &str = "wa-close";

/// A pull request the merge pass couldn't merge, its task known from its branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldPr {
    /// The pull request.
    pub pr: u32,
    /// Its task.
    pub task: TaskKey,
    /// Why `gh` refused it: red checks, a base it can't reach.
    pub reason: String,
}

impl HeldPr {
    /// The thread that hears about it in `project`: the session whose latest link to its task
    /// is the newest among the `/wa-close` runs, none when no `/wa-close` touched it.
    #[must_use]
    pub fn thread_in<'a>(&self, project: &'a Project) -> Option<&'a SessionId> {
        project
            .links
            .iter()
            .filter(|link| link.task == self.task)
            .filter(|link| {
                project.sessions.iter().any(|session| {
                    session.id == link.session
                        && session.parent.is_none()
                        && session.command.as_deref().map(command_name) == Some(CLOSE)
                })
            })
            .max_by_key(|link| link.at)
            .map(|link| &link.session)
    }
}

impl fmt::Display for HeldPr {
    /// `PR #140 non mergée : 2 checks en échec`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PR #{} non mergée : {}", self.pr, self.reason)
    }
}

/// What a failed step tells the user: a held pull request a thread may tell, or a part of the
/// global notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepNote {
    /// A pull request held: the thread that closed its task tells it, else the notice.
    Held(HeldPr),
    /// A part of the notice, in the user's words.
    Notice(String),
}

/// A held pull request a thread tells, until the user opens it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadEvent {
    /// The thread's session.
    pub thread: SessionId,
    /// What happened.
    pub held: HeldPr,
    /// When.
    pub at: SystemTime,
    seen: bool,
}

/// What happened to threads outside their sessions, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ThreadEvents(Vec<ThreadEvent>);

impl ThreadEvents {
    /// None yet.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Tells `held` to the thread of `thread`, at `at`, unseen. What was told longer ago than a
    /// thread stays under `Récents` is dropped, even when its thread still shows: rare, and it
    /// keeps the file bounded.
    pub fn add(&mut self, thread: SessionId, held: HeldPr, at: SystemTime) {
        self.0
            .retain(|event| !at.duration_since(event.at).is_ok_and(|age| age > RECENTS_KEPT));
        self.0.push(ThreadEvent {
            thread,
            held,
            at,
            seen: false,
        });
    }

    /// What the thread of `thread` was told.
    pub fn of(&self, thread: &SessionId) -> impl Iterator<Item = &ThreadEvent> + use<'_> {
        let thread = thread.clone();
        self.0.iter().filter(move |event| event.thread == thread)
    }

    /// Whether the thread of `thread` was told something the user hasn't opened it on yet.
    #[must_use]
    pub fn unseen(&self, thread: &SessionId) -> bool {
        self.of(thread).any(|event| !event.seen)
    }

    /// Marks what the thread of `thread` was told as seen. Whether anything changed.
    pub fn see(&mut self, thread: &SessionId) -> bool {
        let mut changed = false;
        for event in self.0.iter_mut().filter(|event| event.thread == *thread) {
            changed |= !event.seen;
            event.seen = true;
        }
        changed
    }

    /// Whether no thread was told anything.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::domain::{LinkEvent, Session, SessionLink, TaskId};

    fn held() -> HeldPr {
        HeldPr {
            pr: 140,
            task: TaskKey::Number(TaskId(131)),
            reason: "checks en échec".to_owned(),
        }
    }

    fn id(name: &str) -> SessionId {
        SessionId(name.to_owned())
    }

    /// `/repo` where each of `sessions`, named and running its command, touched #131 at its
    /// minute.
    fn project(sessions: &[(&str, &str, u64)]) -> Project {
        let mut project = Project::new("/repo");
        for &(name, command, minute) in sessions {
            project.sessions.push(Session {
                id: id(name),
                command: Some(command.to_owned()),
                ..Session::sample()
            });
            project.links.push(SessionLink {
                task: TaskKey::Number(TaskId(131)),
                session: id(name),
                event: LinkEvent::State,
                at: UNIX_EPOCH + Duration::from_mins(minute),
                ..SessionLink::sample()
            });
        }
        project
    }

    #[test]
    fn says_why_it_was_held() {
        assert_eq!(held().to_string(), "PR #140 non mergée : checks en échec");
    }

    #[test]
    fn the_newest_close_that_touched_its_task_hears_it() {
        let project = project(&[
            ("old", "/wa-close", 1),
            ("new", "/whackagent:wa-close", 2),
            ("code", "/wa-code", 3),
        ]);
        assert_eq!(held().thread_in(&project), Some(&id("new")));
    }

    #[test]
    fn no_close_on_its_task_means_no_thread() {
        let project = project(&[("code", "/wa-code", 1)]);
        assert_eq!(held().thread_in(&project), None);
    }

    #[test]
    fn a_thread_stays_unseen_until_opened() {
        let mut events = ThreadEvents::new();
        events.add(id("t"), held(), UNIX_EPOCH);
        assert!(events.unseen(&id("t")));
        assert!(!events.unseen(&id("other")));
        assert!(events.see(&id("t")));
        assert!(!events.unseen(&id("t")));
        assert!(!events.see(&id("t")));
        assert_eq!(events.of(&id("t")).count(), 1);
    }

    #[test]
    fn what_was_told_before_recents_is_dropped() {
        let mut events = ThreadEvents::new();
        events.add(id("old"), held(), UNIX_EPOCH);
        events.add(id("recent"), held(), UNIX_EPOCH + Duration::from_hours(2 * 24));
        events.add(id("new"), held(), UNIX_EPOCH + RECENTS_KEPT + Duration::from_hours(1));
        assert_eq!(events.of(&id("old")).count(), 0);
        assert_eq!(events.of(&id("recent")).count(), 1);
        assert_eq!(events.of(&id("new")).count(), 1);
    }
}
