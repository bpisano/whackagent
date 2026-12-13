use std::{fmt, path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

use super::{AutopilotProgress, SessionTarget, TaskKey};

/// `claude --bg` names a background session by the start of its id.
const JOB_ID_LENGTH: usize = 8;

/// Id of a Claude session, as Claude names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

impl SessionId {
    /// The job `claude --bg` names it by: the start of its id.
    #[must_use]
    pub fn job(&self) -> JobId {
        JobId(self.0.get(..JOB_ID_LENGTH).unwrap_or(&self.0).to_owned())
    }
}

/// The id `claude attach` takes a background session by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JobId(String);

impl JobId {
    /// The job as `claude --bg` printed it.
    pub(crate) fn printed(job: &str) -> Self {
        Self(job.to_owned())
    }

    /// The id, as `claude attach` takes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a session waits on, most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

/// What a session was started for, told by the first slash command its user ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SessionKind {
    /// A request in the user's words, or any other command.
    #[default]
    Request,
    /// `/wa-code` or `/wa-autopilot`: it codes tasks.
    Code,
    /// `/wa-task`: it grills a task.
    Grill,
}

impl SessionKind {
    /// The kind of a session whose first slash command is `command`, plugin prefix or not.
    #[must_use]
    pub fn of_command(command: Option<&str>) -> Self {
        let Some(command) = command else {
            return Self::Request;
        };
        match command_name(command) {
            "wa-code" | "wa-autopilot" => Self::Code,
            "wa-task" => Self::Grill,
            _ => Self::Request,
        }
    }
}

/// The name of the slash `command`, plugin prefix and slash left out: `/whackagent:wa-code` →
/// `wa-code`.
#[must_use]
pub fn command_name(command: &str) -> &str {
    command.rsplit([':', '/']).next().unwrap_or(command)
}

/// One slash command a session's user ran, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRun {
    /// The command, plugin prefix left out: `/wa-feedback`.
    pub command: String,
    /// Its arguments in the user's words, task references left out.
    pub request: Option<String>,
    /// When the user ran it.
    pub at: SystemTime,
}

/// One question Claude asked in a session, and what its user answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedQuestion {
    /// What Claude asked.
    pub question: String,
    /// The option picked, else the user's next message, none while it waits.
    pub answer: Option<String>,
    /// When Claude asked it.
    pub at: SystemTime,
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
    pub job: Option<JobId>,
    /// Its batch, when it runs an autopilot: its agents show under the tasks they took.
    #[serde(default)]
    pub autopilot: Option<AutopilotProgress>,
    /// The session running it, when it is an agent.
    #[serde(default)]
    pub parent: Option<SessionId>,
    /// When its conversation last moved, none for an agent or when it can't be told.
    #[serde(default)]
    pub last_active: Option<SystemTime>,
    /// What it was started for.
    #[serde(default)]
    pub kind: SessionKind,
    /// Its user's first slash command, plugin prefix left out: `/wa-code`.
    #[serde(default)]
    pub command: Option<String>,
    /// What its user asked first, in their words: their first command's arguments, else their
    /// first message.
    #[serde(default)]
    pub request: Option<String>,
    /// Every slash command its user ran, oldest first.
    #[serde(default)]
    pub runs: Vec<CommandRun>,
    /// Every question Claude asked it, oldest first.
    #[serde(default)]
    pub asked: Vec<AskedQuestion>,
    /// The first line of Claude's last text, none before it wrote any.
    #[serde(default)]
    pub last_message: Option<String>,
    /// What it asks the user, while it asks in words.
    #[serde(default)]
    pub question: Option<String>,
    /// Its process ended: it shows from its transcript, for some days.
    #[serde(default)]
    pub ended: bool,
    /// The tasks its user's `/wa-*` commands name at the head of their arguments.
    #[serde(default)]
    pub named_tasks: Vec<TaskKey>,
}

impl Session {
    /// Where going to it leads: its background job, else its terminal tab, else, once it
    /// ended, its conversation resumed.
    #[must_use]
    pub fn target(&self) -> SessionTarget {
        if self.ended {
            return SessionTarget::Resume {
                session: self.id.clone(),
                cwd: self.cwd.clone(),
            };
        }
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
            kind: SessionKind::Request,
            command: None,
            request: None,
            runs: Vec::new(),
            asked: Vec::new(),
            last_message: None,
            question: None,
            ended: false,
            named_tasks: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_is_the_start_of_the_id() {
        let id = SessionId("110c2922-255f-49cb-9c75-8b2407466e53".to_owned());
        assert_eq!(id.job().as_str(), "110c2922");
    }

    #[test]
    fn the_first_command_tells_the_kind() {
        let kind = |command| SessionKind::of_command(Some(command));
        assert_eq!(kind("/whackagent:wa-autopilot"), SessionKind::Code);
        assert_eq!(kind("/wa-code"), SessionKind::Code);
        assert_eq!(kind("/whackagent:wa-task"), SessionKind::Grill);
        assert_eq!(kind("/whackagent:wa-draft"), SessionKind::Request);
        assert_eq!(SessionKind::of_command(None), SessionKind::Request);
    }

    #[test]
    fn an_ended_session_resumes() {
        let session = Session {
            ended: true,
            job: Some(SessionId("s1".to_owned()).job()),
            ..Session::sample()
        };
        assert_eq!(
            session.target(),
            SessionTarget::Resume {
                session: SessionId("s1".to_owned()),
                cwd: PathBuf::from("/repo"),
            }
        );
    }

    #[test]
    fn a_short_id_is_its_own_job() {
        assert_eq!(SessionId("s1".to_owned()).job().as_str(), "s1");
    }
}
