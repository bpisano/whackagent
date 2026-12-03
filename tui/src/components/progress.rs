use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

use super::{gap, width_of};
use crate::theme::{Tone, glyphs, spacing};

/// A labelled bar with its count: `board ███░░░  3/5`, an optional spinner frame first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress<'a> {
    spinner: Option<&'a str>,
    label: &'a str,
    done: usize,
    total: usize,
}

impl<'a> Progress<'a> {
    /// `done` steps out of `total`, named `label`.
    #[must_use]
    pub const fn new(label: &'a str, done: usize, total: usize) -> Self {
        Self {
            spinner: None,
            label,
            done,
            total,
        }
    }

    /// Shows `frame`, a spinner glyph, before the label.
    #[must_use]
    pub const fn with_spinner(self, frame: &'a str) -> Self {
        Self {
            spinner: Some(frame),
            ..self
        }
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
        let mut line = Line::default();
        if let Some(frame) = self.spinner {
            line.spans.push(Span::styled(frame, Tone::Running));
            line.spans.push(gap(spacing::WORD_GAP));
        }
        line.spans.extend([
            Span::styled(self.label, Tone::Dim),
            gap(spacing::WORD_GAP),
            Span::styled(glyphs::PROGRESS_DONE.repeat(filled), Tone::Success),
            Span::styled(glyphs::PROGRESS_LEFT.repeat(cells - filled), Tone::Faint),
            gap(spacing::COUNT_GAP),
            Span::styled(
                format!("{}{}{}", self.done, glyphs::FRACTION, self.total),
                Tone::Dim,
            ),
        ]);
        line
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
    fn shows_its_spinner_frame_first() -> anyhow::Result<()> {
        let progress = Progress::new("board", 1, 2).with_spinner(glyphs::spinner(3));
        let backend = draw(progress, progress.width(), 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], Tone::Running));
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
