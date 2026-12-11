use super::{BatchTaskState, Mark, Project, Session, SessionStatus, TaskState, ThreadEvents};

/// How much a thread of the inbox asks of the user, most first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadLevel {
    /// It asks, is blocked, holds a task to test, blocked or interrupted, or was told something
    /// the user hasn't opened it on yet.
    Attention,
    /// It works.
    Running,
    /// Nothing to do on it.
    Idle,
}

impl ThreadLevel {
    /// The level of the thread of `session` in `project`, ranked `status` with its agents, told
    /// `events`.
    #[must_use]
    pub fn of(
        project: &Project,
        session: &Session,
        status: SessionStatus,
        events: &ThreadEvents,
    ) -> Self {
        let waits_on_user = project.thread_tasks(session).iter().any(|(task, batch)| {
            task.state == TaskState::ToTest
                || matches!(
                    batch,
                    Some(BatchTaskState::Delivered | BatchTaskState::Blocked)
                )
                || matches!(task.mark, Some(Mark::Blocked | Mark::Interrupted))
        });
        match status {
            SessionStatus::Question | SessionStatus::Blocked => Self::Attention,
            _ if waits_on_user || events.unseen(&session.id) => Self::Attention,
            SessionStatus::Running => Self::Running,
            SessionStatus::Idle => Self::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{HeldPr, LinkEvent, SessionId, SessionLink, Task, TaskId, TaskKey};

    /// A project whose session `s` created one task in `state`, marked `mark`.
    fn project(state: TaskState, mark: Option<Mark>) -> Project {
        let mut project = Project::new("/repo");
        let key = TaskKey::Number(TaskId(1));
        project.tasks = vec![Task {
            mark,
            ..Task::new(key.clone(), "Add inbox", state)
        }];
        project.links = vec![SessionLink {
            task: key,
            session: SessionId("s".to_owned()),
            event: LinkEvent::Create,
            ..SessionLink::sample()
        }];
        project
    }

    fn session() -> Session {
        Session {
            id: SessionId("s".to_owned()),
            ..Session::sample()
        }
    }

    #[test]
    fn a_question_or_a_blocker_asks_for_attention() {
        let project = project(TaskState::Todo, None);
        for status in [SessionStatus::Question, SessionStatus::Blocked] {
            assert_eq!(
                ThreadLevel::of(&project, &session(), status, &ThreadEvents::new()),
                ThreadLevel::Attention
            );
        }
    }

    #[test]
    fn a_task_to_test_blocked_or_interrupted_asks_for_attention() {
        for project in [
            project(TaskState::ToTest, None),
            project(TaskState::Coding, Some(Mark::Blocked)),
            project(TaskState::Coding, Some(Mark::Interrupted)),
        ] {
            assert_eq!(
                ThreadLevel::of(
                    &project,
                    &session(),
                    SessionStatus::Idle,
                    &ThreadEvents::new()
                ),
                ThreadLevel::Attention
            );
        }
    }

    #[test]
    fn otherwise_it_runs_or_rests() {
        let project = project(TaskState::Coding, Some(Mark::Working));
        assert_eq!(
            ThreadLevel::of(
                &project,
                &session(),
                SessionStatus::Running,
                &ThreadEvents::new()
            ),
            ThreadLevel::Running
        );
        assert_eq!(
            ThreadLevel::of(
                &project,
                &session(),
                SessionStatus::Idle,
                &ThreadEvents::new()
            ),
            ThreadLevel::Idle
        );
    }

    #[test]
    fn a_thread_told_of_a_held_pr_asks_for_attention_until_opened() {
        let project = project(TaskState::Done, None);
        let mut events = ThreadEvents::new();
        events.add(
            session().id,
            HeldPr {
                pr: 140,
                task: TaskKey::Number(TaskId(1)),
                reason: "checks en échec".to_owned(),
            },
            std::time::UNIX_EPOCH,
        );
        assert_eq!(
            ThreadLevel::of(&project, &session(), SessionStatus::Idle, &events),
            ThreadLevel::Attention
        );
        events.see(&session().id);
        assert_eq!(
            ThreadLevel::of(&project, &session(), SessionStatus::Idle, &events),
            ThreadLevel::Idle
        );
    }
}
