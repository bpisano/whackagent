use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

use super::{gap, width_of};
use crate::theme::{Tone, glyphs, spacing};

/// A labelled bar with its count: `board ███░░░  3/5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress<'a> {
    label: &'a str,
    done: usize,
    total: usize,
}

impl<'a> Progress<'a> {
    /// `done` steps out of `total`, named `label`.
    #[must_use]
    pub const fn new(label: &'a str, done: usize, total: usize) -> Self {
        Self { label, done, total }
    }

    /// Cells the progress takes.
    #[must_use]
    pub fn width(&self) -> u16 {
        width_of(&self.into_line())
    }

    /// The progress as a line, to compose with other text.
    #[must_use]
    pub fn into_line(self) -> Line<'a> {
        let cells = usize::from(spacing::PROGRESS_WIDTH);
        let filled = (self.done.min(self.total) * cells)
            .checked_div(self.total)
            .unwrap_or_default();
        Line::from(vec![
            Span::styled(self.label, Tone::Dim),
            gap(spacing::WORD_GAP),
            Span::styled(glyphs::PROGRESS_DONE.repeat(filled), Tone::Success),
            Span::styled(glyphs::PROGRESS_LEFT.repeat(cells - filled), Tone::Faint),
            gap(spacing::COUNT_GAP),
            Span::styled(
                format!("{}{}{}", self.done, glyphs::FRACTION, self.total),
                Tone::Dim,
            ),
        ])
    }
}

impl Widget for Progress<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.into_line().render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn fills_its_share_of_the_bar() -> anyhow::Result<()> {
        let progress = Progress::new("board", 3, 5);
        let backend = draw(progress, progress.width(), 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(6, 0)], Tone::Success));
        assert!(styled(&backend.buffer()[(15, 0)], Tone::Faint));
        Ok(())
    }

    #[test]
    fn stays_empty_without_steps() -> anyhow::Result<()> {
        let progress = Progress::new("board", 0, 0);
        let backend = draw(progress, progress.width(), 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn never_overflows_past_the_total() -> anyhow::Result<()> {
        let progress = Progress::new("board", 7, 5);
        let backend = draw(progress, progress.width(), 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }
}
