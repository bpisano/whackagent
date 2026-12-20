//! What the TUI writes in the journal when it starts or reopens a session.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::{JournalEvent, WorkspaceId, Workspaces, journal_event::JournalTask};
use crate::domain::{JobId, SessionKind, TaskKey};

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
        let launch = JournalEvent::Launch {
            ws: id.clone(),
            kind: SessionKind::of_command(command.split_whitespace().next()),
            command: command.to_owned(),
            session: None,
            project: PathBuf::from(project),
        };
        let held = tasks
            .iter()
            .map(|task| (task.clone(), self.holder(project, task).cloned()))
            .collect();
        Opening { id, launch, held }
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
            to: into.clone(),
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

    fn next_id(&self) -> WorkspaceId {
        let last = self
            .iter()
            .filter_map(|workspace| workspace.id.0.strip_prefix('W')?.parse::<u32>().ok())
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
        empty
            && !busy
                .iter()
                .filter_map(|job| self.workspace_of_job(job))
                .any(|of_job| self.resolve(of_job) == id)
    }
}
