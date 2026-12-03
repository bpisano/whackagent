use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use super::width_of;
use crate::theme::Tone;

/// Clickable text, such as a PR number.
///
/// ratatui counts escape codes as cells, so the frame draws the plain text and the
/// terminal layer prints [`Link::hyperlink`] over it once the frame is out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link<'a> {
    text: &'a str,
    url: &'a str,
}

impl<'a> Link<'a> {
    /// A link showing `text` that opens `url`.
    #[must_use]
    pub const fn new(text: &'a str, url: &'a str) -> Self {
        Self { text, url }
    }

    /// Cells the link takes.
    #[must_use]
    pub fn width(&self) -> u16 {
        width_of(&Line::from(self.into_span()))
    }

    /// The link as text, to compose with other text.
    #[must_use]
    pub fn into_span(self) -> Span<'a> {
        Span::styled(self.text, Tone::Link)
    }

    /// The text wrapped in an OSC 8 hyperlink: ⌘ click opens the URL. Control chars are left
    /// out of both, so neither can end the sequence early.
    #[must_use]
    pub fn hyperlink(&self) -> String {
        format!(
            "\x1b]8;;{}\x1b\\{}\x1b]8;;\x1b\\",
            printable(self.url),
            printable(self.text)
        )
    }

    /// The link drawn with its first cell at `position`.
    #[must_use]
    pub fn placed_at(&self, position: Position) -> PlacedLink {
        PlacedLink {
            position,
            hyperlink: self.hyperlink(),
        }
    }
}

impl Widget for Link<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.into_span().render(area, buf);
    }
}

/// A link drawn on a frame, for the terminal layer to print again as a hyperlink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedLink {
    /// Its first cell.
    pub position: Position,
    /// Its text wrapped in OSC 8, as [`Link::hyperlink`] gives it.
    pub hyperlink: String,
}

/// `text` without its control chars.
fn printable(text: &str) -> String {
    text.chars().filter(|letter| !letter.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    const PR: Link = Link::new("#195", "https://github.com/acme/weathr/pull/195");

    #[test]
    fn shows_its_text() -> anyhow::Result<()> {
        let backend = draw(PR, 6, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], Tone::Link));
        Ok(())
    }

    #[test]
    fn width_counts_its_text() {
        assert_eq!(PR.width(), 4);
    }

    #[test]
    fn hyperlink_wraps_the_text_in_osc_8() {
        assert_eq!(
            PR.hyperlink(),
            "\x1b]8;;https://github.com/acme/weathr/pull/195\x1b\\#195\x1b]8;;\x1b\\"
        );
    }

    #[test]
    fn hyperlink_leaves_out_control_chars() {
        let link = Link::new(
            "#19\x075",
            "https://github.com/acme\x1b]8;;evil\x1b\\/pull/195",
        );
        assert_eq!(
            link.hyperlink(),
            "\x1b]8;;https://github.com/acme]8;;evil\\/pull/195\x1b\\#195\x1b]8;;\x1b\\"
        );
    }
}
