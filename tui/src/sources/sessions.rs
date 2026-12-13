use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use serde::Deserialize;

use super::{
    Processes,
    transcript::{self, Transcript, TranscriptScan},
};
use crate::domain::{
    AutopilotProgress, CommandRun, JobId, RECENTS_KEPT, Running, Session, SessionId, SessionKind,
    SessionStatus, TitleSource, command_name,
};

const AGENT_ACTIVE: Duration = Duration::from_mins(10);
const TRANSCRIPT: &str = ".jsonl";
const AGENT_TRANSCRIPT: &str = "agent-";
const AGENT_META: &str = ".meta.json";
const IMPLEMENTER: &str = "wa-implementer";
const AUTOPILOT: &str = "wa-autopilot";
const BACKGROUND: &str = "bg";

/// A session file of `~/.claude/sessions`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    pid: u32,
    session_id: SessionId,
    cwd: PathBuf,
    #[serde(default)]
    status: String,
    #[serde(default)]
    kind: String,
    #[serde(skip)]
    modified: Option<SystemTime>,
}

impl SessionFile {
    fn running(&self) -> Running {
        match self.job() {
            Some(job) => Running::Background { job },
            None => Running::Terminal { pid: self.pid },
        }
    }

    /// The id `claude attach` takes, none for a session in a terminal tab.
    fn job(&self) -> Option<JobId> {
        (self.kind == BACKGROUND).then(|| self.session_id.job())
    }
}

/// The meta file of an agent a session runs.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentMeta {
    #[serde(default)]
    description: String,
    #[serde(default)]
    agent_type: Option<String>,
    #[serde(default)]
    finished: Option<bool>,
}

impl AgentMeta {
    /// Whether the agent still works: as its meta says, else as its transcript moving lately.
    fn is_running(&self, active: bool) -> bool {
        self.finished.map_or(active, |finished| !finished)
    }
}

/// An implementer a session ran: when its meta file was last written, and whether it finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Implementer {
    written: SystemTime,
    finished: bool,
}

/// What a session's agents folder holds: agents active now, oldest first, with when their meta
/// was written; every implementer it ran.
#[derive(Debug, Default)]
struct Agents {
    active: Vec<(Option<SystemTime>, (String, String, SessionStatus))>,
    implementers: Vec<Implementer>,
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

/// The session an ended transcript tells, as of when it was last written.
#[derive(Clone)]
struct EndedTranscript {
    modified: SystemTime,
    session: Option<Session>,
}

/// Running Claude sessions and their active agents, then the sessions ended lately, from
/// `~/.claude`.
#[derive(Clone)]
pub struct SessionsSource {
    claude_home: PathBuf,
    processes: Arc<dyn Processes>,
    scans: HashMap<PathBuf, TranscriptScan>,
    ended: HashMap<PathBuf, EndedTranscript>,
}

impl SessionsSource {
    /// Reads sessions under `claude_home`, keeping those whose process `processes` says is alive.
    #[must_use]
    pub fn new(claude_home: impl Into<PathBuf>, processes: Arc<dyn Processes>) -> Self {
        Self {
            claude_home: claude_home.into(),
            processes,
            scans: HashMap::new(),
            ended: HashMap::new(),
        }
    }

    /// Live sessions, then the agents each one runs, then the sessions that ended in the last
    /// days, in the project `project_of` maps a cwd to.
    ///
    /// # Errors
    /// [`SessionError::Read`] when the sessions folder or a transcript can't be read.
    pub fn list(
        &mut self,
        mut project_of: impl FnMut(&Path) -> PathBuf,
    ) -> Result<Vec<Session>, SessionError> {
        let now = SystemTime::now();
        let mut sessions = Vec::new();
        let mut scanned = HashSet::new();
        let mut live = HashSet::new();
        for file in self.session_files()? {
            if !self.processes.is_alive(file.pid) {
                continue;
            }
            live.insert(file.session_id.clone());
            let project = project_of(&file.cwd);
            let folder = transcript::folder(&self.claude_home, &file.cwd);
            let transcript_path = folder.join(format!("{}.jsonl", file.session_id.0));
            let transcript = read_tail(&transcript_path)?;
            let status = status_of(&file.status, &transcript);
            let agents = agents(&folder.join(&file.session_id.0).join("subagents"), now)?;
            let last_active = modified(&transcript_path).or(file.modified);
            let long_idle = last_active.is_some_and(|at| is_old(at, now));
            if status == SessionStatus::Idle && agents.active.is_empty() && long_idle {
                continue;
            }
            let job = file.job();
            let scan = self.scan(&transcript_path)?;
            scanned.insert(transcript_path.clone());
            let (title, title_source) = match scan.title() {
                Some(title) => (title.to_owned(), TitleSource::Conversation),
                None => (folder_name(&file.cwd), TitleSource::Folder),
            };
            let kind = SessionKind::of_command(scan.first_command());
            let runs_autopilot = scan
                .command()
                .is_some_and(|command| command.ends_with(AUTOPILOT));
            let autopilot = autopilot(&agents.implementers).filter(|_| runs_autopilot);
            sessions.extend(
                agents
                    .active
                    .into_iter()
                    .map(|(_, (id, title, status))| Session {
                        id: SessionId(id),
                        title,
                        title_source: TitleSource::Conversation,
                        status,
                        pid: file.pid,
                        project: project.clone(),
                        cwd: file.cwd.clone(),
                        autopilot: None,
                        job: job.clone(),
                        parent: Some(file.session_id.clone()),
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
                    }),
            );
            sessions.push(Session {
                id: file.session_id,
                title,
                title_source,
                status: match (status, autopilot) {
                    (SessionStatus::Idle, Some(_)) => SessionStatus::Running,
                    (SessionStatus::Idle, None)
                    | (
                        SessionStatus::Question | SessionStatus::Blocked | SessionStatus::Running,
                        _,
                    ) => status,
                },
                pid: file.pid,
                project,
                cwd: file.cwd,
                autopilot,
                job,
                parent: None,
                last_active,
                kind,
                command: scan.first_command().map(short_command),
                request: scan.request().map(str::to_owned),
                runs: runs_of(scan),
                asked: scan.asked(),
                last_message: transcript.last_message(),
                question: transcript.question(),
                ended: false,
                named_tasks: scan.tasks().to_vec(),
            });
        }
        self.scans.retain(|path, _| scanned.contains(path));
        sessions.extend(self.ended(&live, now)?.into_iter().map(|session| Session {
            project: project_of(&session.cwd),
            ..session
        }));
        Ok(sessions)
    }

    /// The sessions not in `live` whose transcript moved in the last [`RECENTS_KEPT`], as of `now`.
    /// An ended session's transcript no longer changes: each is read once. One that can't be
    /// read, deleted mid-list say, is left out rather than failing the live sessions with it.
    fn ended(
        &mut self,
        live: &HashSet<SessionId>,
        now: SystemTime,
    ) -> Result<Vec<Session>, SessionError> {
        let Some(folders) = paths_ending(&self.claude_home.join("projects"), "")? else {
            self.ended.clear();
            return Ok(Vec::new());
        };
        let mut read = HashMap::new();
        for folder in folders.iter().filter(|folder| folder.is_dir()) {
            let Ok(Some(paths)) = paths_ending(folder, TRANSCRIPT) else {
                continue;
            };
            for path in paths {
                let Some(id) = path
                    .file_name()
                    .and_then(|name| name.to_str()?.strip_suffix(TRANSCRIPT))
                    .filter(|id| !id.starts_with(AGENT_TRANSCRIPT))
                    .map(|id| SessionId(id.to_owned()))
                else {
                    continue;
                };
                let Some(modified) = modified(&path).filter(|at| !is_old(*at, now)) else {
                    continue;
                };
                if live.contains(&id) {
                    continue;
                }
                let ended = match self.ended.remove(&path) {
                    Some(known) if known.modified == modified => known,
                    _ => {
                        let Ok(session) = ended_session(&path, id, modified) else {
                            continue;
                        };
                        EndedTranscript { modified, session }
                    }
                };
                read.insert(path, ended);
            }
        }
        self.ended = read;
        Ok(self
            .ended
            .values()
            .filter_map(|ended| ended.session.clone())
            .collect())
    }

    /// Every session whose process still runs here, idle for days or not, and how it runs.
    ///
    /// # Errors
    /// [`SessionError::Read`] when the sessions folder can't be read.
    pub fn running(&self) -> Result<HashMap<SessionId, Running>, SessionError> {
        Ok(self
            .session_files()?
            .into_iter()
            .filter(|file| self.processes.is_alive(file.pid))
            .map(|file| {
                let running = file.running();
                (file.session_id, running)
            })
            .collect())
    }

    /// The session of the background `job`, none before Claude writes its session file.
    ///
    /// # Errors
    /// [`SessionError::Read`] when the sessions folder can't be read.
    pub fn of_job(&self, job: &JobId) -> Result<Option<SessionId>, SessionError> {
        Ok(self
            .session_files()?
            .into_iter()
            .find(|file| file.job().as_ref() == Some(job))
            .map(|file| file.session_id))
    }

    /// What the transcript at `path` says about its conversation, read since the last list.
    fn scan(&mut self, path: &Path) -> Result<&TranscriptScan, SessionError> {
        self.scans
            .entry(path.to_path_buf())
            .or_default()
            .update(path)
            .map_err(|source| SessionError::Read {
                path: path.to_path_buf(),
                source,
            })
    }

    fn session_files(&self) -> Result<Vec<SessionFile>, SessionError> {
        let folder = self.claude_home.join("sessions");
        let Some(paths) = paths_ending(&folder, ".json")? else {
            return Ok(Vec::new());
        };
        Ok(paths
            .iter()
            .filter_map(|path| {
                let text = fs::read_to_string(path).ok()?;
                let file: SessionFile = serde_json::from_str(&text).ok()?;
                Some(SessionFile {
                    modified: modified(path),
                    ..file
                })
            })
            .collect())
    }
}

/// The session `id` whose transcript at `path` was last written at `modified`, its process
/// ended. None when its turns name no folder.
fn ended_session(
    path: &Path,
    id: SessionId,
    modified: SystemTime,
) -> Result<Option<Session>, SessionError> {
    let transcript = read_tail(path)?;
    let Some(cwd) = transcript.cwd() else {
        return Ok(None);
    };
    let mut scan = TranscriptScan::default();
    let scan = scan.update(path).map_err(|source| SessionError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let (title, title_source) = match scan.title() {
        Some(title) => (title.to_owned(), TitleSource::Conversation),
        None => (folder_name(&cwd), TitleSource::Folder),
    };
    Ok(Some(Session {
        id,
        title,
        title_source,
        status: status_of("", &transcript),
        pid: 0,
        project: cwd.clone(),
        cwd,
        job: None,
        autopilot: None,
        parent: None,
        last_active: Some(modified),
        kind: SessionKind::of_command(scan.first_command()),
        command: scan.first_command().map(short_command),
        request: scan.request().map(str::to_owned),
        runs: runs_of(scan),
        asked: scan.asked(),
        last_message: transcript.last_message(),
        question: transcript.question(),
        ended: true,
        named_tasks: scan.tasks().to_vec(),
    }))
}

/// The slash `command` as the user knows it: `/whackagent:wa-code` → `/wa-code`.
fn short_command(command: &str) -> String {
    format!("/{}", command_name(command))
}

/// The slash commands `scan` read, plugin prefix left out.
fn runs_of(scan: &TranscriptScan) -> Vec<CommandRun> {
    scan.runs()
        .iter()
        .map(|run| CommandRun {
            command: short_command(&run.command),
            ..run.clone()
        })
        .collect()
}

/// Whether `at` is longer ago than a session shows, as of `now`.
fn is_old(at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(at).is_ok_and(|age| age > RECENTS_KEPT)
}

/// When `path` last changed, none when it can't be told.
fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The last folder of `cwd`, what a session without a title yet is called by.
fn folder_name(cwd: &Path) -> String {
    cwd.file_name()
        .unwrap_or(cwd.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// `waiting` or a question in the transcript → question; `BLOCKED` → blocked; `idle` or none →
/// idle; any other status (`busy`, `shell`…) → running, so a status Claude adds later never hides
/// a session at work.
fn status_of(claude_status: &str, transcript: &Transcript) -> SessionStatus {
    if claude_status == "waiting" || transcript.asks_user() {
        SessionStatus::Question
    } else if transcript.says_blocked() {
        SessionStatus::Blocked
    } else if matches!(claude_status, "idle" | "") {
        SessionStatus::Idle
    } else {
        SessionStatus::Running
    }
}

/// Agents not finished whose transcript moved in the last minutes, `(id, description, status)`,
/// and every implementer the session ran.
fn agents(folder: &Path, now: SystemTime) -> Result<Agents, SessionError> {
    let Some(metas) = paths_ending(folder, AGENT_META)? else {
        return Ok(Agents::default());
    };
    let mut agents = Agents::default();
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
        let written = fs::metadata(&meta)
            .and_then(|metadata| metadata.modified())
            .ok();
        let Some(meta) = fs::read_to_string(&meta)
            .ok()
            .and_then(|text| serde_json::from_str::<AgentMeta>(&text).ok())
        else {
            continue;
        };
        if let Some(written) = written
            && meta
                .agent_type
                .as_deref()
                .is_some_and(|agent_type| agent_type.ends_with(IMPLEMENTER))
        {
            agents.implementers.push(Implementer {
                written,
                finished: !meta.is_running(active),
            });
        }
        if !meta.is_running(active) {
            continue;
        }
        let status = if read_tail(&log)?.says_blocked() {
            SessionStatus::Blocked
        } else {
            SessionStatus::Running
        };
        agents
            .active
            .push((written, (id, meta.description, status)));
    }
    agents.active.sort_by_key(|(written, _)| *written);
    Ok(agents)
}

/// The batch of a session coding several tasks at once, none when fewer than two implementers
/// run together. The batch starts with its oldest implementer still running: implementers that
/// finished before it belong to an earlier run.
fn autopilot(implementers: &[Implementer]) -> Option<AutopilotProgress> {
    let start = implementers
        .iter()
        .filter(|implementer| !implementer.finished)
        .map(|implementer| implementer.written)
        .min()?;
    let batch: Vec<&Implementer> = implementers
        .iter()
        .filter(|implementer| implementer.written >= start)
        .collect();
    (batch.len() > 1).then(|| AutopilotProgress {
        done: batch
            .iter()
            .filter(|implementer| implementer.finished)
            .count(),
        total: batch.len(),
        since: start,
    })
}

/// Entries of `folder` ending in `suffix`, none when the folder doesn't exist.
fn paths_ending(folder: &Path, suffix: &str) -> Result<Option<Vec<PathBuf>>, SessionError> {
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
    use std::time::UNIX_EPOCH;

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
    fn a_background_job_names_its_session() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("sessions"))?;
        fs::write(
            home.path().join("sessions/7.json"),
            r#"{"pid": 7, "sessionId": "bf7a0cc4-1d2e-4f5a", "cwd": "/repo", "kind": "bg"}"#,
        )?;
        let source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        assert_eq!(
            source.of_job(&SessionId("bf7a0cc4".to_owned()).job())?,
            Some(SessionId("bf7a0cc4-1d2e-4f5a".to_owned()))
        );
        assert_eq!(
            source.of_job(&SessionId("c0fb7be2".to_owned()).job())?,
            None
        );
        Ok(())
    }

    #[test]
    fn an_ended_session_drops_its_transcript_scan() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let mut source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(source.scans.len(), 1);
        fs::remove_file(home.path().join("sessions/42.json"))?;
        source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(source.scans.len(), 0);
        Ok(())
    }

    fn ended_transcript(home: &Path, age: Duration) -> anyhow::Result<()> {
        let folder = transcript::folder(home, Path::new("/repo"));
        fs::create_dir_all(&folder)?;
        let path = folder.join("e1.jsonl");
        fs::write(
            &path,
            concat!(
                r#"{"type":"user","cwd":"/repo","message":{"content":"<command-name>/whackagent:wa-task</command-name>"}}"#,
                "\n",
                r#"{"type":"ai-title","aiTitle":"Add TUI inbox","sessionId":"e1"}"#,
                "\n",
                r#"{"type":"assistant","cwd":"/repo","message":{"content":[{"type":"text","text":"Does a thread stay while it waits?"}]}}"#,
                "\n",
            ),
        )?;
        fs::File::options()
            .append(true)
            .open(path)?
            .set_modified(SystemTime::now() - age)?;
        Ok(())
    }

    #[test]
    fn an_ended_session_shows_from_its_transcript() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        ended_transcript(home.path(), Duration::from_hours(30))?;
        let sessions = list(home.path())?;
        let [session] = sessions.as_slice() else {
            anyhow::bail!("expected one session, got {sessions:?}");
        };
        assert_eq!(session.title, "Add TUI inbox");
        assert_eq!(session.kind, SessionKind::Grill);
        assert_eq!(session.status, SessionStatus::Question);
        assert_eq!(
            session.question.as_deref(),
            Some("Does a thread stay while it waits?")
        );
        assert!(session.ended);
        Ok(())
    }

    #[test]
    fn an_unreadable_ended_transcript_leaves_the_others() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        ended_transcript(home.path(), Duration::from_hours(30))?;
        fs::create_dir(transcript::folder(home.path(), Path::new("/repo")).join("e2.jsonl"))?;
        let sessions = list(home.path())?;
        let [session] = sessions.as_slice() else {
            anyhow::bail!("expected one session, got {sessions:?}");
        };
        assert_eq!(session.id, SessionId("e1".to_owned()));
        Ok(())
    }

    #[test]
    fn a_session_ended_8_days_ago_is_left_out() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        ended_transcript(home.path(), Duration::from_hours(8 * 24))?;
        assert_eq!(list(home.path())?, Vec::new());
        Ok(())
    }

    #[test]
    fn a_session_shows_its_conversation_title() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let folder = transcript::folder(home.path(), Path::new("/wt/10-x"));
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join("abc.jsonl"),
            "{\"type\":\"ai-title\",\"aiTitle\":\"Wa-autopilot TUI\",\"sessionId\":\"abc\"}\n",
        )?;
        let titles: Vec<_> = list(home.path())?
            .into_iter()
            .map(|session| session.title)
            .collect();
        assert_eq!(titles, vec!["Wa-autopilot TUI".to_owned()]);
        Ok(())
    }

    #[test]
    fn a_busy_session_runs_in_its_project() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        assert_eq!(
            list(home.path())?,
            vec![Session {
                id: SessionId("abc".to_owned()),
                title: "10-x".to_owned(),
                title_source: TitleSource::Folder,
                status: SessionStatus::Running,
                pid: 42,
                project: PathBuf::from("/repo"),
                cwd: PathBuf::from("/wt/10-x"),
                autopilot: None,
                job: None,
                parent: None,
                last_active: modified(&home.path().join("sessions/42.json")),
                kind: SessionKind::Request,
                command: None,
                request: None,
                runs: Vec::new(),
                asked: Vec::new(),
                last_message: None,
                question: None,
                ended: false,
                named_tasks: Vec::new(),
            }]
        );
        Ok(())
    }

    fn statuses_after(status: &str, quiet: Duration) -> anyhow::Result<Vec<SessionStatus>> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), status, 0)?;
        let folder = transcript::folder(home.path(), Path::new("/wt/10-x"));
        fs::create_dir_all(&folder)?;
        let transcript = folder.join("abc.jsonl");
        fs::write(&transcript, "")?;
        for path in [home.path().join("sessions/42.json"), transcript] {
            fs::File::options()
                .append(true)
                .open(path)?
                .set_modified(SystemTime::now() - quiet)?;
        }
        Ok(list(home.path())?
            .into_iter()
            .map(|session| session.status)
            .collect())
    }

    #[test]
    fn a_session_idle_for_6_days_shows() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("idle", Duration::from_hours(6 * 24))?,
            vec![SessionStatus::Idle]
        );
        Ok(())
    }

    #[test]
    fn a_session_idle_for_8_days_is_left_out() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("idle", Duration::from_hours(8 * 24))?,
            Vec::new()
        );
        Ok(())
    }

    #[test]
    fn a_session_at_work_shows_however_quiet() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("busy", Duration::from_hours(5 * 24))?,
            vec![SessionStatus::Running]
        );
        Ok(())
    }

    #[test]
    fn a_session_running_a_shell_command_runs() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("shell", Duration::from_mins(1))?,
            vec![SessionStatus::Running]
        );
        Ok(())
    }

    #[test]
    fn a_session_with_an_unknown_status_runs() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("compacting", Duration::from_mins(1))?,
            vec![SessionStatus::Running]
        );
        Ok(())
    }

    #[test]
    fn a_session_with_an_empty_status_is_idle() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("", Duration::from_mins(1))?,
            vec![SessionStatus::Idle]
        );
        Ok(())
    }

    #[test]
    fn a_session_without_a_status_field_is_idle() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("sessions"))?;
        fs::write(
            home.path().join("sessions/42.json"),
            r#"{"pid": 42, "sessionId": "abc", "cwd": "/wt/10-x"}"#,
        )?;
        let statuses: Vec<_> = list(home.path())?
            .into_iter()
            .map(|session| session.status)
            .collect();
        assert_eq!(statuses, vec![SessionStatus::Idle]);
        Ok(())
    }

    #[test]
    fn a_waiting_session_asks_a_question() -> anyhow::Result<()> {
        assert_eq!(
            statuses_after("waiting", Duration::from_mins(1))?,
            vec![SessionStatus::Question]
        );
        Ok(())
    }

    struct AllEnded;

    impl Processes for AllEnded {
        fn is_alive(&self, _: u32) -> bool {
            false
        }
    }

    #[test]
    fn an_ended_session_is_left_out() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "idle", now_ms()?)?;
        let sessions = SessionsSource::new(home.path(), Arc::new(AllEnded))
            .list(|_| PathBuf::from("/repo"))?;
        assert_eq!(sessions, Vec::new());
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
            .map(|session| (session.title, session.parent))
            .collect();
        assert_eq!(
            titles,
            vec![
                ("Code #10".to_owned(), Some(SessionId("abc".to_owned()))),
                ("10-x".to_owned(), None)
            ]
        );
        Ok(())
    }

    #[test]
    fn agents_come_oldest_first() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let agents = transcript::folder(home.path(), Path::new("/wt/10-x")).join("abc/subagents");
        fs::create_dir_all(&agents)?;
        for (id, minutes) in [("b", 1), ("a", 5)] {
            let meta = agents.join(format!("{id}.meta.json"));
            fs::write(&meta, format!(r#"{{"description": "Code {id}"}}"#))?;
            fs::write(agents.join(format!("{id}.jsonl")), "")?;
            fs::File::options()
                .append(true)
                .open(&meta)?
                .set_modified(SystemTime::now() - Duration::from_mins(minutes))?;
        }
        let titles: Vec<_> = list(home.path())?
            .into_iter()
            .map(|session| session.title)
            .collect();
        assert_eq!(titles, vec!["Code a", "Code b", "10-x"]);
        Ok(())
    }

    fn agent_titles(meta: &str, age: Duration) -> anyhow::Result<Vec<String>> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let agents = transcript::folder(home.path(), Path::new("/wt/10-x")).join("abc/subagents");
        fs::create_dir_all(&agents)?;
        fs::write(agents.join("a1.meta.json"), meta)?;
        let at = SystemTime::now() - age;
        for file in ["a1.meta.json", "a1.jsonl"] {
            fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(agents.join(file))?
                .set_modified(at)?;
        }
        Ok(list(home.path())?
            .into_iter()
            .map(|session| session.title)
            .collect())
    }

    #[test]
    fn a_finished_agent_is_left_out_however_recent() -> anyhow::Result<()> {
        let meta = r#"{"description": "Implement #13", "finished": true}"#;
        assert_eq!(
            agent_titles(meta, Duration::from_mins(1))?,
            vec!["10-x".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn an_unfinished_agent_that_moved_lately_runs() -> anyhow::Result<()> {
        let meta = r#"{"description": "Implement #13", "finished": false}"#;
        assert_eq!(
            agent_titles(meta, Duration::from_mins(1))?,
            vec!["Implement #13".to_owned(), "10-x".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn an_agent_quiet_for_long_is_left_out() -> anyhow::Result<()> {
        let meta = r#"{"description": "Implement #13"}"#;
        assert_eq!(
            agent_titles(meta, Duration::from_mins(20))?,
            vec!["10-x".to_owned()]
        );
        Ok(())
    }

    fn implementers_under(command: &str, finished: &[bool]) -> anyhow::Result<Vec<Session>> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "idle", now_ms()?)?;
        let folder = transcript::folder(home.path(), Path::new("/wt/10-x"));
        let agents = folder.join("abc/subagents");
        fs::create_dir_all(&agents)?;
        fs::write(
            folder.join("abc.jsonl"),
            format!(
                r#"{{"type":"user","message":{{"content":"<command-name>{command}</command-name>"}}}}
"#
            ),
        )?;
        for (index, finished) in finished.iter().enumerate() {
            fs::write(
                agents.join(format!("a{index}.meta.json")),
                format!(
                    r#"{{"agentType": "whackagent:wa-implementer", "description": "Code a{index}", "finished": {finished}}}"#
                ),
            )?;
            fs::write(agents.join(format!("a{index}.jsonl")), "")?;
        }
        list(home.path())
    }

    #[test]
    fn an_autopilot_shows_its_progress_over_its_agents() -> anyhow::Result<()> {
        let sessions = implementers_under("/whackagent:wa-autopilot", &[false, false, true])?;
        assert_eq!(
            sessions
                .iter()
                .map(|session| (
                    session.status,
                    session
                        .autopilot
                        .map(|progress| (progress.done, progress.total)),
                    session.parent.is_some()
                ))
                .collect::<Vec<_>>(),
            vec![
                (SessionStatus::Running, None, true),
                (SessionStatus::Running, None, true),
                (SessionStatus::Running, Some((1, 3)), false),
            ]
        );
        Ok(())
    }

    #[test]
    fn implementers_run_one_by_one_outside_an_autopilot() -> anyhow::Result<()> {
        let sessions = implementers_under("/whackagent:wa-feedback", &[false, true])?;
        assert_eq!(
            sessions
                .iter()
                .map(|session| (session.title.as_str(), session.status, session.autopilot))
                .collect::<Vec<_>>(),
            vec![
                ("Code a0", SessionStatus::Running, None),
                ("10-x", SessionStatus::Idle, None),
            ]
        );
        Ok(())
    }

    fn implementer(minutes: u64, finished: bool) -> Implementer {
        Implementer {
            written: UNIX_EPOCH + Duration::from_mins(minutes),
            finished,
        }
    }

    #[test]
    fn one_implementer_is_no_autopilot() {
        assert_eq!(autopilot(&[implementer(1, false)]), None);
    }

    #[test]
    fn implementers_all_finished_are_no_autopilot() {
        assert_eq!(
            autopilot(&[implementer(1, true), implementer(2, true)]),
            None
        );
    }

    #[test]
    fn implementers_finished_before_the_batch_are_left_out() {
        assert_eq!(
            autopilot(&[
                implementer(1, true),
                implementer(5, false),
                implementer(5, false),
                implementer(9, true),
            ]),
            Some(AutopilotProgress {
                done: 1,
                total: 3,
                since: UNIX_EPOCH + Duration::from_mins(5),
            })
        );
    }

    #[test]
    fn a_session_idle_for_days_still_runs() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "idle", 0)?;
        let running = SessionsSource::new(home.path(), Arc::new(AllAlive)).running()?;
        assert_eq!(
            running.get(&SessionId("abc".to_owned())),
            Some(&Running::Terminal { pid: 42 })
        );
        Ok(())
    }

    #[test]
    fn a_background_session_runs_in_the_background() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("sessions"))?;
        fs::write(
            home.path().join("sessions/7.json"),
            r#"{"pid": 7, "sessionId": "bg", "cwd": "/wt", "kind": "bg"}"#,
        )?;
        let running = SessionsSource::new(home.path(), Arc::new(AllAlive)).running()?;
        assert_eq!(
            running.get(&SessionId("bg".to_owned())),
            Some(&Running::Background {
                job: SessionId("bg".to_owned()).job()
            })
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
