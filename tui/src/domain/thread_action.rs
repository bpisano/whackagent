use super::{
    HistoryEntry, HistorySource, Project, Session, SessionStatus, TaskState, ThreadEvents,
};

/// What a thread of the inbox waits on the user for, most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadAction {
    /// It asks a question.
    Question,
    /// It is blocked.
    Blocked,
    /// It was told a pull request it closed wasn't merged, and wasn't opened since.
    Held,
    /// It left a task to close.
    ToClose,
    /// It left a task to test.
    ToTest,
    /// It left a task ready to code.
    Todo,
}

impl ThreadAction {
    /// The most urgent action the thread of `session` in `project`, ranked `status` with its
    /// agents, told `events`, waits on: its question or blocker, else a held pull request it wasn't
    /// opened on since, else, at rest, a task its own session moved to todo, to test or to close
    /// and still there, whatever the day. A thread only showing such a task waits on nothing.
    #[must_use]
    pub fn of(
        project: &Project,
        session: &Session,
        status: SessionStatus,
        events: &ThreadEvents,
    ) -> Option<Self> {
        match status {
            SessionStatus::Question => Some(Self::Question),
            SessionStatus::Blocked => Some(Self::Blocked),
            _ if events.unseen(&session.id) => Some(Self::Held),
            SessionStatus::Running => None,
            SessionStatus::Idle => HistoryEntry::history(project, session, events)
                .into_iter()
                .find(|entry| {
                    !entry.tasks.is_empty()
                        && matches!(entry.source, HistorySource::Session(own) if own.id == session.id)
                })?
                .tasks
                .into_iter()
                .filter_map(|touched| {
                    let to = touched.change?.to;
                    (touched.task.state == to).then_some(to)
                })
                .filter_map(Self::left)
                .min(),
        }
    }

    /// The action a task left in `state` waits on, none for a state that needs no one.
    const fn left(state: TaskState) -> Option<Self> {
        match state {
            TaskState::ToClose => Some(Self::ToClose),
            TaskState::ToTest => Some(Self::ToTest),
            TaskState::Todo => Some(Self::Todo),
            TaskState::Draft
            | TaskState::Grilling
            | TaskState::Coding
            | TaskState::Done
            | TaskState::Canceled => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::domain::{
        HeldPr, LinkEvent, SessionId, SessionLink, StateChange, Task, TaskId, TaskKey,
    };

    fn key(number: u32) -> TaskKey {
        TaskKey::Number(TaskId(number))
    }

    /// Session `by` moved task `number` from `from` to `to`, `minutes` in.
    fn moved(number: u32, by: &str, from: TaskState, to: TaskState, minutes: u64) -> SessionLink {
        SessionLink {
            task: key(number),
            session: SessionId(by.to_owned()),
            event: LinkEvent::State,
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            at: UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        }
    }

    /// Session `by` only looked at task `number`.
    fn shown(number: u32, by: &str) -> SessionLink {
        SessionLink {
            task: key(number),
            session: SessionId(by.to_owned()),
            event: LinkEvent::Claim,
            change: None,
            ..SessionLink::sample()
        }
    }

    fn session(id: &str) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            ..Session::sample()
        }
    }

    /// A project of `tasks`, linked by `links`, with sessions `s` and `other`.
    fn project(tasks: &[(u32, TaskState)], links: Vec<SessionLink>) -> Project {
        let mut project = Project::new("/repo");
        project.tasks = tasks
            .iter()
            .map(|(number, state)| Task::new(key(*number), "Add inbox", *state))
            .collect();
        project.links = links;
        project.sessions = vec![session("s"), session("other")];
        project
    }

    fn action(project: &Project, status: SessionStatus) -> Option<ThreadAction> {
        ThreadAction::of(project, &session("s"), status, &ThreadEvents::new())
    }

    /// Thread `s` told that pull request 140 of task 1 wasn't merged.
    fn held() -> ThreadEvents {
        let mut events = ThreadEvents::new();
        events.add(
            SessionId("s".to_owned()),
            HeldPr {
                pr: 140,
                task: key(1),
                reason: "2 checks en échec".to_owned(),
            },
            UNIX_EPOCH,
        );
        events
    }

    #[test]
    fn a_question_or_a_blocker_waits_on_the_user() {
        let project = project(&[], Vec::new());
        assert_eq!(
            action(&project, SessionStatus::Question),
            Some(ThreadAction::Question)
        );
        assert_eq!(
            action(&project, SessionStatus::Blocked),
            Some(ThreadAction::Blocked)
        );
    }

    #[test]
    fn a_task_its_session_left_to_test_waits_on_the_user() {
        let project = project(
            &[(1, TaskState::ToTest)],
            vec![moved(1, "s", TaskState::Coding, TaskState::ToTest, 1)],
        );
        assert_eq!(
            action(&project, SessionStatus::Idle),
            Some(ThreadAction::ToTest)
        );
    }

    #[test]
    fn a_grilled_task_waits_until_it_moves_on() {
        let grilled = vec![moved(1, "s", TaskState::Grilling, TaskState::Todo, 1)];
        let todo = project(&[(1, TaskState::Todo)], grilled.clone());
        assert_eq!(action(&todo, SessionStatus::Idle), Some(ThreadAction::Todo));
        let coding = project(&[(1, TaskState::Coding)], grilled);
        assert_eq!(action(&coding, SessionStatus::Idle), None);
    }

    #[test]
    fn a_task_moved_by_another_session_waits_on_nothing() {
        let project = project(
            &[(1, TaskState::ToTest)],
            vec![
                shown(1, "s"),
                moved(1, "other", TaskState::Coding, TaskState::ToTest, 1),
            ],
        );
        assert_eq!(action(&project, SessionStatus::Idle), None);
    }

    #[test]
    fn the_most_urgent_task_wins() {
        let project = project(
            &[
                (1, TaskState::Todo),
                (2, TaskState::ToTest),
                (3, TaskState::ToClose),
            ],
            vec![
                moved(1, "s", TaskState::Grilling, TaskState::Todo, 1),
                moved(2, "s", TaskState::Coding, TaskState::ToTest, 2),
                moved(3, "s", TaskState::ToTest, TaskState::ToClose, 3),
            ],
        );
        assert_eq!(
            action(&project, SessionStatus::Idle),
            Some(ThreadAction::ToClose)
        );
    }

    #[test]
    fn a_held_pull_request_waits_on_the_user_until_opened() {
        let project = project(&[(1, TaskState::ToClose)], vec![shown(1, "s")]);
        let mut events = held();
        for status in [SessionStatus::Idle, SessionStatus::Running] {
            assert_eq!(
                ThreadAction::of(&project, &session("s"), status, &events),
                Some(ThreadAction::Held)
            );
        }
        assert_eq!(
            ThreadAction::of(&project, &session("other"), SessionStatus::Idle, &events),
            None
        );
        events.see(&SessionId("s".to_owned()));
        assert_eq!(
            ThreadAction::of(&project, &session("s"), SessionStatus::Idle, &events),
            None
        );
    }

    #[test]
    fn a_question_comes_before_a_held_pull_request() {
        let project = project(&[], Vec::new());
        assert_eq!(
            ThreadAction::of(&project, &session("s"), SessionStatus::Question, &held()),
            Some(ThreadAction::Question)
        );
    }

    #[test]
    fn a_merged_task_or_a_running_thread_waits_on_nothing() {
        let left = vec![moved(1, "s", TaskState::Coding, TaskState::ToTest, 1)];
        let merged = project(&[(1, TaskState::Done)], left.clone());
        assert_eq!(action(&merged, SessionStatus::Idle), None);
        let running = project(&[(1, TaskState::ToTest)], left);
        assert_eq!(action(&running, SessionStatus::Running), None);
    }
}
