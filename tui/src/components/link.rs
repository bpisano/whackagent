use ratatui::{buffer::Buffer, layout::Rect, text::Span, widgets::Widget};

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

    /// The text wrapped in an OSC 8 hyperlink: ⌘ click opens the URL.
    #[must_use]
    pub fn hyperlink(&self) -> String {
        format!("\x1b]8;;{}\x1b\\{}\x1b]8;;\x1b\\", self.url, self.text)
    }
}

impl Widget for Link<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Span::styled(self.text, Tone::Link).render(area, buf);
    }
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
    fn hyperlink_wraps_the_text_in_osc_8() {
        assert_eq!(
            PR.hyperlink(),
            "\x1b]8;;https://github.com/acme/weathr/pull/195\x1b\\#195\x1b]8;;\x1b\\"
        );
    }
}
