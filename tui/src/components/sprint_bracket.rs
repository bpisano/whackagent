use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use super::gap;
use crate::theme::{Tone, glyphs, spacing, styles};

/// The bracket grouping a sprint's rows: `┌─ name`, a rail down the left, `└─`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintBracket<'a> {
    name: &'a str,
}

impl<'a> SprintBracket<'a> {
    /// A bracket for the sprint `name`.
    #[must_use]
    pub const fn new(name: &'a str) -> Self {
        Self { name }
    }

    /// Where the sprint's rows go, inside the bracket drawn in `area`.
    #[must_use]
    pub fn inner(area: Rect) -> Rect {
        let [_, inner] = Self::split(area);
        inner
    }

    fn split(area: Rect) -> [Rect; 2] {
        let [_, middle, _] = Self::bands(area);
        Layout::horizontal([Constraint::Length(spacing::RAIL_WIDTH), Constraint::Fill(1)])
            .areas(middle)
    }

    fn bands(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(area)
    }
}

impl Widget for SprintBracket<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [top, _, end] = Self::bands(area);
        let [rail, _] = Self::split(area);
        Line::from(vec![
            Span::styled(glyphs::SPRINT_TOP, Tone::Faint),
            gap(spacing::WORD_GAP),
            Span::styled(self.name, styles::SPRINT_NAME),
        ])
        .render(top, buf);
        for line in rail.rows() {
            Span::styled(glyphs::RAIL, Tone::Faint).render(line, buf);
        }
        Span::styled(glyphs::SPRINT_END, Tone::Faint).render(end, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn brackets_its_rows() -> anyhow::Result<()> {
        let backend = draw(SprintBracket::new("TUI"), 10, 4)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(&buffer[(3, 0)], styles::SPRINT_NAME));
        assert!(styled(&buffer[(0, 1)], Tone::Faint));
        Ok(())
    }

    #[test]
    fn inner_sits_right_of_the_rail_between_top_and_end() {
        assert_eq!(
            SprintBracket::inner(Rect::new(0, 0, 10, 4)),
            Rect::new(2, 1, 8, 2)
        );
    }
}
