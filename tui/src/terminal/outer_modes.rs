use std::io::{self, Write};

use ratatui::crossterm::{
    event::{
        DisableBracketedPaste, EnableBracketedPaste, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
};

/// What the TUI asks of the terminal it runs in, past ratatui's raw mode and alternate screen:
/// a paste as one event rather than key by key, and Shift told on keys like `⇧↵` (kitty keyboard
/// protocol; a terminal without it, like Terminal.app, ignores the ask).
pub struct OuterModes;

impl OuterModes {
    /// Turns the modes on in `out`. Once in the alternate screen: it keeps its own keyboard modes.
    ///
    /// # Errors
    /// When `out` can't be written.
    pub fn ask(out: &mut impl Write) -> io::Result<()> {
        execute!(
            out,
            EnableBracketedPaste,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        )
    }

    /// Turns the modes back off in `out`: on exit, and from a panic. Before leaving the
    /// alternate screen, where they were asked.
    ///
    /// # Errors
    /// When `out` can't be written.
    pub fn restore(out: &mut impl Write) -> io::Result<()> {
        execute!(out, PopKeyboardEnhancementFlags, DisableBracketedPaste)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(write: impl Fn(&mut Vec<u8>) -> io::Result<()>) -> io::Result<String> {
        let mut out = Vec::new();
        write(&mut out)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    #[test]
    fn asking_turns_on_bracketed_paste_and_pushes_the_keyboard_flags() -> io::Result<()> {
        let asked = written(OuterModes::ask)?;
        assert!(asked.contains("\x1b[?2004h"));
        assert!(asked.contains("\x1b[>1u"));
        Ok(())
    }

    #[test]
    fn restoring_pops_the_keyboard_flags_and_turns_off_bracketed_paste() -> io::Result<()> {
        let restored = written(OuterModes::restore)?;
        assert!(restored.contains("\x1b[<1u"));
        assert!(restored.contains("\x1b[?2004l"));
        Ok(())
    }
}
