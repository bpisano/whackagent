use std::path::Path;

use crate::{
    domain::{JobId, SessionId, WorkspaceId},
    sources::{RunError, Runner},
};

/// The Claude command line.
pub(super) const CLAUDE: &str = "claude";
const BACKGROUND: &str = "--bg";
const STOP: &str = "stop";
const SETTINGS: &str = "--settings";
/// Lets a background session edit the main checkout: whackagent skills isolate code in their
/// own worktrees, and a `files` project keeps its task files in the main checkout alone.
const NO_BG_ISOLATION: &str = r#"{"worktree":{"bgIsolation":"none"}}"#;
/// Names a session's workspace to the board scripts and hook it runs. Passed in the settings: a
/// background job may not inherit the TUI's environment.
const WORKSPACE_VAR: &str = "WA_WORKSPACE";
/// `claude --bg` prints the command that opens the job: `claude attach <job>`.
const ATTACH_HINT: &str = "claude attach ";

/// Starts `command` in a background Claude session in `cwd`, in `workspace`; what `claude --bg`
/// printed.
pub(super) fn start(
    runner: &dyn Runner,
    command: &str,
    cwd: &Path,
    workspace: Option<&WorkspaceId>,
) -> Result<String, RunError> {
    run(runner, &[command], cwd, workspace)
}

/// Starts an idle background Claude session in `cwd`, in `workspace`, waiting for a first
/// prompt; what `claude --bg` printed.
pub(super) fn start_idle(
    runner: &dyn Runner,
    cwd: &Path,
    workspace: Option<&WorkspaceId>,
) -> Result<String, RunError> {
    run(runner, &[], cwd, workspace)
}

/// Continues the ended `session` in the background in `cwd`, in `workspace`; what `claude --bg`
/// printed.
pub(super) fn resume(
    runner: &dyn Runner,
    session: &SessionId,
    cwd: &Path,
    workspace: Option<&WorkspaceId>,
) -> Result<String, RunError> {
    run(runner, &["--resume", &session.0], cwd, workspace)
}

/// Continues the ended `session` in the background in `cwd`, running `command`; what
/// `claude --bg` printed. A session that ran in the background `keeps_options` it started with,
/// its workspace among them: giving any again would start a copy of it.
pub(super) fn send(
    runner: &dyn Runner,
    command: &str,
    session: &SessionId,
    cwd: &Path,
    workspace: &WorkspaceId,
    keeps_options: bool,
) -> Result<String, RunError> {
    let args = ["--resume", &session.0, command];
    if keeps_options {
        let args = [&[BACKGROUND][..], &args].concat();
        runner.run(Path::new(CLAUDE), &args, cwd)
    } else {
        run(runner, &args, cwd, Some(workspace))
    }
}

/// Stops the background `job`, its Claude process with it.
pub(super) fn stop(runner: &dyn Runner, job: &JobId, cwd: &Path) -> Result<(), RunError> {
    runner
        .run(Path::new(CLAUDE), &[STOP, job.as_str()], cwd)
        .map(drop)
}

/// The job `claude attach` takes, read from what `claude --bg` printed. Claude picks it: it
/// ignores `--session-id` with `--bg`, and a resumed session already running gets a copy.
pub(super) fn job_of(printed: &str) -> Option<JobId> {
    printed
        .lines()
        .find_map(|line| line.trim_start().strip_prefix(ATTACH_HINT))
        .and_then(|rest| rest.split_whitespace().next())
        .map(JobId::printed)
}

fn run(
    runner: &dyn Runner,
    args: &[&str],
    cwd: &Path,
    workspace: Option<&WorkspaceId>,
) -> Result<String, RunError> {
    let settings = settings(workspace);
    let args: Vec<&str> = [BACKGROUND, SETTINGS, &settings]
        .into_iter()
        .chain(args.iter().copied())
        .collect();
    runner.run(Path::new(CLAUDE), &args, cwd)
}

/// What `--settings` takes: no isolation, and the workspace in the environment when there is one.
fn settings(workspace: Option<&WorkspaceId>) -> String {
    let Some(id) = workspace else {
        return NO_BG_ISOLATION.to_owned();
    };
    let isolation = NO_BG_ISOLATION.strip_suffix('}').unwrap_or(NO_BG_ISOLATION);
    let id = serde_json::Value::from(id.0.as_str());
    format!(r#"{isolation},"env":{{"{WORKSPACE_VAR}":{id}}}}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::FakeRunner;

    /// What `claude --bg "hi"` printed with Claude Code 2.1.334.
    const STARTED: &str = "backgrounded · c0fb7be2
  claude agents             list sessions
  claude attach c0fb7be2    open in this terminal
  claude logs c0fb7be2      show recent output
  claude stop c0fb7be2      stop this session
";

    #[test]
    fn the_job_is_the_one_claude_says_to_attach() {
        assert_eq!(
            job_of(STARTED),
            Some(SessionId("c0fb7be2".to_owned()).job())
        );
    }

    #[test]
    fn every_background_start_lifts_the_isolation() -> anyhow::Result<()> {
        let runner = FakeRunner::answering(STARTED);
        let cwd = Path::new("/repo");
        start(&runner, "/wa-task", cwd, None)?;
        start_idle(&runner, cwd, None)?;
        resume(&runner, &SessionId("s1".to_owned()), cwd, None)?;
        let settings = format!("claude --bg --settings {NO_BG_ISOLATION}");
        assert_eq!(
            runner.calls(),
            [
                format!("{settings} /wa-task @ /repo"),
                format!("{settings} @ /repo"),
                format!("{settings} --resume s1 @ /repo"),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_workspace_reaches_the_session_through_its_settings() {
        assert_eq!(
            settings(Some(&WorkspaceId("W3".to_owned()))),
            r#"{"worktree":{"bgIsolation":"none"},"env":{"WA_WORKSPACE":"W3"}}"#
        );
    }

    #[test]
    fn stopping_a_job_runs_claude_stop() -> anyhow::Result<()> {
        let runner = FakeRunner::answering("");
        stop(
            &runner,
            &SessionId("c0fb7be2".to_owned()).job(),
            Path::new("/repo"),
        )?;
        assert_eq!(runner.calls(), ["claude stop c0fb7be2 @ /repo"]);
        Ok(())
    }

    #[test]
    fn output_without_a_job_names_none() {
        assert_eq!(job_of("{}"), None);
    }
}
