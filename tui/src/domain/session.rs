use std::{path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{AutopilotProgress, SessionTarget};

/// `claude --bg` names a background session by the start of its id.
const JOB_ID_LENGTH: usize = 8;

/// Id of a Claude session, as Claude names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

impl SessionId {
    /// The job `claude --bg` names it by: the start of its id.
    #[must_use]
    pub fn job(&self) -> &str {
        self.0.get(..JOB_ID_LENGTH).unwrap_or(&self.0)
    }
}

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

/// Where a session's title comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TitleSource {
    /// The conversation: Claude's title or the user's `/rename`, or an agent's description.
    #[default]
    Conversation,
    /// The folder it runs in, while its conversation has no title yet.
    Folder,
}

/// One running Claude process, or one agent it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Its id.
    pub id: SessionId,
    /// What it works on, as Claude names it.
    pub title: String,
    /// Where its title comes from.
    #[serde(default)]
    pub title_source: TitleSource,
    /// What it waits on.
    pub status: SessionStatus,
    /// Its Claude process; an agent shares its session's.
    pub pid: u32,
    /// Main checkout of the repo it runs in.
    pub project: PathBuf,
    /// The folder it runs in: the main checkout or a worktree.
    #[serde(default)]
    pub cwd: PathBuf,
    /// The id `claude attach` takes when it runs in the background, none in a terminal tab. An
    /// agent has its session's.
    #[serde(default)]
    pub job: Option<String>,
    /// Its batch, when it runs an autopilot: its implementers show through it, never alone.
    #[serde(default)]
    pub autopilot: Option<AutopilotProgress>,
    /// The session running it, when it is an agent.
    #[serde(default)]
    pub parent: Option<SessionId>,
    /// When its conversation last moved, none for an agent or when it can't be told.
    #[serde(default)]
    pub last_active: Option<SystemTime>,
}

impl Session {
    /// Where going to it leads: its background job, else its terminal tab.
    #[must_use]
    pub fn target(&self) -> SessionTarget {
        match &self.job {
            Some(job) => SessionTarget::Attach { job: job.clone() },
            None => SessionTarget::Focus { pid: self.pid },
        }
    }
}

#[cfg(test)]
impl Session {
    /// A running session in `/repo`, override what the test needs.
    #[must_use]
    pub fn sample() -> Self {
        Self {
            id: SessionId("s1".to_owned()),
            title: "Add Apple login".to_owned(),
            title_source: TitleSource::Conversation,
            status: SessionStatus::Running,
            pid: 1,
            project: PathBuf::from("/repo"),
            cwd: PathBuf::from("/repo"),
            autopilot: None,
            job: None,
            parent: None,
            last_active: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_is_the_start_of_the_id() {
        let id = SessionId("110c2922-255f-49cb-9c75-8b2407466e53".to_owned());
        assert_eq!(id.job(), "110c2922");
    }

    #[test]
    fn a_short_id_is_its_own_job() {
        assert_eq!(SessionId("s1".to_owned()).job(), "s1");
    }
}
