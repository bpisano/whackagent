use std::path::Path;

use crate::{
    domain::{JobId, SessionId},
    sources::{RunError, Runner},
};

/// The Claude command line.
pub(super) const CLAUDE: &str = "claude";
const BACKGROUND: &str = "--bg";
/// `claude --bg` prints the command that opens the job: `claude attach <job>`.
const ATTACH_HINT: &str = "claude attach ";

/// Starts `command` in a background Claude session in `cwd`; what `claude --bg` printed.
pub(super) fn start(runner: &dyn Runner, command: &str, cwd: &Path) -> Result<String, RunError> {
    run(runner, &[command], cwd)
}

/// Starts an idle background Claude session in `cwd`, waiting for a first prompt; what
/// `claude --bg` printed.
pub(super) fn start_idle(runner: &dyn Runner, cwd: &Path) -> Result<String, RunError> {
    run(runner, &[], cwd)
}

/// Continues the ended `session` in the background in `cwd`; what `claude --bg` printed.
pub(super) fn resume(
    runner: &dyn Runner,
    session: &SessionId,
    cwd: &Path,
) -> Result<String, RunError> {
    run(runner, &["--resume", &session.0], cwd)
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

fn run(runner: &dyn Runner, args: &[&str], cwd: &Path) -> Result<String, RunError> {
    let args: Vec<&str> = [BACKGROUND]
        .into_iter()
        .chain(args.iter().copied())
        .collect();
    runner.run(Path::new(CLAUDE), &args, cwd)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn output_without_a_job_names_none() {
        assert_eq!(job_of("{}"), None);
    }
}
