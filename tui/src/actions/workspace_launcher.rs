use std::{collections::BTreeSet, path::Path};

use super::background;
use crate::{
    domain::{JobId, JournalEvent, TaskKey, WorkspaceId},
    sources::{JournalError, RunError, WorkspaceJournal},
};

/// A session that did not start in its workspace.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    /// The workspace journal could not be read or written.
    #[error("journal des workspaces : {0}")]
    Journal(#[from] JournalError),
    /// `claude --bg` failed.
    #[error(transparent)]
    Run(#[from] RunError),
}

/// Starts each session of the TUI in a workspace, written in the journal. Without a journal,
/// the default, sessions start outside any workspace.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceLauncher {
    journal: Option<WorkspaceJournal>,
    busy: BTreeSet<JobId>,
}

impl WorkspaceLauncher {
    /// Writes to `journal`.
    #[must_use]
    pub const fn new(journal: WorkspaceJournal) -> Self {
        Self {
            journal: Some(journal),
            busy: BTreeSet::new(),
        }
    }

    /// The same, knowing that the sessions of the `busy` jobs work or wait on the user: their
    /// workspaces are never absorbed.
    #[must_use]
    pub fn seeing(&self, busy: BTreeSet<JobId>) -> Self {
        Self {
            journal: self.journal.clone(),
            busy,
        }
    }

    /// Runs `claude` in a new workspace for `command` on `tasks` of `project`: the launch is
    /// written first, the tasks move once the session started. What `claude` printed.
    pub(super) fn start(
        &self,
        project: &Path,
        command: &str,
        tasks: &[TaskKey],
        claude: impl FnOnce(Option<&WorkspaceId>) -> Result<String, RunError>,
    ) -> Result<String, LaunchError> {
        let Some(journal) = &self.journal else {
            return Ok(claude(None)?);
        };
        let opening = journal.write(|workspaces| {
            let opening = workspaces.opening(project, command, tasks);
            (vec![opening.launch.clone()], opening)
        })?;
        let printed = match claude(Some(&opening.id)) {
            Ok(printed) => printed,
            Err(error) => {
                let ws = opening.id;
                // The failed start is what the user must read, not the journal's trouble.
                journal
                    .write(|_| (vec![JournalEvent::Archive { ws }], ()))
                    .ok();
                return Err(error.into());
            }
        };
        let job = background::job_of(&printed);
        journal.write(|workspaces| {
            let events = workspaces.started(&opening, job.as_ref(), &self.busy);
            (events, ())
        })?;
        Ok(printed)
    }

    /// Runs `claude` resuming the ended conversation of `job`, in its workspace. What `claude`
    /// printed.
    pub(super) fn resume(
        &self,
        job: &JobId,
        claude: impl FnOnce(Option<&WorkspaceId>) -> Result<String, RunError>,
    ) -> Result<String, LaunchError> {
        let Some(journal) = &self.journal else {
            return Ok(claude(None)?);
        };
        let workspace = journal.read()?.workspace_of_job(job).cloned();
        let printed = claude(workspace.as_ref())?;
        let new_job = background::job_of(&printed);
        journal.write(|workspaces| (workspaces.reopened(job, new_job.as_ref()), ()))?;
        Ok(printed)
    }

    /// Writes `events` about a change of task states already made, or refused.
    pub(super) fn note(&self, events: Vec<JournalEvent>) -> Result<(), JournalError> {
        match &self.journal {
            Some(journal) if !events.is_empty() => journal.write(|_| (events, ())),
            _ => Ok(()),
        }
    }

    /// Notes that the conversation running as `job` was reopened.
    pub(super) fn reopen(&self, job: &JobId) -> Result<(), JournalError> {
        let Some(journal) = &self.journal else {
            return Ok(());
        };
        // Most conversations write nothing: the journal is left unlocked for them.
        if journal.read()?.reopened(job, None).is_empty() {
            return Ok(());
        }
        journal.write(|workspaces| (workspaces.reopened(job, None), ()))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Write, path::PathBuf};

    use anyhow::Context;

    use super::*;
    use crate::{
        actions::background_job,
        domain::{SessionId, SessionKind, SessionTarget, TaskId, Workspaces},
        sources::testing::FakeRunner,
    };

    const PROJECT: &str = "/repo";

    /// A journal in a temp folder, and the launcher writing it.
    struct Journal {
        _folder: tempfile::TempDir,
        path: PathBuf,
        launcher: WorkspaceLauncher,
    }

    impl Journal {
        fn new() -> anyhow::Result<Self> {
            let folder = tempfile::tempdir()?;
            let path = folder.path().join("workspaces.jsonl");
            let launcher = WorkspaceLauncher::new(WorkspaceJournal::new(&path));
            Ok(Self {
                _folder: folder,
                path,
                launcher,
            })
        }

        fn workspaces(&self) -> anyhow::Result<Workspaces> {
            Ok(WorkspaceJournal::new(&self.path).read()?)
        }

        /// Starts `/wa-code` on `task` as the job `job`, the `busy` jobs working.
        fn code(&self, task: u32, job: &str, busy: &[&str]) -> anyhow::Result<()> {
            let busy = busy.iter().map(|job| job_id(job)).collect();
            self.launcher.seeing(busy).start(
                Path::new(PROJECT),
                "/wa-code",
                &[key(task)],
                |_| Ok(started(job)),
            )?;
            Ok(())
        }

        /// A claim a board script writes in `ws`.
        fn claim(&self, ws: &str, task: u32) -> anyhow::Result<()> {
            let mut file = fs::File::options().append(true).open(&self.path)?;
            let line =
                format!(r#"{{"event":"claim","ws":"{ws}","task":{task},"to":"coding"}}"#);
            Ok(writeln!(file, "{line}")?)
        }
    }

    /// What `claude --bg` prints for the job `job`.
    fn started(job: &str) -> String {
        format!("backgrounded · {job}\n  claude attach {job}    open in this terminal\n")
    }

    fn key(number: u32) -> TaskKey {
        TaskKey::Number(TaskId(number))
    }

    fn job_id(job: &str) -> JobId {
        SessionId(job.to_owned()).job()
    }

    fn id(ws: &str) -> WorkspaceId {
        WorkspaceId(ws.to_owned())
    }

    fn held<'a>(workspaces: &'a Workspaces, ws: &str) -> anyhow::Result<&'a [TaskKey]> {
        Ok(&workspaces
            .get(&id(ws))
            .with_context(|| format!("no {ws}"))?
            .tasks)
    }

    #[test]
    fn the_launch_is_written_before_claude_starts_with_its_id() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal
            .launcher
            .start(Path::new(PROJECT), "", &[], |ws| {
                let written = fs::read_to_string(&journal.path).unwrap_or_default();
                assert!(written.contains(r#""event":"launch""#), "{written}");
                assert_eq!(ws, Some(&id("W1")));
                Ok(started("aaaaaaaa"))
            })?;
        let workspaces = journal.workspaces()?;
        assert_eq!(
            workspaces.workspace_of_job(&job_id("aaaaaaaa")),
            Some(&id("W1"))
        );
        let w1 = workspaces.get(&id("W1")).context("no W1")?;
        assert_eq!((w1.kind, w1.tasks.len()), (SessionKind::Request, 0));
        Ok(())
    }

    #[test]
    fn several_tasks_launched_together_share_one_workspace() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.launcher.start(
            Path::new(PROJECT),
            "/wa-autopilot #42,#43",
            &[key(42), key(43)],
            |_| Ok(started("aaaaaaaa")),
        )?;
        let workspaces = journal.workspaces()?;
        assert_eq!(workspaces.iter().count(), 1);
        assert_eq!(held(&workspaces, "W1")?, [key(42), key(43)]);
        assert_eq!(
            workspaces.get(&id("W1")).map(|w1| w1.kind),
            Some(SessionKind::Code)
        );
        Ok(())
    }

    #[test]
    fn an_idle_workspace_left_without_a_task_is_absorbed() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        journal.code(42, "bbbbbbbb", &[])?;
        let workspaces = journal.workspaces()?;
        assert_eq!(held(&workspaces, "W2")?, [key(42)]);
        let w1 = workspaces.get(&id("W1")).context("no W1")?;
        assert!(w1.archived);
        assert_eq!(w1.absorbed_into, Some(id("W2")));
        Ok(())
    }

    #[test]
    fn a_busy_workspace_or_one_with_other_tasks_stays() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        journal.code(42, "bbbbbbbb", &["aaaaaaaa"])?;
        journal.claim("W2", 43)?;
        journal.code(42, "cccccccc", &[])?;
        let workspaces = journal.workspaces()?;
        for ws in ["W1", "W2"] {
            let workspace = workspaces.get(&id(ws)).context("no workspace")?;
            assert!(!workspace.archived, "{ws}");
        }
        assert_eq!(held(&workspaces, "W2")?, [key(43)]);
        assert_eq!(held(&workspaces, "W3")?, [key(42)]);
        Ok(())
    }

    #[test]
    fn a_failed_start_leaves_the_task_where_it_was() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        let failed = journal.launcher.start(
            Path::new(PROJECT),
            "/wa-code",
            &[key(42)],
            |_| {
                Err(RunError::Failed {
                    program: PathBuf::from("claude"),
                    stderr: "not logged in".to_owned(),
                })
            },
        );
        assert!(matches!(failed, Err(LaunchError::Run(_))));
        let workspaces = journal.workspaces()?;
        assert_eq!(held(&workspaces, "W1")?, [key(42)]);
        assert!(workspaces.get(&id("W2")).context("no W2")?.archived);
        Ok(())
    }

    #[test]
    fn reopening_an_absorbed_conversation_adds_a_reprise_to_the_one_that_took_it()
    -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        journal.code(42, "bbbbbbbb", &[])?;
        let attach = SessionTarget::Attach {
            job: job_id("aaaaaaaa"),
        };
        let runner = FakeRunner::answering("");
        background_job(&attach, &[], &journal.launcher, &runner)?;
        background_job(&attach, &[], &journal.launcher, &runner)?;
        journal.claim("W1", 43)?;
        let workspaces = journal.workspaces()?;
        let w2 = workspaces.get(&id("W2")).context("no W2")?;
        let commands: Vec<&str> = w2.timeline.iter().map(|run| run.command.as_str()).collect();
        assert_eq!(commands, ["/wa-code", "reprise"]);
        assert_eq!(w2.timeline[1].resumed, Some(id("W1")));
        assert_eq!(held(&workspaces, "W2")?, [key(42), key(43)]);
        Ok(())
    }

    #[test]
    fn a_resumed_conversation_keeps_its_workspace() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        let runner = FakeRunner::answering(&started("bbbbbbbb"));
        let target = SessionTarget::Resume {
            session: SessionId("aaaaaaaa-1d2e".to_owned()),
            cwd: PathBuf::from("/wt/42"),
        };
        background_job(&target, &[], &journal.launcher, &runner)?;
        assert!(runner.calls()[0].contains(r#""env":{"WA_WORKSPACE":"W1"}"#));
        let workspaces = journal.workspaces()?;
        assert_eq!(
            workspaces.workspace_of_job(&job_id("bbbbbbbb")),
            Some(&id("W1"))
        );
        assert_eq!(workspaces.get(&id("W1")).map(|w1| w1.timeline.len()), Some(1));
        Ok(())
    }
}
