use std::path::Path;

use uuid::Uuid;

use crate::{
    domain::SessionId,
    sources::{RunError, Runner},
};

/// The Claude command line.
pub(super) const CLAUDE: &str = "claude";
const BACKGROUND: &str = "--bg";

/// Starts `command` in a background Claude session in `cwd`, under an id picked here: its job
/// is known without reading what `claude --bg` prints, to attach it later.
pub(super) fn start(runner: &dyn Runner, command: &str, cwd: &Path) -> Result<SessionId, RunError> {
    let session = SessionId(Uuid::new_v4().to_string());
    run(runner, &["--session-id", &session.0, command], cwd)?;
    Ok(session)
}

/// Continues the ended `session` in the background in `cwd`, under its id.
pub(super) fn resume(runner: &dyn Runner, session: &SessionId, cwd: &Path) -> Result<(), RunError> {
    run(runner, &["--resume", &session.0], cwd)
}

fn run(runner: &dyn Runner, args: &[&str], cwd: &Path) -> Result<(), RunError> {
    let args: Vec<&str> = [BACKGROUND]
        .into_iter()
        .chain(args.iter().copied())
        .collect();
    runner.run(Path::new(CLAUDE), &args, cwd)?;
    Ok(())
}
