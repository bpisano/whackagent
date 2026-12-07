//! Command-line arguments.

use ratatui::layout::Size;

const LIVE: &str = "--live";
const VERSION: &str = "--version";

/// What the binary was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Run the TUI in the terminal.
    Run,
    /// Print one frame as text: `--render WxH [project] [--live]`.
    Render {
        /// Terminal size to draw at.
        size: Size,
        /// Project to open.
        project: Option<String>,
        /// Draw after one real sync, instead of without any data.
        live: bool,
    },
    /// Print the binary's version: `--version`.
    Version,
}

/// Arguments that don't make a command.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CliError {
    /// `--render` without its size.
    #[error("--render needs a size, such as 120x30")]
    MissingSize,
    /// A size that is not `WIDTHxHEIGHT`.
    #[error("{0:?} is not a size, such as 120x30")]
    BadSize(String),
    /// An argument no command takes.
    #[error("unknown argument {0:?}")]
    Unknown(String),
    /// A flag given more than once.
    #[error("{0} given more than once")]
    Repeated(String),
}

/// Reads the command from `args`, the program name left out.
///
/// # Errors
/// [`CliError::MissingSize`] or [`CliError::BadSize`] when `--render` has no valid size,
/// [`CliError::Unknown`] for any other argument, `--version` followed by anything included,
/// [`CliError::Repeated`] for a flag given twice.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, CliError> {
    let mut args = args.into_iter();
    let Some(first) = args.next() else {
        return Ok(Command::Run);
    };
    if first == VERSION {
        return match args.next() {
            Some(extra) => Err(CliError::Unknown(extra)),
            None => Ok(Command::Version),
        };
    }
    if first != "--render" {
        return Err(CliError::Unknown(first));
    }
    let size = parse_size(&args.next().ok_or(CliError::MissingSize)?)?;
    let (flags, mut words): (Vec<String>, Vec<String>) =
        args.partition(|arg| arg.starts_with("--"));
    if let Some(unknown) = flags.iter().find(|flag| *flag != LIVE) {
        return Err(CliError::Unknown(unknown.clone()));
    }
    if flags.len() > 1 {
        return Err(CliError::Repeated(LIVE.to_owned()));
    }
    let live = !flags.is_empty();
    if words.len() > 1 {
        return Err(CliError::Unknown(words.swap_remove(1)));
    }
    Ok(Command::Render {
        size,
        project: words.pop(),
        live,
    })
}

fn parse_size(text: &str) -> Result<Size, CliError> {
    let bad = || CliError::BadSize(text.to_owned());
    let (width, height) = text.split_once('x').ok_or_else(bad)?;
    let width = width.parse().map_err(|_| bad())?;
    let height = height.parse().map_err(|_| bad())?;
    Ok(Size::new(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &[&str]) -> Result<Command, CliError> {
        parse(words.iter().map(|&word| word.to_owned()))
    }

    #[test]
    fn no_argument_runs_the_tui() {
        assert_eq!(parse_words(&[]), Ok(Command::Run));
    }

    #[test]
    fn render_reads_the_size_and_project() {
        assert_eq!(
            parse_words(&["--render", "120x30", "weathr"]),
            Ok(Command::Render {
                size: Size::new(120, 30),
                project: Some("weathr".to_owned()),
                live: false
            })
        );
    }

    #[test]
    fn render_without_project_opens_none() {
        assert_eq!(
            parse_words(&["--render", "80x24"]),
            Ok(Command::Render {
                size: Size::new(80, 24),
                project: None,
                live: false
            })
        );
    }

    #[test]
    fn live_render_reads_the_flag_after_the_project() {
        assert_eq!(
            parse_words(&["--render", "160x45", "whackagent", "--live"]),
            Ok(Command::Render {
                size: Size::new(160, 45),
                project: Some("whackagent".to_owned()),
                live: true
            })
        );
    }

    #[test]
    fn live_render_works_without_project() {
        assert_eq!(
            parse_words(&["--render", "80x24", "--live"]),
            Ok(Command::Render {
                size: Size::new(80, 24),
                project: None,
                live: true
            })
        );
    }

    #[test]
    fn render_refuses_an_unknown_flag() {
        assert_eq!(
            parse_words(&["--render", "80x24", "--dump"]),
            Err(CliError::Unknown("--dump".to_owned()))
        );
    }

    #[test]
    fn render_refuses_a_repeated_flag() {
        assert_eq!(
            parse_words(&["--render", "80x24", "--live", "--live"]),
            Err(CliError::Repeated("--live".to_owned()))
        );
    }

    #[test]
    fn render_refuses_a_second_project() {
        assert_eq!(
            parse_words(&["--render", "80x24", "weathr", "api"]),
            Err(CliError::Unknown("api".to_owned()))
        );
    }

    #[test]
    fn render_needs_a_size() {
        assert_eq!(parse_words(&["--render"]), Err(CliError::MissingSize));
    }

    #[test]
    fn render_refuses_a_bad_size() {
        assert_eq!(
            parse_words(&["--render", "120"]),
            Err(CliError::BadSize("120".to_owned()))
        );
    }

    #[test]
    fn version_asks_for_the_version() {
        assert_eq!(parse_words(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn version_refuses_an_extra_argument() {
        assert_eq!(
            parse_words(&["--version", "extra"]),
            Err(CliError::Unknown("extra".to_owned()))
        );
    }

    #[test]
    fn refuses_an_unknown_argument() {
        assert_eq!(
            parse_words(&["--dump"]),
            Err(CliError::Unknown("--dump".to_owned()))
        );
    }
}
