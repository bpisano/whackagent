//! One line of the workspace journal, as the board scripts, `scripts/board-hook` and the TUI
//! write it.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use super::WorkspaceId;
use crate::domain::{JobId, SessionId, SessionKind, TaskId, TaskKey, TaskState};

/// What a line tells. Keys no variant names, `at` among them, are ignored: the order of the file
/// is the order of the events.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub(crate) enum JournalEvent {
    /// The TUI ran a command in a workspace, new or not.
    Launch {
        ws: WorkspaceId,
        #[serde(default)]
        kind: SessionKind,
        /// Empty for a request in the user's words.
        #[serde(default)]
        command: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        session: Option<SessionId>,
        project: PathBuf,
    },
    /// The command of the workspace's latest `launch` never reached its conversation.
    LaunchFailed {
        ws: WorkspaceId,
    },
    /// The background job the TUI got for a workspace's session, which names that session.
    Job { ws: WorkspaceId, job: JobId },
    /// The user reopened the conversation of the workspace `from`, absorbed into `ws`.
    Resume { ws: WorkspaceId, from: WorkspaceId },
    /// The TUI moved a task.
    Move {
        task: JournalTask,
        /// None for a task no workspace held.
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<WorkspaceId>,
        /// None to take it out of any workspace.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<WorkspaceId>,
    },
    Archive {
        ws: WorkspaceId,
    },
    Unarchive {
        ws: WorkspaceId,
    },
    /// The TUI folded an idle workspace without a task into another.
    Absorb {
        ws: WorkspaceId,
        into: WorkspaceId,
    },
    /// The TUI asks the board to put this canceled task back: the workspace holding it is out of
    /// the archive, and stays out until the task is in its state again.
    Restoring {
        task: JournalTask,
        project: PathBuf,
    },
    /// The board refused to put this task back.
    RestoreRefused {
        task: JournalTask,
        project: PathBuf,
    },
    Create(TaskEvent),
    Claim(TaskEvent),
    Release(TaskEvent),
    State(TaskEvent),
}

/// What the board scripts and hook did to a task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TaskEvent {
    /// None outside any workspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ws: Option<WorkspaceId>,
    pub(super) task: JournalTask,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) from: Option<TaskState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) to: Option<TaskState>,
    /// The main checkout of the project it belongs to, none when it couldn't be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) project: Option<PathBuf>,
}

/// A task as a line names it: its number, else the slug of a `files` task.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum JournalTask {
    Number(u32),
    Slug(String),
}

impl JournalEvent {
    /// The TUI put the task `key` of the project at `project` in the state `to`, outside any
    /// workspace: what a board script journals, for a project without one.
    pub(crate) fn put_in(project: &Path, key: &TaskKey, to: TaskState) -> Self {
        Self::State(TaskEvent {
            ws: None,
            task: key.into(),
            from: None,
            to: Some(to),
            project: Some(project.to_path_buf()),
        })
    }

    /// The TUI asks the board to put the task `key` of the project at `project` back.
    pub(crate) fn restoring(project: &Path, key: &TaskKey) -> Self {
        Self::Restoring {
            task: key.into(),
            project: project.to_path_buf(),
        }
    }

    /// The board refused to put the task `key` of the project at `project` back.
    pub(crate) fn restore_refused(project: &Path, key: &TaskKey) -> Self {
        Self::RestoreRefused {
            task: key.into(),
            project: project.to_path_buf(),
        }
    }
}

impl From<&TaskKey> for JournalTask {
    fn from(key: &TaskKey) -> Self {
        match key {
            TaskKey::Number(id) => Self::Number(id.0),
            TaskKey::Slug(slug) => Self::Slug(slug.clone()),
        }
    }
}

impl JournalTask {
    pub(super) fn key(self) -> TaskKey {
        match self {
            Self::Number(number) => TaskKey::Number(TaskId(number)),
            Self::Slug(slug) => TaskKey::Slug(slug),
        }
    }
}

/// When `line` was written, none when it doesn't say.
pub(super) fn stamp(line: &str) -> Option<SystemTime> {
    #[derive(Deserialize)]
    struct Stamp {
        at: u64,
    }
    let stamp: Stamp = serde_json::from_str(line).ok()?;
    UNIX_EPOCH.checked_add(Duration::from_secs(stamp.at))
}

/// The event of `line`, none for a torn, blank or unknown one: it is skipped, never fails the
/// fold.
pub(super) fn parse(line: &str) -> Option<JournalEvent> {
    serde_json::from_str(line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(line: &str) -> Option<(Option<String>, TaskKey, TaskEvent)> {
        let Some(JournalEvent::Claim(mut event)) = parse(line) else {
            return None;
        };
        let ws = event.ws.take().map(|ws| ws.0);
        let task = std::mem::replace(&mut event.task, JournalTask::Number(0));
        Some((ws, task.key(), event))
    }

    #[test]
    fn reads_a_board_claim() {
        let line = r#"{"event":"claim","ws":"W3","task":42,"phase":"coding","from":"todo","to":"coding","project":"/p","at":1}"#;
        assert!(matches!(
            claim(line),
            Some((Some(ws), TaskKey::Number(TaskId(42)), TaskEvent {
                from: Some(TaskState::Todo),
                to: Some(TaskState::Coding),
                ..
            })) if ws == "W3"
        ));
    }

    #[test]
    fn reads_a_claim_outside_any_workspace() {
        let line = r#"{"event":"claim","task":"add-search","project":"/p","at":1}"#;
        assert!(matches!(
            claim(line),
            Some((None, TaskKey::Slug(slug), TaskEvent { from: None, to: None, .. }))
                if slug == "add-search"
        ));
    }

    #[test]
    fn reads_a_state_without_the_state_left() {
        let line = r#"{"event":"state","task":42,"to":"to-test","project":"/p","at":1}"#;
        assert!(matches!(
            parse(line),
            Some(JournalEvent::State(TaskEvent {
                from: None,
                to: Some(TaskState::ToTest),
                ..
            }))
        ));
    }

    #[test]
    fn reads_a_launch() {
        let line = r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-code #42","session":"s1","project":"/p"}"#;
        assert!(matches!(
            parse(line),
            Some(JournalEvent::Launch {
                kind: SessionKind::Code,
                session: Some(SessionId(session)),
                command,
                ..
            }) if session == "s1" && command == "/wa-code #42"
        ));
    }

    #[test]
    fn skips_unknown_and_torn_lines() {
        for line in [r#"{"event":"undo"}"#, r#"{"event":"cla"#, ""] {
            assert!(parse(line).is_none(), "{line}");
        }
    }
}
