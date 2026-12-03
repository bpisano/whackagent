use std::path::Path;

use crate::sources::{RunError, Runner};

const PS: &str = "ps";
const OSASCRIPT: &str = "osascript";
/// `ps` prints this for a process with no terminal.
const NO_TTY: &str = "??";
const FOUND: &str = "ok";
const TTY: &str = "{tty}";
/// Selects the iTerm tab whose session runs on `{tty}`; prints `ok` when found. Each list is
/// taken once with `get`: iterating `tabs of w` lazily builds index paths iTerm can fail to
/// resolve.
const ITERM: &str = r#"if application "iTerm2" is running then
  tell application "iTerm2"
    repeat with w in (get windows)
      repeat with t in (get tabs of w)
        repeat with s in (get sessions of t)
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
  end tell
end if
return "missing""#;
/// Selects the Terminal tab running on `{tty}`; prints `ok` when found.
const TERMINAL: &str = r#"if application "Terminal" is running then
  tell application "Terminal"
    repeat with w in (get windows)
      repeat with t in (get tabs of w)
        if tty of t is "{tty}" then
          set selected tab of w to t
          set index of w to 1
          activate
          return "ok"
        end if
      end repeat
    end repeat
  end tell
end if
return "missing""#;

/// A terminal tab that could not be brought to the front.
#[derive(Debug, thiserror::Error)]
pub enum FocusError {
    /// The session's process runs in no terminal.
    #[error("Session sans terminal")]
    NoTerminal {
        /// Its Claude process.
        pid: u32,
    },
    /// No iTerm or Terminal tab shows that terminal: another terminal app, or the tab closed.
    #[error("Onglet introuvable")]
    TabMissing {
        /// The session's terminal device.
        tty: String,
    },
    /// `ps` or `osascript` failed: kept as the source, never shown.
    #[error("Terminal injoignable")]
    Run(#[from] RunError),
}

/// Brings the iTerm or Terminal tab running process `pid` to the front, found by its terminal
/// device.
///
/// # Errors
/// [`FocusError`] when the process has no terminal, no tab shows it, or every tool fails.
pub(super) fn focus(runner: &dyn Runner, pid: u32) -> Result<(), FocusError> {
    let pid_text = pid.to_string();
    let ps = runner.run(
        Path::new(PS),
        &["-o", "tty=", "-p", &pid_text],
        Path::new("/"),
    )?;
    let tty = tty_device(&ps).ok_or(FocusError::NoTerminal { pid })?;
    let mut failure = None;
    for app in [ITERM, TERMINAL] {
        match runner.run(
            Path::new(OSASCRIPT),
            &["-e", &select_script(app, &tty)],
            Path::new("/"),
        ) {
            Ok(answer) if answer.trim() == FOUND => return Ok(()),
            Ok(_) => {}
            Err(error) => failure = Some(error),
        }
    }
    Err(failure.map_or(FocusError::TabMissing { tty }, FocusError::Run))
}

/// `app`'s script, looking for the tab on `tty`.
fn select_script(app: &str, tty: &str) -> String {
    app.replace(TTY, tty)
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

    /// `ps` puts the session on `ttys004`; iTerm, then Terminal answer as given.
    fn answering(iterm: &'static str, terminal: &'static str) -> FakeRunner {
        FakeRunner::with(move |command| {
            Ok(if command.starts_with("ps ") {
                "ttys004\n".to_owned()
            } else if command.contains("iTerm2") {
                iterm.to_owned()
            } else {
                terminal.to_owned()
            })
        })
    }

    #[test]
    fn the_iterm_script_finds_the_tab_by_its_terminal_never_by_index() {
        let script = select_script(ITERM, "/dev/ttys004");
        assert!(script.contains(r#"if tty of s is "/dev/ttys004" then"#));
        assert!(script.contains("repeat with w in (get windows)"));
        assert!(script.contains("repeat with t in (get tabs of w)"));
        assert!(script.contains("repeat with s in (get sessions of t)"));
        assert!(!script.contains("item "));
        assert!(!script.contains("contents of"));
    }

    #[test]
    fn the_scripts_never_launch_a_terminal_app() {
        assert!(ITERM.starts_with(r#"if application "iTerm2" is running then"#));
        assert!(TERMINAL.starts_with(r#"if application "Terminal" is running then"#));
    }

    #[test]
    fn the_terminal_script_finds_the_tab_by_its_terminal() {
        let script = select_script(TERMINAL, "/dev/ttys004");
        assert!(script.contains(r#"if tty of t is "/dev/ttys004" then"#));
        assert!(script.contains("set selected tab of w to t"));
    }

    #[test]
    fn selects_the_iterm_tab_of_the_session_terminal() -> anyhow::Result<()> {
        let runner = answering("ok\n", "ok\n");
        focus(&runner, 42)?;
        let calls = runner.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls.first().map(String::as_str),
            Some("ps -o tty= -p 42 @ /")
        );
        assert!(calls.get(1).is_some_and(|call| call.contains("iTerm2")));
        Ok(())
    }

    #[test]
    fn falls_back_to_a_terminal_tab() -> anyhow::Result<()> {
        let runner = answering("missing\n", "ok\n");
        focus(&runner, 42)?;
        assert!(
            runner
                .calls()
                .get(2)
                .is_some_and(|call| call.contains("\"Terminal\""))
        );
        Ok(())
    }

    #[test]
    fn a_tab_no_app_shows_is_missing() {
        assert!(matches!(
            focus(&answering("missing", "missing"), 42),
            Err(FocusError::TabMissing { tty }) if tty == "/dev/ttys004"
        ));
    }

    #[test]
    fn a_failing_script_says_so_briefly() {
        let runner = FakeRunner::with(|command| {
            if command.starts_with("ps ") {
                Ok("ttys004\n".to_owned())
            } else {
                Err(RunError::Failed {
                    program: OSASCRIPT.into(),
                    stderr: "203:209: execution error: Erreur dans iTerm".to_owned(),
                })
            }
        });
        let error = focus(&runner, 42).err().map(|error| error.to_string());
        assert_eq!(error.as_deref(), Some("Terminal injoignable"));
    }

    #[test]
    fn a_process_without_terminal_has_no_tab() {
        assert!(matches!(
            focus(&FakeRunner::answering("??\n"), 42),
            Err(FocusError::NoTerminal { pid: 42 })
        ));
    }
}
