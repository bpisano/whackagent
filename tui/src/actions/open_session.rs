use std::{iter, path::Path};

use ratatui::layout::Size;
use uuid::Uuid;

use super::{FocusError, iterm};
use crate::{
    domain::{SessionId, SessionTarget},
    sources::{RunError, Runner},
    terminal::{PtyError, PtySession},
};

const CLAUDE: &str = "claude";
const ATTACH: &str = "attach";
const BACKGROUND: &str = "--bg";

/// A session that could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Its tab could not be brought to the front.
    #[error("onglet introuvable : {0}")]
    Focus(#[from] FocusError),
    /// `claude --bg` could not start it in the background.
    #[error("claude --bg a échoué : {0}")]
    Background(#[source] RunError),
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

/// The background job running `target`; none for a tab, focused through `runner`. An ended
/// session continues in the background under its id, a new one starts under an id picked here:
/// either way its job is known without reading what `claude --bg` prints.
fn background_job(
    target: &SessionTarget,
    runner: &dyn Runner,
) -> Result<Option<String>, OpenError> {
    let (session, args, cwd) = match target {
        SessionTarget::Focus { pid } => {
            iterm::focus(runner, *pid)?;
            return Ok(None);
        }
        SessionTarget::Attach { job } => return Ok(Some(job.clone())),
        SessionTarget::Resume { session, cwd } => (
            session.clone(),
            vec!["--resume".to_owned(), session.0.clone()],
            cwd,
        ),
        SessionTarget::Start { command, cwd } => {
            let session = SessionId(Uuid::new_v4().to_string());
            let args = vec![
                "--session-id".to_owned(),
                session.0.clone(),
                command.clone(),
            ];
            (session, args, cwd)
        }
    };
    let args: Vec<&str> = iter::once(BACKGROUND)
        .chain(args.iter().map(String::as_str))
        .collect();
    runner
        .run(Path::new(CLAUDE), &args, cwd)
        .map_err(OpenError::Background)?;
    Ok(Some(session.job().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::FakeRunner;
    use std::path::PathBuf;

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
        let runner = FakeRunner::answering("110c2922\n");
        let target = SessionTarget::Resume {
            session: SessionId("110c2922-255f-49cb-9c75-8b2407466e53".to_owned()),
            cwd: PathBuf::from("/wt/14"),
        };
        assert_eq!(
            background_job(&target, &runner)?,
            Some("110c2922".to_owned())
        );
        assert_eq!(
            runner.calls(),
            ["claude --bg --resume 110c2922-255f-49cb-9c75-8b2407466e53 @ /wt/14"]
        );
        Ok(())
    }

    #[test]
    fn a_new_session_runs_the_skill_in_the_background_under_a_known_id() -> anyhow::Result<()> {
        let runner = FakeRunner::answering("started\n");
        let target = SessionTarget::Start {
            command: "/wa-code #14".to_owned(),
            cwd: PathBuf::from("/repo"),
        };
        let job = background_job(&target, &runner)?;
        let calls = runner.calls();
        let session = calls
            .first()
            .and_then(|call| call.strip_prefix("claude --bg --session-id "))
            .and_then(|rest| rest.strip_suffix(" /wa-code #14 @ /repo"))
            .unwrap_or_default();
        assert!(Uuid::parse_str(session).is_ok(), "{calls:?}");
        assert_eq!(job.as_deref(), session.get(..8));
        Ok(())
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
