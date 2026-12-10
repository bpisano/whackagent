use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime},
};

use crate::{
    domain::{JobId, LinkEvent, LockPhase, Running, SessionLink, TaskId, TaskKey},
    sources::{LinksError, LinksSource, SessionError, SessionsSource},
};

/// How long Claude may take to write the session file of a job it started.
const SESSION_WAIT: Duration = Duration::from_secs(10);
const SESSION_POLL: Duration = Duration::from_millis(200);

/// A background job the TUI started for a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobLink {
    /// The project's main checkout.
    pub project: PathBuf,
    /// The task it was started for.
    pub task: TaskId,
    /// The job `claude --bg` named.
    pub job: JobId,
    /// Where it runs.
    pub cwd: PathBuf,
}

/// A job that could not be linked to its task.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// The session files could not be read.
    #[error("lecture des sessions Claude : {0}")]
    Sessions(#[from] SessionError),
    /// The links file could not be written.
    #[error("{0}")]
    Links(#[from] LinksError),
    /// Claude wrote no session file for the job in time.
    #[error("aucune session Claude pour le job {0}")]
    NoSession(JobId),
}

/// Links jobs to their tasks where the board hook links sessions: ↵ on the task finds the job
/// again after a restart, the inbox names it after the task.
#[derive(Clone)]
pub struct JobLinker {
    sessions: SessionsSource,
    links: LinksSource,
}

impl JobLinker {
    /// Reads job sessions from `sessions`, writes links to `links`.
    #[must_use]
    pub const fn new(sessions: SessionsSource, links: LinksSource) -> Self {
        Self { sessions, links }
    }

    /// Records `job` once Claude names its session, blocking until then.
    ///
    /// # Errors
    /// [`LinkError`] when the session never shows up or the link can't be written.
    pub fn link(&self, job: &JobLink) -> Result<(), LinkError> {
        self.link_within(job, SESSION_WAIT)
    }

    fn link_within(&self, job: &JobLink, wait: Duration) -> Result<(), LinkError> {
        let deadline = Instant::now() + wait;
        let session = loop {
            if let Some(session) = self.sessions.of_job(&job.job)? {
                break session;
            }
            if Instant::now() >= deadline {
                return Err(LinkError::NoSession(job.job.clone()));
            }
            thread::sleep(SESSION_POLL);
        };
        let link = SessionLink {
            task: TaskKey::Number(job.task),
            session,
            agent: None,
            phase: LockPhase::Coding,
            event: LinkEvent::Open,
            change: None,
            cwd: job.cwd.clone(),
            at: SystemTime::now(),
            running: Some(Running::Background {
                job: job.job.clone(),
            }),
        };
        Ok(self.links.record(&job.project, job.task, &link)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::SessionId, sources::testing::AllAlive};
    use std::{collections::HashMap, fs, path::Path, sync::Arc};

    fn job() -> JobLink {
        JobLink {
            project: PathBuf::from("/repo"),
            task: TaskId(14),
            job: SessionId("bf7a0cc4".to_owned()).job(),
            cwd: PathBuf::from("/repo"),
        }
    }

    fn linker(home: &Path) -> JobLinker {
        JobLinker::new(
            SessionsSource::new(home.join(".claude"), Arc::new(AllAlive)),
            LinksSource::in_home(home),
        )
    }

    #[test]
    fn a_started_job_is_linked_to_its_task_by_session() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let sessions = home.path().join(".claude/sessions");
        fs::create_dir_all(&sessions)?;
        fs::write(
            sessions.join("7.json"),
            r#"{"pid": 7, "sessionId": "bf7a0cc4-1d2e", "cwd": "/repo", "kind": "bg"}"#,
        )?;
        linker(home.path()).link_within(&job(), Duration::ZERO)?;
        let links = LinksSource::in_home(home.path()).list(&HashMap::new())?;
        let link = links
            .get(Path::new("/repo"))
            .and_then(|links| links.first());
        assert_eq!(
            link.map(|link| (&link.task, &link.session, link.event)),
            Some((
                &TaskKey::Number(TaskId(14)),
                &SessionId("bf7a0cc4-1d2e".to_owned()),
                LinkEvent::Open
            ))
        );
        Ok(())
    }

    #[test]
    fn a_job_claude_never_names_says_so() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        assert!(matches!(
            linker(home.path()).link_within(&job(), Duration::ZERO),
            Err(LinkError::NoSession(_))
        ));
        Ok(())
    }
}
