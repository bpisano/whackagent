use ratatui::layout::Size;

use super::{
    FocusError, LaunchError, WorkspaceLauncher,
    background::{self, CLAUDE},
    terminal_tab,
};
use crate::{
    domain::{JobId, SessionTarget, TaskKey},
    sources::{JournalError, RunError, Runner},
    terminal::{PtyError, PtySession},
};

const ATTACH: &str = "attach";

/// A session that could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Its tab could not be brought to the front.
    #[error("{0}")]
    Focus(#[from] FocusError),
    /// `claude --bg` could not start it in the background.
    #[error("claude --bg a échoué : {0}")]
    Background(#[source] RunError),
    /// Its workspace could not be written.
    #[error("journal des workspaces : {0}")]
    Journal(#[from] JournalError),
    /// `claude --bg` started it but named no job to attach.
    #[error("claude --bg n'a donné aucune session à ouvrir")]
    NoJob,
    /// `claude attach` could not run inside the TUI.
    #[error(transparent)]
    Terminal(#[from] PtyError),
}

impl From<LaunchError> for OpenError {
    fn from(error: LaunchError) -> Self {
        match error {
            LaunchError::Journal(error) => Self::Journal(error),
            LaunchError::Run(error) => Self::Background(error),
        }
    }
}

/// `claude attach <job>` in a pseudo-terminal of `size`, inside the TUI. `wake` runs as
/// [`PtySession::spawn`] says.
///
/// # Errors
/// [`OpenError::Terminal`] when `claude attach` can't start.
pub fn attach(
    job: &JobId,
    size: Size,
    wake: impl Fn() + Send + 'static,
) -> Result<PtySession, OpenError> {
    Ok(PtySession::spawn(
        CLAUDE,
        &[ATTACH, job.as_str()],
        size,
        wake,
    )?)
}

/// The background job running `target`, as `claude --bg` names it for an ended or new
/// session; none for a tab, focused through `runner`. A new session starts in a new workspace of
/// `launcher` holding `tasks`, an ended one resumes in its own. Slow: `claude --bg` waits for
/// its session to start.
///
/// # Errors
/// [`OpenError`] when the tab can't be focused, the workspace journal can't be written or
/// `claude --bg` fails.
pub fn background_job(
    target: &SessionTarget,
    tasks: &[TaskKey],
    launcher: &WorkspaceLauncher,
    runner: &dyn Runner,
) -> Result<Option<JobId>, OpenError> {
    let printed = match target {
        SessionTarget::Focus { pid } => {
            terminal_tab::focus(runner, *pid)?;
            return Ok(None);
        }
        SessionTarget::Attach { job } => {
            launcher.reopen(job)?;
            return Ok(Some(job.clone()));
        }
        SessionTarget::Unknown => return Ok(None),
        SessionTarget::Resume { session, cwd } => launcher.resume(&session.job(), |workspace| {
            background::resume(runner, session, cwd, workspace)
        }),
        SessionTarget::Start { cwd, prompt: None } => launcher.start(cwd, "", tasks, |workspace| {
            background::start_idle(runner, cwd, workspace)
        }),
        SessionTarget::Start {
            cwd,
            prompt: Some(prompt),
        } => launcher.start(cwd, prompt, tasks, |workspace| {
            background::start(runner, prompt, cwd, workspace)
        }),
    }?;
    background::job_of(&printed)
        .ok_or(OpenError::NoJob)
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::SessionId, sources::testing::FakeRunner};
    use std::path::PathBuf;

    /// What `claude --bg` prints for a job `46d122f0`.
    const BACKGROUNDED: &str =
        "backgrounded · 46d122f0\n  claude attach 46d122f0    open in this terminal\n";

    /// Opens `target` outside any workspace.
    fn open(target: &SessionTarget, runner: &FakeRunner) -> Result<Option<JobId>, OpenError> {
        background_job(target, &[], &WorkspaceLauncher::default(), runner)
    }

    #[test]
    fn a_background_session_is_attached_as_it_runs() -> anyhow::Result<()> {
        let runner = FakeRunner::answering("");
        let target = SessionTarget::Attach {
            job: SessionId("110c2922".to_owned()).job(),
        };
        assert_eq!(
            open(&target, &runner)?,
            Some(SessionId("110c2922".to_owned()).job())
        );
        assert_eq!(runner.calls(), Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn an_ended_session_is_resumed_in_the_background_where_it_ran() -> anyhow::Result<()> {
        let runner = FakeRunner::answering(BACKGROUNDED);
        let target = SessionTarget::Resume {
            session: SessionId("110c2922-255f-49cb-9c75-8b2407466e53".to_owned()),
            cwd: PathBuf::from("/wt/14"),
        };
        assert_eq!(
            open(&target, &runner)?,
            Some(SessionId("46d122f0".to_owned()).job())
        );
        assert_eq!(
            runner.calls(),
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} --resume 110c2922-255f-49cb-9c75-8b2407466e53 @ /wt/14"#
            ]
        );
        Ok(())
    }

    #[test]
    fn a_new_session_starts_idle_in_the_background_and_attaches_its_job() -> anyhow::Result<()> {
        let runner = FakeRunner::answering(BACKGROUNDED);
        let target = SessionTarget::Start {
            cwd: PathBuf::from("/repo"),
            prompt: None,
        };
        assert_eq!(
            open(&target, &runner)?,
            Some(SessionId("46d122f0".to_owned()).job())
        );
        assert_eq!(
            runner.calls(),
            [r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} @ /repo"#]
        );
        Ok(())
    }

    #[test]
    fn a_new_session_with_a_prompt_starts_running_it() -> anyhow::Result<()> {
        let runner = FakeRunner::answering(BACKGROUNDED);
        let target = SessionTarget::Start {
            cwd: PathBuf::from("/repo"),
            prompt: Some("/wa-task #12".to_owned()),
        };
        assert_eq!(
            open(&target, &runner)?,
            Some(SessionId("46d122f0".to_owned()).job())
        );
        assert_eq!(
            runner.calls(),
            [r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-task #12 @ /repo"#]
        );
        Ok(())
    }

    #[test]
    fn a_start_that_names_no_job_says_so() {
        let target = SessionTarget::Start {
            cwd: PathBuf::from("/repo"),
            prompt: None,
        };
        assert!(matches!(
            open(&target, &FakeRunner::answering("{}")),
            Err(OpenError::NoJob)
        ));
    }

    #[test]
    fn a_failed_background_start_says_why() {
        let runner = FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from(CLAUDE),
            stderr: "not logged in".to_owned(),
        });
        let target = SessionTarget::Start {
            cwd: PathBuf::from("/repo"),
            prompt: None,
        };
        assert!(matches!(
            open(&target, &runner),
            Err(OpenError::Background(_))
        ));
    }

    #[test]
    fn a_tab_is_focused_without_claude() -> anyhow::Result<()> {
        let runner = FakeRunner::with(|command| {
            Ok(if command.starts_with("ps ") {
                "ttys004\n".to_owned()
            } else {
                "ok\n".to_owned()
            })
        });
        assert_eq!(
            open(&SessionTarget::Focus { pid: 42 }, &runner)?,
            None
        );
        assert!(runner.calls().iter().all(|call| !call.starts_with(CLAUDE)));
        Ok(())
    }
}
