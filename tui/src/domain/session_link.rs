use std::{path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{JobId, LockPhase, SessionId, TaskKey};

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
}

impl LinkEvent {
    /// Whether the session holds the lock after it.
    #[must_use]
    pub const fn holds(self) -> bool {
        match self {
            Self::Claim | Self::Clear => true,
            Self::Release | Self::Open | Self::Create => false,
        }
    }

    /// Whether it tells something about the lock.
    #[must_use]
    pub const fn is_lock(self) -> bool {
        match self {
            Self::Claim | Self::Release | Self::Clear => true,
            Self::Open | Self::Create => false,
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

/// A session of this machine that took or gave back a task's lock. Recorded by the board hook,
/// never by the model.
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
    /// Where the session runs: `claude --resume` needs it.
    pub cwd: PathBuf,
    /// When.
    pub at: SystemTime,
    /// How it runs now, none once it ended.
    pub running: Option<Running>,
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
            cwd: PathBuf::from("/wt/14"),
            at: SystemTime::UNIX_EPOCH,
            running: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_runs_as_its_transcript_name() {
        assert_eq!(
            AgentId("a21c023c63e7c19ef".to_owned()).session(),
            SessionId("agent-a21c023c63e7c19ef".to_owned())
        );
    }
}
