use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::AutopilotProgress;

/// Id of a Claude session, as Claude names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

/// What a session waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    /// It asked the user something.
    Question,
    /// It stopped on a blocker.
    Blocked,
    /// It works.
    Running,
    /// Its turn ended, nothing asked.
    Idle,
}

/// One running Claude process, or one agent it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Its id.
    pub id: SessionId,
    /// What it works on, as Claude names it.
    pub title: String,
    /// What it waits on.
    pub status: SessionStatus,
    /// Its Claude process; an agent shares its session's.
    pub pid: u32,
    /// Main checkout of the repo it runs in.
    pub project: PathBuf,
    /// The id `claude attach` takes when it runs in the background, none in a terminal tab. An
    /// agent has its session's.
    #[serde(default)]
    pub job: Option<String>,
    /// Its batch, when it runs an autopilot: its implementers show through it, never alone.
    #[serde(default)]
    pub autopilot: Option<AutopilotProgress>,
}

#[cfg(test)]
impl Session {
    /// A running session in `/repo`, override what the test needs.
    #[must_use]
    pub fn sample() -> Self {
        Self {
            id: SessionId("s1".to_owned()),
            title: "Add Apple login".to_owned(),
            status: SessionStatus::Running,
            pid: 1,
            project: PathBuf::from("/repo"),
            autopilot: None,
            job: None,
        }
    }
}
