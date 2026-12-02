use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Margin, Rect},
    text::Span,
    widgets::Widget,
};

use crate::theme::{Tone, spacing, styles};

/// A side panel: its own background, a padding all around, its title on the first line, its
/// content below a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panel<'a> {
    title: &'a str,
}

impl<'a> Panel<'a> {
    /// A panel titled `title`.
    #[must_use]
    pub const fn new(title: &'a str) -> Self {
        Self { title }
    }

    /// Where the content goes, inside the panel drawn in `area`.
    #[must_use]
    pub fn inner(area: Rect) -> Rect {
        let [_, _, body] = Self::bands(area);
        body
    }

    fn bands(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(area.inner(Margin::new(
            spacing::PANEL_PADDING_X,
            spacing::PANEL_PADDING_Y,
        )))
    }
}

impl Widget for Panel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(area, styles::PANEL);
        let [title, _, _] = Self::bands(area);
        Span::styled(self.title, Tone::Strong).render(title, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{components::snapshot::draw, theme::colors};

    #[test]
    fn fills_its_area_under_its_title() -> anyhow::Result<()> {
        let backend = draw(Panel::new("Agents"), 10, 4)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, colors::PANEL);
        assert_eq!(buffer[(9, 3)].bg, colors::PANEL);
        assert_eq!(buffer[(2, 1)].fg, colors::FOREGROUND);
        Ok(())
    }

    #[test]
    fn pads_its_content_by_one_row_and_two_columns() {
        assert_eq!(Panel::inner(Rect::new(0, 0, 10, 6)), Rect::new(2, 3, 6, 2));
    }
}
