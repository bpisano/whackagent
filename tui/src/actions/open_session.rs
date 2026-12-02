use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use super::{FocusError, iterm};
use crate::{domain::SessionTarget, sources::Runner};

const CLAUDE: &str = "claude";

/// A session that could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Its tab could not be brought to the front.
    #[error("onglet introuvable : {0}")]
    Focus(#[from] FocusError),
    /// `claude` could not start.
    #[error("claude ne démarre pas : {0}")]
    Spawn(#[source] io::Error),
    /// `claude` ended on a failure.
    #[error("claude s'est arrêté en erreur ({0})")]
    Failed(ExitStatus),
}

/// A `claude` run in this terminal.
#[derive(Debug, PartialEq, Eq)]
struct ClaudeRun<'a> {
    args: Vec<&'a str>,
    cwd: Option<&'a Path>,
}

/// Takes the user to `target`: focuses its tab through `runner`, or runs `claude` in this
/// terminal until it ends. The caller hands the terminal over first when
/// [`SessionTarget::takes_terminal`].
///
/// # Errors
/// [`OpenError`] when the tab can't be focused or `claude` can't start or fails.
pub fn open(target: &SessionTarget, runner: &dyn Runner) -> Result<(), OpenError> {
    let Some(run) = claude_run(target) else {
        if let SessionTarget::Focus { pid } = target {
            iterm::focus(runner, *pid)?;
        }
        return Ok(());
    };
    let mut command = Command::new(CLAUDE);
    command.args(&run.args);
    if let Some(cwd) = run.cwd {
        command.current_dir(cwd);
    }
    let status = command.status().map_err(OpenError::Spawn)?;
    if status.success() {
        Ok(())
    } else {
        Err(OpenError::Failed(status))
    }
}

/// The `claude` run reaching `target`, none for a tab to focus.
fn claude_run(target: &SessionTarget) -> Option<ClaudeRun<'_>> {
    let (args, cwd): (Vec<&str>, Option<&PathBuf>) = match target {
        SessionTarget::Focus { .. } => return None,
        SessionTarget::Attach { job } => (vec!["attach", job], None),
        SessionTarget::Resume { session, cwd } => (vec!["--resume", &session.0], Some(cwd)),
        SessionTarget::Start { command, cwd } => (vec![command], Some(cwd)),
    };
    Some(ClaudeRun {
        args,
        cwd: cwd.map(PathBuf::as_path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::SessionId;

    #[test]
    fn a_background_session_is_attached() {
        let target = SessionTarget::Attach {
            job: "110c2922".to_owned(),
        };
        assert_eq!(
            claude_run(&target),
            Some(ClaudeRun {
                args: vec!["attach", "110c2922"],
                cwd: None,
            })
        );
    }

    #[test]
    fn an_ended_session_is_resumed_where_it_ran() {
        let target = SessionTarget::Resume {
            session: SessionId("s1".to_owned()),
            cwd: PathBuf::from("/wt/14"),
        };
        assert_eq!(
            claude_run(&target),
            Some(ClaudeRun {
                args: vec!["--resume", "s1"],
                cwd: Some(Path::new("/wt/14")),
            })
        );
    }

    #[test]
    fn a_new_session_runs_the_skill_in_the_project() {
        let target = SessionTarget::Start {
            command: "/wa-code #14".to_owned(),
            cwd: PathBuf::from("/repo"),
        };
        assert_eq!(
            claude_run(&target),
            Some(ClaudeRun {
                args: vec!["/wa-code #14"],
                cwd: Some(Path::new("/repo")),
            })
        );
    }

    #[test]
    fn a_tab_is_focused_without_claude() {
        assert_eq!(claude_run(&SessionTarget::Focus { pid: 42 }), None);
    }
}
