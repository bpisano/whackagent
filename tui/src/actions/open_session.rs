use ratatui::layout::Size;

use super::{
    FocusError,
    background::{self, CLAUDE},
    terminal_tab,
};
use crate::{
    domain::SessionTarget,
    sources::{RunError, Runner},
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
    /// `claude --bg` started it but named no job to attach.
    #[error("claude --bg n'a donné aucune session à ouvrir")]
    NoJob,
    /// `claude attach` could not run inside the TUI.
    #[error("{0}")]
    Terminal(#[from] PtyError),
}

/// Where the user went.
pub enum Opened {
    /// The session's tab, in front.
    Focused,
    /// The session's background job, attached inside the TUI.
    Embedded {
        /// The job `claude attach` took.
        job: String,
        /// `claude attach <job>`, running.
        terminal: PtySession,
    },
}

/// Takes the user to `target`: focuses its tab through `runner`, else attaches its background
/// job in a pseudo-terminal of `size`, started first with `claude --bg` when none runs.
///
/// # Errors
/// [`OpenError`] when the tab can't be focused, `claude --bg` fails or `claude attach` can't
/// start.
pub fn open(target: &SessionTarget, runner: &dyn Runner, size: Size) -> Result<Opened, OpenError> {
    let Some(job) = background_job(target, runner)? else {
        return Ok(Opened::Focused);
    };
    let terminal = PtySession::spawn(CLAUDE, &[ATTACH, &job], size)?;
    Ok(Opened::Embedded { job, terminal })
}

/// The background job running `target`, as `claude --bg` names it for an ended or new
/// session; none for a tab, focused through `runner`.
fn background_job(
    target: &SessionTarget,
    runner: &dyn Runner,
) -> Result<Option<String>, OpenError> {
    let printed = match target {
        SessionTarget::Focus { pid } => {
            terminal_tab::focus(runner, *pid)?;
            return Ok(None);
        }
        SessionTarget::Attach { job } => return Ok(Some(job.clone())),
        SessionTarget::Resume { session, cwd } => background::resume(runner, session, cwd),
        SessionTarget::Start { command, cwd } => background::start(runner, command, cwd),
    }
    .map_err(OpenError::Background)?;
    background::job_of(&printed).ok_or(OpenError::NoJob).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::SessionId, sources::testing::FakeRunner};
    use std::path::PathBuf;

    /// What `claude --bg` prints for a job `46d122f0`.
    const BACKGROUNDED: &str = "backgrounded · 46d122f0\n  claude attach 46d122f0    open in this terminal\n";

    #[test]
    fn a_background_session_is_attached_as_it_runs() -> anyhow::Result<()> {
        let runner = FakeRunner::answering("");
        let target = SessionTarget::Attach {
            job: "110c2922".to_owned(),
        };
        assert_eq!(
            background_job(&target, &runner)?,
            Some("110c2922".to_owned())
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
            background_job(&target, &runner)?,
            Some("46d122f0".to_owned())
        );
        assert_eq!(
            runner.calls(),
            ["claude --bg --resume 110c2922-255f-49cb-9c75-8b2407466e53 @ /wt/14"]
        );
        Ok(())
    }

    #[test]
    fn a_new_session_runs_the_skill_in_the_background_and_attaches_its_job() -> anyhow::Result<()>
    {
        let runner = FakeRunner::answering(BACKGROUNDED);
        let target = SessionTarget::Start {
            command: "/wa-code #14".to_owned(),
            cwd: PathBuf::from("/repo"),
        };
        assert_eq!(
            background_job(&target, &runner)?,
            Some("46d122f0".to_owned())
        );
        assert_eq!(runner.calls(), ["claude --bg /wa-code #14 @ /repo"]);
        Ok(())
    }

    #[test]
    fn a_start_that_names_no_job_says_so() {
        let target = SessionTarget::Start {
            command: "/wa-code #14".to_owned(),
            cwd: PathBuf::from("/repo"),
        };
        assert!(matches!(
            background_job(&target, &FakeRunner::answering("{}")),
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
            command: "/wa-code #14".to_owned(),
            cwd: PathBuf::from("/repo"),
        };
        assert!(matches!(
            background_job(&target, &runner),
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
            background_job(&SessionTarget::Focus { pid: 42 }, &runner)?,
            None
        );
        assert!(runner.calls().iter().all(|call| !call.starts_with(CLAUDE)));
        Ok(())
    }
}
