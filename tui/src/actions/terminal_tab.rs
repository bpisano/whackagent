use std::path::Path;

use crate::sources::{RunError, Runner};

const PS: &str = "ps";
const OSASCRIPT: &str = "osascript";
/// `ps` prints this for a process with no terminal.
const NO_TTY: &str = "??";
const FOUND: &str = "ok";
/// Selects the iTerm tab whose session runs on `{tty}`; prints `ok` when found.
const SELECT_TAB: &str = r#"tell application "iTerm2"
  repeat with w in windows
    repeat with t in tabs of w
      repeat with s in sessions of t
        if tty of s is "{tty}" then
          select w
          tell t to select
          tell s to select
          activate
          return "ok"
        end if
      end repeat
    end repeat
  end repeat
  return "missing"
end tell"#;

/// An iTerm tab that could not be brought to the front.
#[derive(Debug, thiserror::Error)]
pub enum FocusError {
    /// The session's process runs in no terminal.
    #[error("la session {pid} ne tourne dans aucun terminal")]
    NoTerminal {
        /// Its Claude process.
        pid: u32,
    },
    /// No iTerm tab shows that terminal: another terminal app, or the tab closed.
    #[error("aucun onglet iTerm sur {tty}")]
    TabMissing {
        /// The session's terminal device.
        tty: String,
    },
    /// `ps` or `osascript` failed.
    #[error("{0}")]
    Run(#[from] RunError),
}

/// Brings the iTerm tab running process `pid` to the front.
///
/// # Errors
/// [`FocusError`] when the process has no terminal, no iTerm tab shows it, or a tool fails.
pub(super) fn focus(runner: &dyn Runner, pid: u32) -> Result<(), FocusError> {
    let pid_text = pid.to_string();
    let ps = runner.run(
        Path::new(PS),
        &["-o", "tty=", "-p", &pid_text],
        Path::new("/"),
    )?;
    let tty = tty_device(&ps).ok_or(FocusError::NoTerminal { pid })?;
    let script = SELECT_TAB.replace("{tty}", &tty);
    let answer = runner.run(Path::new(OSASCRIPT), &["-e", &script], Path::new("/"))?;
    if answer.trim() == FOUND {
        Ok(())
    } else {
        Err(FocusError::TabMissing { tty })
    }
}

/// `ttys004` → `/dev/ttys004`; none for a process without a terminal.
fn tty_device(ps: &str) -> Option<String> {
    let tty = ps.trim();
    (!tty.is_empty() && tty != NO_TTY).then(|| format!("/dev/{tty}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::FakeRunner;

    fn answering_tab(found: &'static str) -> FakeRunner {
        FakeRunner::with(move |command| {
            Ok(if command.starts_with("ps ") {
                "ttys004\n".to_owned()
            } else {
                found.to_owned()
            })
        })
    }

    #[test]
    fn selects_the_tab_of_the_session_terminal() -> anyhow::Result<()> {
        let runner = answering_tab("ok\n");
        focus(&runner, 42)?;
        let calls = runner.calls();
        assert_eq!(calls[0], "ps -o tty= -p 42 @ /");
        assert!(calls[1].contains(r#"if tty of s is "/dev/ttys004""#));
        Ok(())
    }

    #[test]
    fn a_tab_iterm_doesnt_show_is_missing() {
        assert!(matches!(
            focus(&answering_tab("missing"), 42),
            Err(FocusError::TabMissing { tty }) if tty == "/dev/ttys004"
        ));
    }

    #[test]
    fn a_process_without_terminal_has_no_tab() {
        assert!(matches!(
            focus(&FakeRunner::answering("??\n"), 42),
            Err(FocusError::NoTerminal { pid: 42 })
        ));
    }
}
