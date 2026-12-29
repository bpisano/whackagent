use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use serde::Deserialize;

use super::{
    Processes,
    file_cache::FileCache,
    transcript::{self, Transcript, TranscriptScan},
};
use crate::domain::{
    AutopilotProgress, JobId, Session, SessionId, SessionKind, SessionStatus, TitleSource,
    command_name,
};

const AGENT_ACTIVE: Duration = Duration::from_mins(10);
/// How long an ended session stays listed.
const ENDED_KEPT: Duration = Duration::from_hours(7 * 24);
/// How long the ended sessions are kept as listed while no live one ends.
const ENDED_READ_EVERY: Duration = Duration::from_secs(10);
const TRANSCRIPT: &str = ".jsonl";
const AGENT_TRANSCRIPT: &str = "agent-";
const AGENT_META: &str = ".meta.json";
const IMPLEMENTER: &str = "wa-implementer";
const AUTOPILOT: &str = "wa-autopilot";
const BACKGROUND: &str = "bg";

/// A session file of `~/.claude/sessions`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    pid: u32,
    session_id: SessionId,
    cwd: PathBuf,
    #[serde(default)]
    status: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    job_id: Option<JobId>,
    #[serde(skip)]
    modified: Option<SystemTime>,
}

impl SessionFile {
    /// The id `claude attach` takes, none for a session in a terminal tab. `/clear` changes the
    /// session's id, not its job's.
    fn job(&self) -> Option<JobId> {
        (self.kind == BACKGROUND)
            .then(|| self.job_id.clone().unwrap_or_else(|| self.session_id.job()))
    }
}

/// The meta file of an agent a session runs.
#[derive(Debug, Clone, Deserialize)]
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

/// What the last turns of a transcript say, kept in place of the turns themselves.
#[derive(Debug, Clone, Default)]
struct TailFacts {
    asks_user: bool,
    says_blocked: bool,
    last_message: Option<String>,
    question: Option<String>,
}

impl TailFacts {
    fn of(transcript: &Transcript) -> Self {
        Self {
            asks_user: transcript.asks_user(),
            says_blocked: transcript.says_blocked(),
            last_message: transcript.last_message(),
            question: transcript.question(),
        }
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
    /// When the ended sessions were last listed, and which ones were live then.
    ended_listed: Option<(Instant, HashSet<SessionId>)>,
    files: FileCache<Option<SessionFile>>,
    metas: FileCache<Option<AgentMeta>>,
    tails: FileCache<TailFacts>,
    ended_reads: usize,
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
            ended_listed: None,
            files: FileCache::default(),
            metas: FileCache::default(),
            tails: FileCache::default(),
            ended_reads: 0,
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
            let tail = self.tails.get(&transcript_path, read_tail_facts)?.clone();
            let status = status_of(&file.status, &tail);
            let agents = agents(
                &folder.join(&file.session_id.0).join("subagents"),
                now,
                &mut self.metas,
                &mut self.tails,
            )?;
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
                asked: scan.asked(),
                last_message: tail.last_message,
                question: tail.question,
                ended: false,
                named_tasks: scan.tasks().to_vec(),
            });
        }
        self.scans.retain(|path, _| scanned.contains(path));
        self.metas.sweep();
        self.tails.sweep();
        sessions.extend(self.ended(&live, now)?.into_iter().map(|session| Session {
            project: project_of(&session.cwd),
            ..session
        }));
        Ok(sessions)
    }

    /// The sessions not in `live` whose transcript moved in the last [`ENDED_KEPT`], as of `now`,
    /// the last active first.
    /// An ended session's transcript no longer changes: each is read once. One that can't be
    /// read, deleted mid-list say, is left out rather than failing the live sessions with it.
    fn ended(
        &mut self,
        live: &HashSet<SessionId>,
        now: SystemTime,
    ) -> Result<Vec<Session>, SessionError> {
        let fresh = self
            .ended_listed
            .as_ref()
            .is_some_and(|(at, then)| at.elapsed() < ENDED_READ_EVERY && then == live);
        if !fresh {
            self.read_ended(live, now)?;
            self.ended_listed = Some((Instant::now(), live.clone()));
        }
        let mut sessions: Vec<Session> = self
            .ended
            .values()
            .filter_map(|ended| ended.session.clone())
            .collect();
        // The same list every time, whatever order the map gives: one unchanged redraws nothing.
        sessions.sort_by(|a, b| {
            (b.last_active.cmp(&a.last_active)).then_with(|| a.id.0.cmp(&b.id.0))
        });
        Ok(sessions)
    }

    /// Reads the transcripts [`Self::ended`] lists.
    fn read_ended(
        &mut self,
        live: &HashSet<SessionId>,
        now: SystemTime,
    ) -> Result<(), SessionError> {
        let Some(folders) = paths_ending(&self.claude_home.join("projects"), "")? else {
            self.ended.clear();
            return Ok(());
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
                        self.ended_reads += 1;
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
        Ok(())
    }

    /// Files parsed since this source was made: a scan with nothing changed adds none.
    #[must_use]
    pub fn parses(&self) -> usize {
        self.files.parses() + self.metas.parses() + self.tails.parses() + self.ended_reads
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

    fn session_paths(&self) -> Result<Vec<PathBuf>, SessionError> {
        let folder = self.claude_home.join("sessions");
        Ok(paths_ending(&folder, ".json")?.unwrap_or_default())
    }

    fn session_files(&mut self) -> Result<Vec<SessionFile>, SessionError> {
        let mut files = Vec::new();
        for path in self.session_paths()? {
            // One that can't be read now is left out of this list alone.
            if let Ok(file) = self.files.get(&path, read_session_file) {
                files.extend(file.clone());
            }
        }
        self.files.sweep();
        Ok(files)
    }
}

/// The session file at `path`, none when its text is no session.
fn read_session_file(path: &Path) -> io::Result<Option<SessionFile>> {
    let text = fs::read(path)?;
    Ok(serde_json::from_slice(&text)
        .ok()
        .map(|file: SessionFile| SessionFile {
            modified: modified(path),
            ..file
        }))
}

/// The agent meta file at `path`, none when its text is no agent meta.
fn read_agent_meta(path: &Path) -> io::Result<Option<AgentMeta>> {
    Ok(serde_json::from_slice(&fs::read(path)?).ok())
}

fn read_tail_facts(path: &Path) -> Result<TailFacts, SessionError> {
    read_tail(path).map(|transcript| TailFacts::of(&transcript))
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
        status: status_of("", &TailFacts::of(&transcript)),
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

/// Whether `at` is longer ago than a session shows, as of `now`.
fn is_old(at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(at).is_ok_and(|age| age > ENDED_KEPT)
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
fn status_of(claude_status: &str, tail: &TailFacts) -> SessionStatus {
    if claude_status == "waiting" || tail.asks_user {
        SessionStatus::Question
    } else if tail.says_blocked {
        SessionStatus::Blocked
    } else if matches!(claude_status, "idle" | "") {
        SessionStatus::Idle
    } else {
        SessionStatus::Running
    }
}

/// Agents not finished whose transcript moved in the last minutes, `(id, description, status)`,
/// and every implementer the session ran.
fn agents(
    folder: &Path,
    now: SystemTime,
    metas: &mut FileCache<Option<AgentMeta>>,
    tails: &mut FileCache<TailFacts>,
) -> Result<Agents, SessionError> {
    let Some(paths) = paths_ending(folder, AGENT_META)? else {
        return Ok(Agents::default());
    };
    let mut agents = Agents::default();
    for meta in paths {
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
        // One that can't be read now is left out of this list alone.
        let Ok(Some(meta)) = metas.get(&meta, read_agent_meta).cloned() else {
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
        let status = if tails.get(&log, read_tail_facts)?.says_blocked {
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
    use std::{io::Write, time::UNIX_EPOCH};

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

    /// Fifty live sessions, each running one agent.
    fn fixture_50(home: &Path) -> anyhow::Result<()> {
        const LINE: &str =
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Je code."}]}}"#;
        fs::create_dir_all(home.join("sessions"))?;
        for i in 0..50 {
            fs::write(
                home.join(format!("sessions/{i}.json")),
                format!(
                    r#"{{"pid": {i}, "sessionId": "s{i}", "cwd": "/wt/{i}", "status": "busy"}}"#
                ),
            )?;
            let folder = transcript::folder(home, Path::new(&format!("/wt/{i}")));
            let agents = folder.join(format!("s{i}/subagents"));
            fs::create_dir_all(&agents)?;
            fs::write(folder.join(format!("s{i}.jsonl")), format!("{LINE}\n"))?;
            fs::write(
                agents.join(format!("agent-a{i}.meta.json")),
                r#"{"description": "d", "agentType": "wa-implementer"}"#,
            )?;
            fs::write(
                agents.join(format!("agent-a{i}.jsonl")),
                format!("{LINE}\n"),
            )?;
        }
        Ok(())
    }

    #[test]
    fn an_unchanged_scan_parses_nothing() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fixture_50(home.path())?;
        let mut source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        let first = source.list(|_| PathBuf::from("/repo"))?;
        let before = source.parses();
        let second = source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(source.parses(), before);
        assert_eq!(first.len(), 100);
        assert_eq!(second, first);
        Ok(())
    }

    #[test]
    fn ended_sessions_keep_their_order_the_last_active_first() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let folder = transcript::folder(home.path(), Path::new("/repo"));
        fs::create_dir_all(&folder)?;
        let now = SystemTime::now();
        for (id, minutes) in [("c", 5), ("a", 9), ("e", 5), ("b", 1), ("d", 7)] {
            let path = folder.join(format!("{id}.jsonl"));
            fs::write(&path, "{\"type\":\"user\",\"cwd\":\"/repo\"}\n")?;
            fs::File::options()
                .write(true)
                .open(&path)?
                .set_modified(now - Duration::from_mins(minutes))?;
        }
        // Each source has its own map, in its own order.
        for _ in 0..5 {
            let ids: Vec<String> = list(home.path())?
                .into_iter()
                .map(|session| session.id.0)
                .collect();
            assert_eq!(ids, ["b", "c", "e", "d", "a"]);
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_could_not_be_read_once_is_read_again() -> anyhow::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir()?;
        fixture_50(home.path())?;
        let closed = [
            home.path().join("sessions/7.json"),
            transcript::folder(home.path(), Path::new("/wt/8"))
                .join("s8/subagents/agent-a8.meta.json"),
        ];
        let allow = |mode: u32| {
            closed
                .iter()
                .try_for_each(|path| fs::set_permissions(path, fs::Permissions::from_mode(mode)))
        };
        let mut source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        let shown = |sessions: &[Session], id: &str| {
            sessions
                .iter()
                .any(|session| session.id.0 == id && !session.ended)
        };
        allow(0o000)?;
        let sessions = source.list(|_| PathBuf::from("/repo"))?;
        assert!(shown(&sessions, "s8") && !shown(&sessions, "s7"));
        assert!(!shown(&sessions, "agent-a8"));
        allow(0o644)?;
        let sessions = source.list(|_| PathBuf::from("/repo"))?;
        assert!(shown(&sessions, "s7") && shown(&sessions, "agent-a8"));
        Ok(())
    }

    #[test]
    fn a_rewritten_agent_meta_is_parsed_again() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fixture_50(home.path())?;
        let mut source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        source.list(|_| PathBuf::from("/repo"))?;
        let before = source.parses();
        fs::write(
            transcript::folder(home.path(), Path::new("/wt/0"))
                .join("s0/subagents/agent-a0.meta.json"),
            r#"{"description": "d", "agentType": "wa-implementer", "finished": true}"#,
        )?;
        let sessions = source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(source.parses(), before + 1);
        assert!(sessions.iter().all(|session| session.id.0 != "agent-a0"));
        Ok(())
    }

    #[test]
    fn a_grown_transcript_shows_its_new_question() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        session_file(home.path(), "busy", now_ms()?)?;
        let folder = transcript::folder(home.path(), Path::new("/wt/10-x"));
        fs::create_dir_all(&folder)?;
        let path = folder.join("abc.jsonl");
        fs::write(
            &path,
            concat!(
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Je code."}]}}"#,
                "\n"
            ),
        )?;
        let mut source = SessionsSource::new(home.path(), Arc::new(AllAlive));
        let sessions = source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(sessions[0].status, SessionStatus::Running);
        writeln!(
            fs::File::options().append(true).open(&path)?,
            r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"On garde ?"}}]}}}}"#
        )?;
        let sessions = source.list(|_| PathBuf::from("/repo"))?;
        assert_eq!(sessions[0].status, SessionStatus::Question);
        assert_eq!(sessions[0].question.as_deref(), Some("On garde ?"));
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
                r#"{"type":"assistant","cwd":"/repo","message":{"content":[{"type":"text","text":"Does a workspace stay while it waits?"}]}}"#,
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
            Some("Does a workspace stay while it waits?")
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
    fn a_cleared_session_keeps_its_job() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("sessions"))?;
        fs::write(
            home.path().join("sessions/42.json"),
            r#"{"pid": 42, "sessionId": "1449302a-4f8f", "jobId": "894d6b70", "kind": "bg", "cwd": "/wt/10-x"}"#,
        )?;
        let jobs: Vec<_> = list(home.path())?
            .into_iter()
            .map(|session| session.job)
            .collect();
        assert_eq!(jobs, [Some(SessionId("894d6b70".to_owned()).job())]);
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
    fn no_sessions_folder_means_no_session() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        assert_eq!(list(home.path())?, Vec::new());
        Ok(())
    }
}
