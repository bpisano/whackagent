//! What the TUI writes in the journal when it starts, reopens or sends a command to a session.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use super::{JournalEvent, WorkspaceId, Workspaces, journal_event::JournalTask};
use crate::domain::{JobId, Session, SessionKind, TaskKey};

/// What the journal rounds its dates down to.
const JOURNAL_PRECISION: Duration = Duration::from_secs(1);

/// The conversations as the last sync saw them.
#[derive(Debug, Clone, Default)]
pub struct Conversations {
    /// Every session listed, live or ended lately.
    pub sessions: Vec<Session>,
    /// The jobs whose session, or one of its agents, works or waits on the user.
    pub busy: BTreeSet<JobId>,
}

/// A new workspace, decided before its session starts.
#[derive(Debug, Clone)]
pub(crate) struct Opening {
    /// Its id.
    pub(crate) id: WorkspaceId,
    /// The line to write before the session starts.
    pub(crate) launch: JournalEvent,
    /// The tasks it takes once the session started, each with the workspace holding it before.
    held: Vec<(TaskKey, Option<WorkspaceId>)>,
}

impl Workspaces {
    /// A new workspace running `command` on `tasks` of `project`. The command is empty for a
    /// request in the user's words.
    pub(crate) fn opening(&self, project: &Path, command: &str, tasks: &[TaskKey]) -> Opening {
        let id = self.next_id();
        let launch = Self::launch_in(&id, project, command);
        let held = tasks
            .iter()
            .map(|task| (task.clone(), self.holder(project, task).cloned()))
            .collect();
        Opening { id, launch, held }
    }

    /// The workspace holding every one of `tasks` of `project` and its conversation among `seen`,
    /// when a command can go to it: idle, and not in a terminal tab, which can't be sent one.
    pub(crate) fn idle_conversation<'a>(
        &'a self,
        project: &Path,
        tasks: &[TaskKey],
        seen: &'a Conversations,
    ) -> Option<(&'a WorkspaceId, &'a Session)> {
        let (first, others) = tasks.split_first()?;
        let id = self.holder(project, first)?;
        if others
            .iter()
            .any(|task| self.holder(project, task) != Some(id))
            || self.is_busy(id, &seen.busy)
        {
            return None;
        }
        let session = self.own_session(id, &seen.sessions)?;
        let is_reachable = session.ended || session.job.is_some();
        (is_reachable && !self.awaits_a_command(id, session)).then_some((id, session))
    }

    /// What follows once the conversation of the workspace `id` runs its command as `job`: an
    /// archived workspace is back in the inbox.
    pub(crate) fn sent(&self, id: &WorkspaceId, job: Option<&JobId>) -> Vec<JournalEvent> {
        let job = job.map(|job| JournalEvent::Job {
            ws: id.clone(),
            job: job.clone(),
        });
        let unarchive = self
            .get(id)
            .is_some_and(|workspace| workspace.archived)
            .then(|| JournalEvent::Unarchive { ws: id.clone() });
        job.into_iter().chain(unarchive).collect()
    }

    /// What follows once the session of `opening` runs as `job`: it takes its tasks, and each
    /// workspace left without one is absorbed when idle, none of the `busy` jobs being its.
    pub(crate) fn started(
        &self,
        opening: &Opening,
        job: Option<&JobId>,
        busy: &BTreeSet<JobId>,
    ) -> Vec<JournalEvent> {
        let into = &opening.id;
        let job = job.map(|job| JournalEvent::Job {
            ws: into.clone(),
            job: job.clone(),
        });
        let moves = opening.held.iter().map(|(task, from)| JournalEvent::Move {
            task: JournalTask::from(task),
            from: from.clone(),
            to: Some(into.clone()),
        });
        let left: BTreeSet<&WorkspaceId> = opening
            .held
            .iter()
            .filter_map(|(_, from)| from.as_ref())
            .collect();
        let absorbed = left
            .into_iter()
            .filter(|id| self.is_left(id, &opening.held, busy))
            .map(|id| JournalEvent::Absorb {
                ws: id.clone(),
                into: into.clone(),
            });
        job.into_iter().chain(moves).chain(absorbed).collect()
    }

    /// What reopening the conversation of `job` writes, `new_job` running it from then on when
    /// it was resumed. Nothing for a conversation of no workspace.
    pub(crate) fn reopened(&self, job: &JobId, new_job: Option<&JobId>) -> Vec<JournalEvent> {
        let Some(id) = self.workspace_of_job(job) else {
            return Vec::new();
        };
        let resumed = new_job
            .filter(|new_job| *new_job != job)
            .map(|new_job| JournalEvent::Job {
                ws: id.clone(),
                job: new_job.clone(),
            });
        let into = self.resolve(id);
        let entry = (into != id).then(|| JournalEvent::Resume {
            ws: into.clone(),
            from: id.clone(),
        });
        resumed.into_iter().chain(entry).collect()
    }

    /// The line opening an entry for `command` in the workspace `id`, written before a session
    /// gets it.
    pub(crate) fn launch_in(id: &WorkspaceId, project: &Path, command: &str) -> JournalEvent {
        JournalEvent::Launch {
            ws: id.clone(),
            kind: SessionKind::of_command(command.split_whitespace().next()),
            command: command.to_owned(),
            session: None,
            project: PathBuf::from(project),
        }
    }

    fn next_id(&self) -> WorkspaceId {
        let last = self
            .iter()
            .filter_map(|workspace| workspace.id.number())
            .max()
            .unwrap_or_default();
        WorkspaceId(format!("W{}", last + 1))
    }

    /// Whether the workspace `id` holds nothing but tasks of `taken` and is idle.
    fn is_left(
        &self,
        id: &WorkspaceId,
        taken: &[(TaskKey, Option<WorkspaceId>)],
        busy: &BTreeSet<JobId>,
    ) -> bool {
        let empty = self.get(id).is_some_and(|workspace| {
            workspace.absorbed_into.is_none()
                && workspace
                    .tasks
                    .iter()
                    .all(|held| taken.iter().any(|(task, _)| task == held))
        });
        empty && !self.is_busy(id, busy)
    }

    /// Whether one of the `busy` jobs runs a conversation of the workspace `id`.
    fn is_busy(&self, id: &WorkspaceId, busy: &BTreeSet<JobId>) -> bool {
        busy.iter()
            .filter_map(|job| self.workspace_of_job(job))
            .any(|of_job| self.resolve(of_job) == id)
    }

    /// Whether the latest command of the workspace `id` was sent after `session` last moved: it
    /// shows idle but is about to work.
    fn awaits_a_command(&self, id: &WorkspaceId, session: &Session) -> bool {
        let sent = self.get(id).and_then(|workspace| {
            workspace
                .timeline
                .iter()
                .rev()
                .find(|run| run.resumed.is_none())?
                .at
        });
        sent.is_some_and(|sent| {
            session
                .last_active
                .is_none_or(|moved| moved < sent + JOURNAL_PRECISION)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;
    use crate::domain::{SessionId, SessionStatus, TaskId};

    /// W1 grills #42 then #43 in the job `aaaaaaaa`, W2 grills #44 in `bbbbbbbb`.
    const HELD: &str = r#"{"event":"launch","ws":"W1","command":"/wa-task #42","project":"/p","at":60}
{"event":"job","ws":"W1","job":"aaaaaaaa"}
{"event":"claim","ws":"W1","task":42,"to":"grilling"}
{"event":"claim","ws":"W1","task":43,"to":"grilling"}
{"event":"launch","ws":"W2","command":"/wa-task #44","project":"/p","at":60}
{"event":"job","ws":"W2","job":"bbbbbbbb"}
{"event":"claim","ws":"W2","task":44,"to":"grilling"}"#;

    /// The background session of `job`, idle since `moved` seconds.
    fn idle(job: &str, moved: u64) -> Session {
        let id = SessionId(format!("{job}-1d2e"));
        Session {
            job: Some(id.job()),
            id,
            status: SessionStatus::Idle,
            last_active: Some(UNIX_EPOCH + Duration::from_secs(moved)),
            ..Session::sample()
        }
    }

    /// The workspace whose conversation gets a command on the tasks `numbers`.
    fn gets(journal: &str, numbers: &[u32], seen: &Conversations) -> Option<String> {
        let tasks: Vec<TaskKey> = numbers
            .iter()
            .map(|number| TaskKey::Number(TaskId(*number)))
            .collect();
        Workspaces::fold(journal)
            .idle_conversation(Path::new("/p"), &tasks, seen)
            .map(|(id, _)| id.0.clone())
    }

    fn seen(sessions: Vec<Session>) -> Conversations {
        Conversations {
            sessions,
            busy: BTreeSet::new(),
        }
    }

    #[test]
    fn an_idle_conversation_gets_the_commands_on_its_tasks() {
        let live = seen(vec![idle("aaaaaaaa", 90), idle("bbbbbbbb", 90)]);
        assert_eq!(gets(HELD, &[42], &live).as_deref(), Some("W1"));
        assert_eq!(gets(HELD, &[42, 43], &live).as_deref(), Some("W1"));
        let ended = seen(vec![Session {
            job: None,
            ended: true,
            ..idle("aaaaaaaa", 90)
        }]);
        assert_eq!(gets(HELD, &[42], &ended).as_deref(), Some("W1"));
    }

    #[test]
    fn tasks_of_no_workspace_or_of_several_get_a_new_one() {
        let seen = seen(vec![idle("aaaaaaaa", 90), idle("bbbbbbbb", 90)]);
        for tasks in [&[][..], &[45], &[42, 44], &[42, 45]] {
            assert_eq!(gets(HELD, tasks, &seen), None, "{tasks:?}");
        }
    }

    #[test]
    fn a_busy_conversation_or_one_in_a_tab_gets_no_command() {
        let session = idle("aaaaaaaa", 90);
        let busy = Conversations {
            busy: BTreeSet::from([session.job_id()]),
            sessions: vec![session.clone()],
        };
        assert_eq!(gets(HELD, &[42], &busy), None);
        let tab = seen(vec![Session {
            job: None,
            ..session
        }]);
        assert_eq!(gets(HELD, &[42], &tab), None);
    }

    #[test]
    fn a_conversation_just_sent_a_command_gets_no_other() {
        let sent = r#"{"event":"launch","ws":"W1","command":"/wa-autopilot #42","project":"/p","at":90}
{"event":"job","ws":"W1","job":"aaaaaaaa"}"#;
        let journal = format!("{HELD}\n{sent}");
        assert_eq!(gets(&journal, &[43], &seen(vec![idle("aaaaaaaa", 90)])), None);
        assert_eq!(
            gets(&journal, &[43], &seen(vec![idle("aaaaaaaa", 95)])).as_deref(),
            Some("W1")
        );
    }
}
