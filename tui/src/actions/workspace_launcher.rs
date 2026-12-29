use std::path::{Path, PathBuf};

use super::background;
use crate::{
    domain::{Conversations, JobId, JournalEvent, Session, TaskKey, WorkspaceId, Workspaces},
    sources::{JournalError, RunError, Runner, WorkspaceJournal},
};

/// Where Claude keeps a folder per background job, in its home.
const JOBS: &str = "jobs";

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
    claude_home: PathBuf,
    seen: Conversations,
}

/// The idle conversation a command goes to.
struct Held {
    workspace: WorkspaceId,
    session: Session,
}

impl WorkspaceLauncher {
    /// Writes to `journal`, `claude_home` being `~/.claude`.
    #[must_use]
    pub fn new(journal: WorkspaceJournal, claude_home: impl Into<PathBuf>) -> Self {
        Self {
            journal: Some(journal),
            claude_home: claude_home.into(),
            seen: Conversations::default(),
        }
    }

    /// The same, knowing the conversations `seen`: an idle one gets the commands on its tasks,
    /// the workspace of a busy one is never absorbed.
    #[must_use]
    pub fn seeing(&self, seen: Conversations) -> Self {
        Self {
            seen,
            ..self.clone()
        }
    }

    /// Runs `command` on `tasks` of `project` in the idle conversation holding them all, else in
    /// a new workspace. What `claude` printed.
    pub(super) fn run(
        &self,
        runner: &dyn Runner,
        project: &Path,
        command: &str,
        tasks: &[TaskKey],
    ) -> Result<String, LaunchError> {
        if let Some(journal) = &self.journal
            && let Some(held) = self.hold(journal, project, command, tasks)?
        {
            return self.send(journal, runner, command, &held);
        }
        self.start(project, command, tasks, |workspace| {
            background::start(runner, command, project, workspace)
        })
    }

    /// The idle conversation holding `tasks`, `command` written in its timeline at once: another
    /// one launched meanwhile finds it taken.
    fn hold(
        &self,
        journal: &WorkspaceJournal,
        project: &Path,
        command: &str,
        tasks: &[TaskKey],
    ) -> Result<Option<Held>, JournalError> {
        journal.write(|workspaces| {
            let Some((id, session)) = workspaces.idle_conversation(project, tasks, &self.seen)
            else {
                return (Vec::new(), None);
            };
            let held = Held {
                workspace: id.clone(),
                session: session.clone(),
            };
            let launch = Workspaces::launch_in(id, project, command);
            (vec![launch], Some(held))
        })
    }

    /// Sends `command` to the conversation of `held`, already in its timeline: taken back when
    /// it doesn't get there. What `claude` printed.
    fn send(
        &self,
        journal: &WorkspaceJournal,
        runner: &dyn Runner,
        command: &str,
        held: &Held,
    ) -> Result<String, LaunchError> {
        let Held { workspace, session } = held;
        let printed = match self.resume_with(runner, command, held) {
            Ok(printed) => printed,
            Err(error) => {
                let ws = workspace.clone();
                // The failed resume is what the user must read, not the journal's trouble.
                journal
                    .write(|_| (vec![JournalEvent::LaunchFailed { ws }], ()))
                    .ok();
                return Err(error.into());
            }
        };
        let job = background::job_of(&printed).unwrap_or_else(|| session.job_id());
        journal.write(|workspaces| (workspaces.sent(workspace, &job), ()))?;
        Ok(printed)
    }

    /// Continues the conversation of `held` with `command`, stopped first when it still runs:
    /// Claude resumes a running one as a copy.
    fn resume_with(
        &self,
        runner: &dyn Runner,
        command: &str,
        held: &Held,
    ) -> Result<String, RunError> {
        let Held { workspace, session } = held;
        if let Some(job) = session.job.as_ref().filter(|_| !session.ended) {
            background::stop(runner, job, &session.cwd)?;
        }
        // `/clear` gives a conversation a new id, no job of which kept any option.
        let keeps_options = self
            .claude_home
            .join(JOBS)
            .join(session.id.job().as_str())
            .is_dir();
        background::send(
            runner,
            command,
            &session.id,
            &session.cwd,
            workspace,
            keeps_options,
        )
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
            let events = workspaces.started(&opening, job.as_ref(), &self.seen.busy);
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
    use std::{
        collections::BTreeSet,
        fs,
        io::Write,
        time::{Duration, SystemTime},
    };

    use anyhow::Context;

    use super::*;
    use crate::{
        actions::background_job,
        domain::{SessionId, SessionKind, SessionStatus, SessionTarget, TaskId},
        sources::testing::FakeRunner,
    };

    const PROJECT: &str = "/repo";

    /// A journal in a temp folder, and the launcher writing it.
    struct Journal {
        folder: tempfile::TempDir,
        path: PathBuf,
        launcher: WorkspaceLauncher,
    }

    impl Journal {
        fn new() -> anyhow::Result<Self> {
            let folder = tempfile::tempdir()?;
            let path = folder.path().join("workspaces.jsonl");
            let launcher = WorkspaceLauncher::new(WorkspaceJournal::new(&path), folder.path());
            Ok(Self {
                folder,
                path,
                launcher,
            })
        }

        fn workspaces(&self) -> anyhow::Result<Workspaces> {
            Ok(WorkspaceJournal::new(&self.path).read()?)
        }

        /// Starts `/wa-code` on `task` as the job `job`, the `busy` jobs working.
        fn code(&self, task: u32, job: &str, busy: &[&str]) -> anyhow::Result<()> {
            let seen = Conversations {
                busy: busy.iter().map(|job| job_id(job)).collect(),
                ..Conversations::default()
            };
            self.launcher.seeing(seen).start(
                Path::new(PROJECT),
                "/wa-code",
                &[key(task)],
                |_| Ok(started(job)),
            )?;
            Ok(())
        }

        /// Runs `/wa-close` on `tasks` through `runner`, `sessions` being listed.
        fn close(
            &self,
            tasks: &[u32],
            sessions: Vec<Session>,
            runner: &FakeRunner,
        ) -> Result<String, LaunchError> {
            let seen = Conversations {
                busy: BTreeSet::new(),
                sessions,
            };
            let tasks: Vec<TaskKey> = tasks.iter().copied().map(key).collect();
            self.launcher
                .seeing(seen)
                .run(runner, Path::new(PROJECT), "/wa-close", &tasks)
        }

        /// The folder Claude keeps for the background `job`.
        fn keep_options(&self, job: &str) -> anyhow::Result<()> {
            Ok(fs::create_dir_all(self.folder.path().join(JOBS).join(job))?)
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

    /// The idle background session of `job`, moved since its launch.
    fn idle(job: &str) -> Session {
        Session {
            id: SessionId(format!("{job}-1d2e")),
            job: Some(job_id(job)),
            status: SessionStatus::Idle,
            last_active: Some(SystemTime::now() + Duration::from_mins(1)),
            ..Session::sample()
        }
    }

    fn commands(workspaces: &Workspaces, ws: &str) -> Vec<String> {
        workspaces.get(&id(ws)).map_or_default(|workspace| {
            let runs = workspace.timeline.iter();
            runs.map(|run| run.command.clone()).collect()
        })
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

    #[test]
    fn a_command_runs_in_the_idle_conversation_holding_its_task() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        journal.keep_options("aaaaaaaa")?;
        let runner = FakeRunner::answering(&started("aaaaaaaa"));
        journal.close(&[42], vec![idle("aaaaaaaa")], &runner)?;
        assert_eq!(
            runner.calls(),
            [
                "claude stop aaaaaaaa @ /repo",
                "claude --bg --resume aaaaaaaa-1d2e /wa-close @ /repo",
            ]
        );
        let workspaces = journal.workspaces()?;
        assert_eq!(workspaces.iter().count(), 1);
        assert_eq!(commands(&workspaces, "W1"), ["/wa-code", "/wa-close"]);
        assert_eq!(held(&workspaces, "W1")?, [key(42)]);
        let written = fs::read_to_string(&journal.path)?;
        assert_eq!(written.matches(r#""event":"move""#).count(), 1, "{written}");
        assert!(!written.contains("absorb"), "{written}");
        Ok(())
    }

    #[test]
    fn an_ended_cleared_conversation_is_told_its_workspace_again() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        let runner = FakeRunner::answering(&started("aaaaaaaa"));
        let ended = Session {
            job: None,
            ended: true,
            ..idle("aaaaaaaa")
        };
        journal.close(&[42], vec![ended], &runner)?;
        let calls = runner.calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(calls[0].contains(r#""env":{"WA_WORKSPACE":"W1"}"#), "{calls:?}");
        assert!(calls[0].contains("--resume aaaaaaaa-1d2e /wa-close"), "{calls:?}");
        Ok(())
    }

    #[test]
    fn tasks_of_two_workspaces_start_one_new_workspace() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        journal.code(43, "bbbbbbbb", &[])?;
        let runner = FakeRunner::answering(&started("cccccccc"));
        let sessions = vec![idle("aaaaaaaa"), idle("bbbbbbbb")];
        journal.close(&[42, 43], sessions, &runner)?;
        let workspaces = journal.workspaces()?;
        assert_eq!(held(&workspaces, "W3")?, [key(42), key(43)]);
        assert_eq!(runner.calls().len(), 1);
        Ok(())
    }

    #[test]
    fn a_failed_resume_leaves_the_workspace_as_it_was() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        let before = journal.workspaces()?;
        let runner = FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("claude"),
            stderr: "not logged in".to_owned(),
        });
        let failed = journal.close(&[42], vec![idle("aaaaaaaa")], &runner);
        assert!(matches!(failed, Err(LaunchError::Run(_))));
        assert_eq!(journal.workspaces()?, before);
        Ok(())
    }

    #[test]
    fn an_archived_workspace_getting_a_command_is_back_in_the_inbox() -> anyhow::Result<()> {
        let journal = Journal::new()?;
        journal.code(42, "aaaaaaaa", &[])?;
        WorkspaceJournal::new(&journal.path).archive(|_| vec![id("W1")])?;
        let runner = FakeRunner::answering(&started("aaaaaaaa"));
        journal.close(&[42], vec![idle("aaaaaaaa")], &runner)?;
        let workspaces = journal.workspaces()?;
        assert!(!workspaces.get(&id("W1")).context("no W1")?.archived);
        Ok(())
    }
}
