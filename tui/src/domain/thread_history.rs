use std::{cmp::Reverse, collections::BTreeMap, time::SystemTime};

use super::{
    HeldPr, PrState, Project, PullRequest, Session, SessionId, SessionLink, StateChange, Task,
    TaskState, ThreadEvents,
};

/// Who did what an entry of a thread's history tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistorySource<'a> {
    /// A session of this machine: its conversation opens.
    Session(&'a Session),
    /// A pull request merged outside Claude, by the board's merge pass or on GitHub: no
    /// conversation.
    PullRequest(&'a PullRequest),
    /// A pull request the merge pass held, which the thread was told about.
    Held(&'a HeldPr),
}

/// A task an entry touched, and where it moved it: none when it left it in its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchedTask<'a> {
    /// The task.
    pub task: &'a Task,
    /// The state it left and the one it took.
    pub change: Option<StateChange>,
}

/// One session, or one merged or held pull request, that touched some of a thread's tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry<'a> {
    /// Who.
    pub source: HistorySource<'a>,
    /// When it last touched them.
    pub at: SystemTime,
    /// The thread's tasks it touched, in the thread's order.
    pub tasks: Vec<TouchedTask<'a>>,
}

impl<'a> HistoryEntry<'a> {
    /// What happened to the tasks of the thread of `session` in `project`, newest first: one
    /// entry per session of this machine its links show touching them, one per pull request of
    /// theirs merged with no session moving its task to done, one per held pull request of
    /// `events` it was told.
    #[must_use]
    pub fn history(project: &'a Project, session: &Session, events: &'a ThreadEvents) -> Vec<Self> {
        let tasks: Vec<&Task> = project
            .thread_tasks(session)
            .into_iter()
            .map(|(task, _)| task)
            .collect();
        let mut by_session: BTreeMap<&SessionId, Vec<&SessionLink>> = BTreeMap::new();
        for link in &project.links {
            if tasks.iter().any(|task| task.key == link.task) {
                by_session.entry(&link.session).or_default().push(link);
            }
        }
        let mut history: Vec<Self> = by_session
            .into_iter()
            .filter_map(|(id, links)| Self::of_session(project, id, &links, &tasks))
            .collect();
        history.extend(Self::merges(project, &tasks));
        history.extend(events.of(&session.id).map(|event| {
            Self {
                source: HistorySource::Held(&event.held),
                at: event.at,
                tasks: project
                    .tasks
                    .iter()
                    .filter(|task| task.key == event.held.task)
                    .map(|task| TouchedTask { task, change: None })
                    .collect(),
            }
        }));
        history.sort_by_key(|entry| Reverse(entry.at));
        history
    }

    /// The entry of the session `id` from its `links` to `tasks`, none when the session is
    /// not known anymore.
    fn of_session(
        project: &'a Project,
        id: &SessionId,
        links: &[&SessionLink],
        tasks: &[&'a Task],
    ) -> Option<Self> {
        let session = project
            .sessions
            .iter()
            .find(|session| session.id == *id && session.parent.is_none())?;
        let at = links.iter().map(|link| link.at).max()?;
        let touched = tasks
            .iter()
            .filter_map(|task| {
                let mut of_task: Vec<&SessionLink> = links
                    .iter()
                    .filter(|link| link.task == task.key)
                    .copied()
                    .collect();
                of_task.sort_by_key(|link| link.at);
                (!of_task.is_empty()).then(|| TouchedTask {
                    task,
                    change: StateChange::across(
                        of_task.iter().filter_map(|link| link.state_change()),
                    ),
                })
            })
            .collect();
        Some(Self {
            source: HistorySource::Session(session),
            at,
            tasks: touched,
        })
    }

    /// One entry per pull request of `tasks` merged with no session of this machine moving its
    /// task to done: each task goes from its last known state, else to close, to done.
    fn merges(project: &'a Project, tasks: &[&'a Task]) -> impl Iterator<Item = Self> {
        let mut merges: BTreeMap<u32, Self> = BTreeMap::new();
        for task in tasks {
            let Some(pr) = task.pr.as_ref().filter(|pr| pr.state == PrState::Merged) else {
                continue;
            };
            let Some(merged_at) = pr.merged_at else {
                continue;
            };
            let changes = || {
                project
                    .links
                    .iter()
                    .filter(|link| link.task == task.key)
                    .filter_map(|link| link.state_change().map(|change| (link.at, change)))
            };
            if changes().any(|(_, change)| change.to == TaskState::Done) {
                continue;
            }
            let from = changes()
                .filter(|(at, _)| *at <= merged_at)
                .max_by_key(|(at, _)| *at)
                .map_or(TaskState::ToClose, |(_, change)| change.to);
            merges
                .entry(pr.number)
                .or_insert_with(|| Self {
                    source: HistorySource::PullRequest(pr),
                    at: merged_at,
                    tasks: Vec::new(),
                })
                .tasks
                .push(TouchedTask {
                    task,
                    change: Some(StateChange {
                        from: Some(from),
                        to: TaskState::Done,
                    }),
                });
        }
        merges.into_values()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::domain::{AgentId, AutopilotProgress, LinkEvent, SessionKind, TaskId, TaskKey};

    static NO_EVENTS: ThreadEvents = ThreadEvents::new();

    fn key(number: u32) -> TaskKey {
        TaskKey::Number(TaskId(number))
    }

    fn at(minutes: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_mins(minutes)
    }

    fn link(number: u32, session: &str, event: LinkEvent, minutes: u64) -> SessionLink {
        SessionLink {
            task: key(number),
            session: SessionId(session.to_owned()),
            event,
            at: at(minutes),
            ..SessionLink::sample()
        }
    }

    fn moved(
        number: u32,
        session: &str,
        from: TaskState,
        to: TaskState,
        minutes: u64,
    ) -> SessionLink {
        SessionLink {
            change: Some(StateChange {
                from: Some(from),
                to,
            }),
            ..link(number, session, LinkEvent::State, minutes)
        }
    }

    fn session(id: &str, kind: SessionKind, command: Option<&str>) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            kind,
            command: command.map(str::to_owned),
            ..Session::sample()
        }
    }

    /// Who an entry is, with the tasks it touched and where it moved them.
    type Summary = (String, Vec<(TaskKey, Option<StateChange>)>);

    /// Who each entry is, with the tasks it touched and where it moved them.
    fn summary(history: &[HistoryEntry]) -> Vec<Summary> {
        history
            .iter()
            .map(|entry| {
                let who = match entry.source {
                    HistorySource::Session(session) => session.id.0.clone(),
                    HistorySource::PullRequest(pr) => format!("PR {}", pr.number),
                    HistorySource::Held(held) => held.to_string(),
                };
                let tasks = entry
                    .tasks
                    .iter()
                    .map(|touched| (touched.task.key.clone(), touched.change))
                    .collect();
                (who, tasks)
            })
            .collect()
    }

    const fn change(from: TaskState, to: TaskState) -> StateChange {
        StateChange {
            from: Some(from),
            to,
        }
    }

    /// #134 grilled, coded, given feedback; its code thread open.
    fn feedback_project() -> Project {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(key(134), "Trim the brief", TaskState::ToTest)];
        project.sessions = vec![
            session("grill", SessionKind::Grill, Some("/wa-task")),
            session("code", SessionKind::Code, Some("/wa-code")),
            session("feedback", SessionKind::Request, Some("/wa-feedback")),
        ];
        project.links = vec![
            moved(134, "grill", TaskState::Draft, TaskState::Grilling, 1),
            moved(134, "grill", TaskState::Grilling, TaskState::Todo, 2),
            link(134, "code", LinkEvent::Claim, 3),
            moved(134, "code", TaskState::Todo, TaskState::Coding, 3),
            moved(134, "code", TaskState::Coding, TaskState::ToTest, 4),
            link(134, "code", LinkEvent::Release, 4),
            link(134, "feedback", LinkEvent::Claim, 5),
            link(134, "feedback", LinkEvent::Release, 6),
        ];
        project
    }

    #[test]
    fn each_session_shows_newest_first_with_where_it_moved_the_task() {
        let project = feedback_project();
        let history = HistoryEntry::history(&project, &project.sessions[1], &NO_EVENTS);
        assert_eq!(
            summary(&history),
            [
                ("feedback".to_owned(), vec![(key(134), None)]),
                (
                    "code".to_owned(),
                    vec![(key(134), Some(change(TaskState::Todo, TaskState::ToTest)))]
                ),
                (
                    "grill".to_owned(),
                    vec![(key(134), Some(change(TaskState::Draft, TaskState::Todo)))]
                ),
            ]
        );
    }

    #[test]
    fn a_feedback_claim_and_its_push_cancel_out() {
        let mut project = feedback_project();
        project.links.truncate(6);
        project.links.extend([
            SessionLink {
                change: Some(change(TaskState::ToTest, TaskState::Coding)),
                ..link(134, "feedback", LinkEvent::Claim, 5)
            },
            moved(134, "feedback", TaskState::Coding, TaskState::ToTest, 6),
        ]);
        let history = HistoryEntry::history(&project, &project.sessions[1], &NO_EVENTS);
        assert_eq!(
            summary(&history)[0],
            ("feedback".to_owned(), vec![(key(134), None)])
        );
    }

    #[test]
    fn a_feedback_edit_with_no_lock_shows_its_task_unmoved() {
        let mut project = feedback_project();
        project.links.truncate(6);
        project
            .links
            .push(link(134, "feedback", LinkEvent::Touch, 5));
        let history = HistoryEntry::history(&project, &project.sessions[1], &NO_EVENTS);
        assert_eq!(
            summary(&history)[0],
            ("feedback".to_owned(), vec![(key(134), None)])
        );
    }

    #[test]
    fn an_autopilot_lists_each_task_it_coded() {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            Task::new(key(12), "Add TUI inbox", TaskState::Coding),
            Task::new(key(13), "Link sessions", TaskState::ToTest),
        ];
        project.sessions = vec![Session {
            autopilot: Some(AutopilotProgress {
                done: 1,
                total: 2,
                since: UNIX_EPOCH,
            }),
            ..session("p", SessionKind::Code, Some("/wa-autopilot"))
        }];
        let worker = |link: SessionLink| SessionLink {
            agent: Some(AgentId(format!("a{}", link.task))),
            ..link
        };
        project.links = vec![
            worker(link(12, "p", LinkEvent::Claim, 1)),
            worker(moved(12, "p", TaskState::Todo, TaskState::Coding, 1)),
            worker(link(13, "p", LinkEvent::Claim, 2)),
            worker(moved(13, "p", TaskState::Todo, TaskState::ToTest, 3)),
        ];
        let history = HistoryEntry::history(&project, &project.sessions[0], &NO_EVENTS);
        assert_eq!(
            summary(&history),
            [(
                "p".to_owned(),
                vec![
                    (key(12), Some(change(TaskState::Todo, TaskState::Coding))),
                    (key(13), Some(change(TaskState::Todo, TaskState::ToTest))),
                ]
            )]
        );
    }

    #[test]
    fn a_created_draft_comes_from_nothing() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(key(139), "Speed up builds", TaskState::Draft)];
        project.sessions = vec![session("ask", SessionKind::Request, None)];
        project.links = vec![link(139, "ask", LinkEvent::Create, 1)];
        let history = HistoryEntry::history(&project, &project.sessions[0], &NO_EVENTS);
        assert_eq!(
            history[0].tasks[0].change,
            Some(StateChange {
                from: None,
                to: TaskState::Draft
            })
        );
    }

    #[test]
    fn a_merge_outside_claude_is_a_pull_request_entry_to_done() {
        let mut project = feedback_project();
        project.tasks[0].pr = Some(PullRequest {
            number: 61,
            state: PrState::Merged,
            url: "https://github.com/acme/app/pull/61".to_owned(),
            merged_at: Some(at(9)),
            head: String::new(),
            base: String::new(),
        });
        project.links.push(moved(
            134,
            "feedback",
            TaskState::ToTest,
            TaskState::ToClose,
            7,
        ));
        let history = HistoryEntry::history(&project, &project.sessions[1], &NO_EVENTS);
        assert_eq!(
            summary(&history)[0],
            (
                "PR 61".to_owned(),
                vec![(key(134), Some(change(TaskState::ToClose, TaskState::Done)))]
            )
        );
        assert_eq!(history[0].at, at(9));
    }

    #[test]
    fn a_merge_a_session_moved_to_done_shows_once() {
        let mut project = feedback_project();
        project.tasks[0].pr = Some(PullRequest {
            number: 61,
            state: PrState::Merged,
            url: String::new(),
            merged_at: Some(at(9)),
            head: String::new(),
            base: String::new(),
        });
        project
            .sessions
            .push(session("close", SessionKind::Request, Some("/wa-close")));
        project
            .links
            .push(moved(134, "close", TaskState::ToClose, TaskState::Done, 9));
        let history = HistoryEntry::history(&project, &project.sessions[1], &NO_EVENTS);
        assert_eq!(
            summary(&history)[0],
            (
                "close".to_owned(),
                vec![(key(134), Some(change(TaskState::ToClose, TaskState::Done)))]
            )
        );
        assert_eq!(history.len(), 4);
    }

    #[test]
    fn a_session_no_longer_known_drops_out() {
        let mut project = feedback_project();
        project.sessions.retain(|session| session.id.0 != "grill");
        let history = HistoryEntry::history(&project, &project.sessions[0], &NO_EVENTS);
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn a_held_pr_the_thread_was_told_shows_with_its_task() {
        let project = feedback_project();
        let mut events = ThreadEvents::new();
        let held = HeldPr {
            pr: 140,
            task: key(134),
            reason: "checks en échec".to_owned(),
        };
        events.add(project.sessions[1].id.clone(), held.clone(), at(9));
        events.add(SessionId("other".to_owned()), held, at(10));
        let history = HistoryEntry::history(&project, &project.sessions[1], &events);
        assert_eq!(
            summary(&history)[0],
            (
                "PR #140 non mergée : checks en échec".to_owned(),
                vec![(key(134), None)]
            )
        );
        assert_eq!(history.len(), 4);
    }
}
