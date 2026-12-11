use std::{path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{JobId, LockPhase, SessionId, TaskKey, TaskState};

/// Id of an agent a session runs, as Claude names it: an autopilot worker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentId(pub String);

impl AgentId {
    /// The session it runs as: Claude files its transcript as `agent-<id>`.
    #[must_use]
    pub fn session(&self) -> SessionId {
        SessionId(format!("agent-{}", self.0))
    }
}

/// What the session did to the task: to its lock, or around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkEvent {
    /// It took the lock.
    Claim,
    /// It gave the lock back.
    Release,
    /// It was cleared with `/clear` while holding the lock: a new session id holds it now.
    Clear,
    /// The TUI started or resumed it for the task, without touching the lock.
    Open,
    /// It created the task, without touching the lock.
    Create,
    /// It moved the task to another state, without touching the lock.
    State,
    /// It edited the task without moving it or touching the lock: a feedback round.
    Touch,
}

impl LinkEvent {
    /// Whether the session holds the lock after it.
    #[must_use]
    pub const fn holds(self) -> bool {
        match self {
            Self::Claim | Self::Clear => true,
            Self::Release | Self::Open | Self::Create | Self::State | Self::Touch => false,
        }
    }

    /// Whether it tells something about the lock.
    #[must_use]
    pub const fn is_lock(self) -> bool {
        match self {
            Self::Claim | Self::Release | Self::Clear => true,
            Self::Open | Self::Create | Self::State | Self::Touch => false,
        }
    }
}

/// How a session runs on this machine now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Running {
    /// In a terminal tab, as process `pid`.
    Terminal {
        /// Its Claude process.
        pid: u32,
    },
    /// In the background, started by `claude --bg`.
    Background {
        /// The id `claude --bg` printed, that `claude attach` takes.
        job: JobId,
    },
}

/// A move of a task from one state to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateChange {
    /// The state it left, none for a task just created.
    pub from: Option<TaskState>,
    /// The state it took.
    pub to: TaskState,
}

impl StateChange {
    /// The move of `changes`, oldest first, taken as one: the first state left, the last one
    /// taken. None when nothing moved or it came back where it was.
    #[must_use]
    pub fn across(changes: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut changes = changes.into_iter();
        let first = changes.next()?;
        let to = changes.last().unwrap_or(first).to;
        (first.from != Some(to)).then_some(Self {
            from: first.from,
            to,
        })
    }
}

/// A session of this machine that took or gave back a task's lock, or touched the task some
/// other way. Recorded by the board scripts and hook, never by the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLink {
    /// The task.
    pub task: TaskKey,
    /// The session: an autopilot's parent session for its workers.
    pub session: SessionId,
    /// The autopilot worker that took the lock, none for the session itself.
    pub agent: Option<AgentId>,
    /// The step the lock is for.
    pub phase: LockPhase,
    /// What the session did to the lock.
    pub event: LinkEvent,
    /// The state it moved the task to, on a [`LinkEvent::State`] or a claim that moved its card.
    #[serde(default)]
    pub change: Option<StateChange>,
    /// Where the session runs: `claude --resume` needs it.
    pub cwd: PathBuf,
    /// When.
    pub at: SystemTime,
    /// How it runs now, none once it ended.
    pub running: Option<Running>,
}

impl SessionLink {
    /// The state the session moved the task to: a created task is born a draft.
    #[must_use]
    pub const fn state_change(&self) -> Option<StateChange> {
        match self.event {
            LinkEvent::Create => Some(StateChange {
                from: None,
                to: TaskState::Draft,
            }),
            _ => self.change,
        }
    }
}

#[cfg(test)]
impl SessionLink {
    /// Session `s1` claimed `#14` for coding in `/wt/14`, ended since.
    #[must_use]
    pub fn sample() -> Self {
        Self {
            task: TaskKey::Number(super::TaskId(14)),
            session: SessionId("s1".to_owned()),
            agent: None,
            phase: LockPhase::Coding,
            event: LinkEvent::Claim,
            change: None,
            cwd: PathBuf::from("/wt/14"),
            at: SystemTime::UNIX_EPOCH,
            running: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn change(from: Option<TaskState>, to: TaskState) -> StateChange {
        StateChange { from, to }
    }

    #[test]
    fn changes_taken_as_one_go_from_the_first_state_to_the_last() {
        let grill = [
            change(Some(TaskState::Draft), TaskState::Grilling),
            change(Some(TaskState::Grilling), TaskState::Todo),
        ];
        assert_eq!(
            StateChange::across(grill),
            Some(change(Some(TaskState::Draft), TaskState::Todo))
        );
        let back = [
            change(Some(TaskState::ToTest), TaskState::Coding),
            change(Some(TaskState::Coding), TaskState::ToTest),
        ];
        assert_eq!(StateChange::across(back), None);
        assert_eq!(StateChange::across([]), None);
    }

    #[test]
    fn a_created_task_is_born_a_draft() {
        let created = SessionLink {
            event: LinkEvent::Create,
            ..SessionLink::sample()
        };
        assert_eq!(created.state_change(), Some(change(None, TaskState::Draft)));
        assert_eq!(SessionLink::sample().state_change(), None);
    }

    #[test]
    fn an_agent_runs_as_its_transcript_name() {
        assert_eq!(
            AgentId("a21c023c63e7c19ef".to_owned()).session(),
            SessionId("agent-a21c023c63e7c19ef".to_owned())
        );
    }
}
