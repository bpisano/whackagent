use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::Deserialize;

use crate::domain::{
    AgentId, LinkEvent, LockPhase, Running, SessionId, SessionLink, TaskId, TaskKey,
};

const LINKS: &str = ".cache/whackagent/links.json";

/// `links.json`, as `scripts/board-hook` writes it.
#[derive(Debug, Default, Deserialize)]
struct LinksFile {
    #[serde(default)]
    links: Vec<Row>,
}

/// One claim or release the hook saw.
#[derive(Debug, Deserialize)]
struct Row {
    project: PathBuf,
    task: u32,
    session_id: String,
    agent_id: Option<String>,
    phase: LockPhase,
    event: LinkEvent,
    cwd: PathBuf,
    /// Seconds since the epoch.
    at: u64,
}

impl Row {
    fn into_link(self, running: &HashMap<SessionId, Running>) -> (PathBuf, SessionLink) {
        let session = SessionId(self.session_id);
        let link = SessionLink {
            task: TaskKey::Number(TaskId(self.task)),
            running: running.get(&session).cloned(),
            session,
            agent: self.agent_id.map(AgentId),
            phase: self.phase,
            event: self.event,
            cwd: self.cwd,
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(self.at),
        };
        (self.project, link)
    }
}

/// `links.json` could not be read.
#[derive(Debug, thiserror::Error)]
pub enum LinksError {
    /// The file system refused.
    #[error("reading {}", .path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file holds something else than links.
    #[error("reading the links of {}", .path.display())]
    Format {
        /// The file.
        path: PathBuf,
        /// Why.
        source: serde_json::Error,
    },
}

/// The sessions of this machine linked to tasks, read from the file the board hook writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinksSource {
    path: PathBuf,
}

impl LinksSource {
    /// The links file at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The links file in the user's cache folder, `home` being their home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(LINKS))
    }

    /// Every link by main checkout, oldest first, each told how its session runs from
    /// `running`. None before the first claim.
    ///
    /// # Errors
    /// [`LinksError`] when the file can't be read or holds something else.
    pub fn list(
        &self,
        running: &HashMap<SessionId, Running>,
    ) -> Result<BTreeMap<PathBuf, Vec<SessionLink>>, LinksError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(source) => {
                return Err(LinksError::Read {
                    path: self.path.clone(),
                    source,
                });
            }
        };
        let file: LinksFile = serde_json::from_str(&text).map_err(|source| LinksError::Format {
            path: self.path.clone(),
            source,
        })?;
        let mut links: BTreeMap<PathBuf, Vec<SessionLink>> = BTreeMap::new();
        for (project, link) in file.links.into_iter().map(|row| row.into_link(running)) {
            links.entry(project).or_default().push(link);
        }
        Ok(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Holder, Local, Lock, Machine, Mark, SessionTarget, Task, TaskState, resolve,
    };

    /// What `scripts/board-hook` wrote: a claim, then an autopilot worker's claim.
    const WRITTEN: &str = r#"{"links": [
        {"project": "/repo", "task": 14, "session_id": "s1", "agent_id": null,
         "phase": "coding", "event": "claim", "cwd": "/wt/14", "at": 1796000000},
        {"project": "/api", "task": 3, "session_id": "parent", "agent_id": "a7",
         "phase": "coding", "event": "claim", "cwd": "/wt/3", "at": 1796000100}
    ], "clears": {}}"#;

    fn written() -> anyhow::Result<(tempfile::TempDir, LinksSource)> {
        let home = tempfile::tempdir()?;
        let source = LinksSource::in_home(home.path());
        fs::create_dir_all(home.path().join(".cache/whackagent"))?;
        fs::write(home.path().join(LINKS), WRITTEN)?;
        Ok((home, source))
    }

    #[test]
    fn groups_the_links_by_project() -> anyhow::Result<()> {
        let (_home, source) = written()?;
        let links = source.list(&HashMap::new())?;
        assert_eq!(
            links.keys().collect::<Vec<_>>(),
            [Path::new("/api"), Path::new("/repo")]
        );
        assert_eq!(
            links
                .get(Path::new("/api"))
                .map(|links| links[0].agent.clone()),
            Some(Some(AgentId("a7".to_owned())))
        );
        Ok(())
    }

    #[test]
    fn a_running_session_is_told_how_it_runs() -> anyhow::Result<()> {
        let (_home, source) = written()?;
        let running = HashMap::from([(SessionId("s1".to_owned()), Running::Terminal { pid: 9 })]);
        let links = source.list(&running)?;
        assert_eq!(
            links
                .get(Path::new("/repo"))
                .map(|links| links[0].running.clone()),
            Some(Some(Running::Terminal { pid: 9 }))
        );
        Ok(())
    }

    #[test]
    fn a_tui_killed_and_relaunched_resolves_from_the_file_alone() -> anyhow::Result<()> {
        let (_home, source) = written()?;
        let links = source.list(&HashMap::new())?;
        let task = Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: Holder {
                    agent: "me-mbp:/repo".to_owned(),
                    since: SystemTime::UNIX_EPOCH,
                },
            }),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::Coding,
            )
        };
        let machine = Machine::new("me-mbp");
        let checkouts = [PathBuf::from("/repo")];
        let resolution = resolve(
            &task,
            &Local {
                machine: Some(&machine),
                checkouts: &checkouts,
                links: links.get(Path::new("/repo")).map_or(&[][..], Vec::as_slice),
                sessions: &[],
                now: SystemTime::now(),
            },
        );
        assert_eq!(resolution.mark, Some(Mark::Interrupted));
        assert_eq!(
            resolution.target,
            Some(SessionTarget::Resume {
                session: SessionId("s1".to_owned()),
                cwd: PathBuf::from("/wt/14"),
            })
        );
        Ok(())
    }

    #[test]
    fn no_file_means_no_link() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        assert!(
            LinksSource::in_home(home.path())
                .list(&HashMap::new())?
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn a_broken_file_is_an_error() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let path = home.path().join("links.json");
        fs::write(&path, "{")?;
        assert!(matches!(
            LinksSource::new(&path).list(&HashMap::new()),
            Err(LinksError::Format { .. })
        ));
        Ok(())
    }
}
