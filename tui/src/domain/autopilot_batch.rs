use std::{
    cmp::Reverse,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{AgentId, Project, Session, SessionLink, Task, TaskState};

/// Where a task of an autopilot's batch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchTaskState {
    /// Its implementer holds the lock.
    Coding,
    /// Its implementer handed it over to test or to close.
    Delivered,
    /// Its implementer gave the lock back without delivering it.
    Blocked,
}

/// One task of an autopilot's batch, with the agents of the autopilot that took its lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchTask<'a> {
    /// The task.
    pub task: &'a Task,
    /// Where it stands.
    pub state: BatchTaskState,
    /// The autopilot's agents its links name.
    pub agents: Vec<AgentId>,
}

impl<'a> BatchTask<'a> {
    /// The tasks of `autopilot`'s current batch, by key: the last ones its agents took the lock
    /// of since the batch started, as many as its batch counts. Empty when it runs no autopilot.
    #[must_use]
    pub fn batch(project: &'a Project, autopilot: &Session) -> Vec<Self> {
        let Some(progress) = autopilot.autopilot else {
            return Vec::new();
        };
        let since = whole_seconds(progress.since);
        let mut links: Vec<&SessionLink> = project
            .links
            .iter()
            .filter(|link| {
                link.session == autopilot.id
                    && link.agent.is_some()
                    && whole_seconds(link.at) >= since
            })
            .collect();
        links.sort_by_key(|link| Reverse(link.at));
        let mut batch: Vec<Self> = Vec::new();
        for &link in &links {
            if let Some(known) = batch.iter_mut().find(|known| known.task.key == link.task) {
                known.add_agent(link);
                continue;
            }
            if batch.len() == progress.total {
                continue;
            }
            let Some(task) = project.tasks.iter().find(|task| task.key == link.task) else {
                continue;
            };
            let latest_lock = links
                .iter()
                .find(|lock| lock.task == link.task && lock.event.is_lock());
            let mut added = Self {
                task,
                state: state_of(task, latest_lock.copied()),
                agents: Vec::new(),
            };
            added.add_agent(link);
            batch.push(added);
        }
        batch.sort_by(|left, right| left.task.key.cmp(&right.task.key));
        batch
    }

    /// The tasks of `batch` delivered so far, none while no task of it is known.
    #[must_use]
    pub fn delivered(batch: &[Self]) -> Option<usize> {
        (!batch.is_empty()).then(|| {
            batch
                .iter()
                .filter(|task| task.state == BatchTaskState::Delivered)
                .count()
        })
    }

    fn add_agent(&mut self, link: &SessionLink) {
        if let Some(agent) = &link.agent
            && !self.agents.contains(agent)
        {
            self.agents.push(agent.clone());
        }
    }
}

/// Seconds since the epoch: links keep whole seconds, a claim in the second its agent started
/// still counts.
fn whole_seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Delivered once to test or further, else coding while `latest_lock`, the task's newest link
/// that touched its lock, holds it, else blocked.
fn state_of(task: &Task, latest_lock: Option<&SessionLink>) -> BatchTaskState {
    match task.state {
        TaskState::ToTest | TaskState::ToClose | TaskState::Done => BatchTaskState::Delivered,
        _ if latest_lock.is_some_and(|link| link.event.holds()) => BatchTaskState::Coding,
        _ => BatchTaskState::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::domain::{AutopilotProgress, LinkEvent, SessionId, TaskId, TaskKey};

    fn link(task: u32, agent: &str, event: LinkEvent, minutes: u64) -> SessionLink {
        SessionLink {
            task: TaskKey::Number(TaskId(task)),
            agent: Some(AgentId(agent.to_owned())),
            event,
            at: SystemTime::UNIX_EPOCH + Duration::from_mins(minutes),
            ..SessionLink::sample()
        }
    }

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), "Add agents panel", state)
    }

    fn autopilot(total: usize) -> Session {
        Session {
            autopilot: Some(AutopilotProgress {
                done: 0,
                total,
                since: SystemTime::UNIX_EPOCH,
            }),
            ..Session::sample()
        }
    }

    fn states(project: &Project, total: usize) -> Vec<(u32, BatchTaskState)> {
        BatchTask::batch(project, &autopilot(total))
            .iter()
            .filter_map(|task| Some((task.task.id()?.0, task.state)))
            .collect()
    }

    fn project() -> Project {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            task(12, TaskState::Coding),
            task(13, TaskState::ToTest),
            task(14, TaskState::Todo),
        ];
        project.links = vec![
            link(14, "a14", LinkEvent::Claim, 1),
            link(13, "a13", LinkEvent::Claim, 2),
            link(12, "a12", LinkEvent::Claim, 3),
            link(13, "a13", LinkEvent::Release, 4),
            link(14, "a14", LinkEvent::Release, 5),
        ];
        project
    }

    #[test]
    fn each_task_shows_coding_delivered_or_blocked() {
        assert_eq!(
            states(&project(), 3),
            vec![
                (12, BatchTaskState::Coding),
                (13, BatchTaskState::Delivered),
                (14, BatchTaskState::Blocked),
            ]
        );
    }

    #[test]
    fn a_task_released_while_still_coding_is_blocked() {
        let mut project = project();
        project.links.push(link(12, "a12", LinkEvent::Release, 6));
        assert_eq!(states(&project, 3)[0], (12, BatchTaskState::Blocked));
    }

    #[test]
    fn tasks_of_an_earlier_batch_are_left_out() {
        let mut project = project();
        project.tasks.push(task(9, TaskState::ToTest));
        project.links.insert(0, link(9, "a9", LinkEvent::Claim, 0));
        assert_eq!(states(&project, 3).len(), 3);
        assert_eq!(states(&project, 4)[0], (9, BatchTaskState::Delivered));
    }

    #[test]
    fn links_from_before_the_batch_started_are_left_out() {
        let mut project = project();
        project.tasks.push(task(9, TaskState::ToTest));
        project.links.insert(0, link(9, "a9", LinkEvent::Claim, 0));
        let mut session = autopilot(4);
        session.autopilot = session.autopilot.map(|progress| AutopilotProgress {
            since: SystemTime::UNIX_EPOCH + Duration::from_mins(1),
            ..progress
        });
        assert_eq!(BatchTask::batch(&project, &session).len(), 3);
    }

    #[test]
    fn a_claim_in_the_second_the_batch_started_counts() {
        let mut project = project();
        project.links[0].at = SystemTime::UNIX_EPOCH + Duration::from_secs(60);
        let mut session = autopilot(3);
        session.autopilot = session.autopilot.map(|progress| AutopilotProgress {
            since: SystemTime::UNIX_EPOCH + Duration::from_millis(60_400),
            ..progress
        });
        assert_eq!(BatchTask::batch(&project, &session).len(), 3);
    }

    #[test]
    fn the_delivered_count_waits_for_a_known_task() {
        let project = project();
        assert_eq!(
            BatchTask::delivered(&BatchTask::batch(&project, &autopilot(3))),
            Some(1)
        );
        assert_eq!(BatchTask::delivered(&[]), None);
    }

    #[test]
    fn links_of_another_session_or_without_agent_are_left_out() {
        let mut project = project();
        project.tasks.push(task(20, TaskState::Coding));
        project.links.push(SessionLink {
            session: SessionId("other".to_owned()),
            ..link(20, "b20", LinkEvent::Claim, 6)
        });
        project.links.push(SessionLink {
            agent: None,
            ..link(20, "a20", LinkEvent::Claim, 7)
        });
        assert_eq!(states(&project, 4).len(), 3);
    }

    #[test]
    fn a_task_keeps_every_agent_its_links_name() {
        let mut project = project();
        project.links.push(link(12, "verify", LinkEvent::Open, 6));
        let batch = BatchTask::batch(&project, &autopilot(3));
        assert_eq!(batch[0].state, BatchTaskState::Coding);
        assert_eq!(
            batch[0].agents,
            vec![AgentId("verify".to_owned()), AgentId("a12".to_owned())]
        );
    }

    #[test]
    fn a_session_without_autopilot_has_no_batch() {
        assert_eq!(BatchTask::batch(&project(), &Session::sample()), Vec::new());
    }
}
