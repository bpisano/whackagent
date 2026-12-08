use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

use super::{gap, width_of};
use crate::theme::{Tone, spacing};

/// A short label in one tone, with an optional leading symbol: `⛔ #6`, `alice · 2 h`, a state glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge<'a> {
    symbol: Option<&'a str>,
    text: &'a str,
    tone: Tone,
    rest: Option<(&'a str, Tone)>,
}

impl<'a> Badge<'a> {
    /// A badge showing `text` in `tone`.
    #[must_use]
    pub const fn new(text: &'a str, tone: Tone) -> Self {
        Self {
            symbol: None,
            text,
            tone,
            rest: None,
        }
    }

    /// Puts `symbol` before the text.
    #[must_use]
    pub const fn with_symbol(self, symbol: &'a str) -> Self {
        Self {
            symbol: Some(symbol),
            ..self
        }
    }

    /// Puts `rest` in `tone` right after the text, no gap: one label in two tones, such as a bar.
    #[must_use]
    pub const fn followed_by(self, rest: &'a str, tone: Tone) -> Self {
        Self {
            rest: Some((rest, tone)),
            ..self
        }
    }

    /// Cells the badge takes.
    #[must_use]
    pub fn width(&self) -> u16 {
        width_of(&self.into_line())
    }

    /// The badge as a line, to compose with other text.
    #[must_use]
    pub fn into_line(self) -> Line<'a> {
        let text = Span::styled(self.text, self.tone);
        let mut line = match self.symbol {
            Some(symbol) => Line::from(vec![
                Span::styled(symbol, self.tone),
                gap(spacing::WORD_GAP),
                text,
            ]),
            None => Line::from(text),
        };
        if let Some((rest, tone)) = self.rest {
            line.spans.push(Span::styled(rest, tone));
        }
        line
    }
}

impl Widget for Badge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.into_line().render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        theme::glyphs,
    };

    #[test]
    fn shows_its_text() -> anyhow::Result<()> {
        let backend = draw(Badge::new("alice · 2 h", Tone::Dim), 12, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn shows_its_symbol_before_the_text() -> anyhow::Result<()> {
        let backend = draw(
            Badge::new("#6", Tone::Dim).with_symbol(glyphs::BLOCKER),
            6,
            1,
        )?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn colors_the_symbol_with_the_text() -> anyhow::Result<()> {
        let backend = draw(
            Badge::new("non poussé", Tone::Warning).with_symbol(glyphs::UNPUSHED),
            12,
            1,
        )?;
        let buffer = backend.buffer();
        assert!(styled(&buffer[(0, 0)], Tone::Warning));
        assert!(styled(&buffer[(2, 0)], Tone::Warning));
        Ok(())
    }

    #[test]
    fn a_rest_follows_the_text_in_its_own_tone() -> anyhow::Result<()> {
        let backend = draw(
            Badge::new("▰▰", Tone::Dim).followed_by("▱▱", Tone::Faint),
            4,
            1,
        )?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(1, 0)].symbol(), "▰");
        assert!(styled(&buffer[(1, 0)], Tone::Dim));
        assert_eq!(buffer[(2, 0)].symbol(), "▱");
        assert!(styled(&buffer[(2, 0)], Tone::Faint));
        Ok(())
    }

    #[test]
    fn width_counts_the_symbol_and_its_gap() {
        assert_eq!(
            Badge::new("#6", Tone::Dim)
                .with_symbol(glyphs::BLOCKER)
                .width(),
            5
        );
    }
}
