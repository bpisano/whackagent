use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;

use super::{
    Processes,
    transcript::{self, Transcript},
};
use crate::domain::{Session, SessionId, SessionStatus};

const IDLE_KEPT: Duration = Duration::from_hours(24);
const AGENT_ACTIVE: Duration = Duration::from_mins(10);
const AGENT_META: &str = ".meta.json";

/// A session file of `~/.claude/sessions`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    pid: u32,
    session_id: String,
    cwd: PathBuf,
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    status_updated_at: u64,
}

/// The meta file of an agent a session runs.
#[derive(Debug, Deserialize)]
struct AgentMeta {
    #[serde(default)]
    description: String,
}

/// Session files that could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// A folder or transcript failed to read.
    #[error("reading {}", .path.display())]
    Read {
        /// What failed.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

/// Running Claude sessions and their active agents, from `~/.claude`.
#[derive(Clone)]
pub struct SessionsSource {
    claude_home: PathBuf,
    processes: Arc<dyn Processes>,
}

impl SessionsSource {
    /// Reads sessions under `claude_home`, keeping those whose process `processes` says is alive.
    #[must_use]
    pub fn new(claude_home: impl Into<PathBuf>, processes: Arc<dyn Processes>) -> Self {
        Self {
            claude_home: claude_home.into(),
            processes,
        }
    }

    /// Live sessions, then the agents each one runs, in the project `project_of` maps a cwd to.
    ///
    /// # Errors
    /// [`SessionError::Read`] when the sessions folder or a transcript can't be read.
    pub fn list(
        &self,
        mut project_of: impl FnMut(&Path) -> PathBuf,
    ) -> Result<Vec<Session>, SessionError> {
        let now = SystemTime::now();
        let mut sessions = Vec::new();
        for file in self.session_files()? {
            if !self.processes.is_alive(file.pid) {
                continue;
            }
            let project = project_of(&file.cwd);
            let folder = transcript::folder(&self.claude_home, &file.cwd);
            let transcript = read_tail(&folder.join(format!("{}.jsonl", file.session_id)))?;
            let status = status_of(&file.status, &transcript);
            let updated = UNIX_EPOCH + Duration::from_millis(file.status_updated_at);
            let long_idle = now
                .duration_since(updated)
                .is_ok_and(|idle| idle > IDLE_KEPT);
            if status == SessionStatus::Idle && long_idle {
                continue;
            }
            let agents = folder.join(&file.session_id).join("subagents");
            sessions.extend(
                active_agents(&agents, now)?
                    .into_iter()
                    .map(|(id, title, status)| Session {
                        id: SessionId(id),
                        title,
                        status,
                        pid: file.pid,
                        project: project.clone(),
                    }),
            );
            sessions.push(Session {
                id: SessionId(file.session_id),
                title: file.name,
                status,
                pid: file.pid,
                project,
            });
        }
        Ok(sessions)
    }

    fn session_files(&self) -> Result<Vec<SessionFile>, SessionError> {
        let folder = self.claude_home.join("sessions");
        let Some(paths) = json_files(&folder, ".json")? else {
            return Ok(Vec::new());
        };
        Ok(paths
            .iter()
            .filter_map(|path| fs::read_to_string(path).ok())
            .filter_map(|text| serde_json::from_str(&text).ok())
            .collect())
    }
}

/// `waiting` or a question in the transcript → question; `BLOCKED` → blocked; `busy` → running.
fn status_of(claude_status: &str, transcript: &Transcript) -> SessionStatus {
    if claude_status == "waiting" || transcript.asks_user() {
        SessionStatus::Question
    } else if transcript.says_blocked() {
        SessionStatus::Blocked
    } else if claude_status == "busy" {
        SessionStatus::Running
    } else {
        SessionStatus::Idle
    }
}

/// Agents whose transcript moved in the last minutes: `(id, description, status)`.
fn active_agents(
    folder: &Path,
    now: SystemTime,
) -> Result<Vec<(String, String, SessionStatus)>, SessionError> {
    let Some(metas) = json_files(folder, AGENT_META)? else {
        return Ok(Vec::new());
    };
    let mut agents = Vec::new();
    for meta in metas {
        let Some(id) = meta
            .file_name()
            .and_then(|name| name.to_str()?.strip_suffix(AGENT_META))
            .map(str::to_owned)
        else {
            continue;
        };
        let log = folder.join(format!("{id}.jsonl"));
        let active = fs::metadata(&log)
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age < AGENT_ACTIVE));
        let Some(meta) = fs::read_to_string(&meta)
            .ok()
            .and_then(|text| serde_json::from_str::<AgentMeta>(&text).ok())
        else {
            continue;
        };
        if !active {
            continue;
        }
        let status = if read_tail(&log)?.says_blocked() {
            SessionStatus::Blocked
        } else {
            SessionStatus::Running
        };
        agents.push((id, meta.description, status));
    }
    Ok(agents)
}

/// Files of `folder` ending in `suffix`, none when the folder doesn't exist.
fn json_files(folder: &Path, suffix: &str) -> Result<Option<Vec<PathBuf>>, SessionError> {
    let read_error = |source| SessionError::Read {
        path: folder.to_path_buf(),
        source,
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(read_error(error)),
    };
    let paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()
        .map_err(read_error)?;
    Ok(Some(
        paths
            .into_iter()
            .filter(|path| path.to_string_lossy().ends_with(suffix))
            .collect(),
    ))
}

fn read_tail(path: &Path) -> Result<Transcript, SessionError> {
    Transcript::tail(path).map_err(|source| SessionError::Read {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::AllAlive;

    fn now_ms() -> anyhow::Result<u128> {
        Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())
    }

    fn session_file(home: &Path, status: &str, updated_ms: u128) -> anyhow::Result<()> {
        fs::create_dir_all(home.join("sessions"))?;
        fs::write(
            home.join("sessions/42.json"),
            format!(
                r#"{{"pid": 42, "sessionId": "abc", "cwd": "/wt/10-x", "name": "wa-code #10", "status": "{status}", "statusUpdatedAt": {updated_ms}}}"#
            ),
        )?;
        Ok(())
    }

    fn list(home: &Path) -> anyhow::Result<Vec<Session>> {
        Ok(SessionsSource::new(home, Arc::new(AllAlive)).list(|_| PathBuf::from("/repo"))?)
    }

    #[test]
    fn a_busy_session_runs_in_its_project() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        assert_eq!(
            list(home.path())?,
            vec![Session {
                id: SessionId("abc".to_owned()),
                title: "wa-code #10".to_owned(),
                status: SessionStatus::Running,
                pid: 42,
                project: PathBuf::from("/repo"),
            }]
        );
        Ok(())
    }

    #[test]
    fn a_session_idle_for_days_is_left_out() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "idle", 0)?;
        assert_eq!(list(home.path())?, Vec::new());
        Ok(())
    }

    #[test]
    fn an_active_agent_shows_with_its_description() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let agents = transcript::folder(home.path(), Path::new("/wt/10-x")).join("abc/subagents");
        fs::create_dir_all(&agents)?;
        fs::write(
            agents.join("a1.meta.json"),
            r#"{"description": "Code #10"}"#,
        )?;
        fs::write(agents.join("a1.jsonl"), "")?;
        let titles: Vec<_> = list(home.path())?
            .into_iter()
            .map(|session| session.title)
            .collect();
        assert_eq!(
            titles,
            vec!["Code #10".to_owned(), "wa-code #10".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn no_sessions_folder_means_no_session() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        assert_eq!(list(home.path())?, Vec::new());
        Ok(())
    }
}
