use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::Widget,
};

use crate::theme::{Tone, spacing, styles};

/// A side panel: its own background, its title on the first line, its content below a gap.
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
        Self::padded(body)
    }

    fn bands(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(area)
    }

    fn padded(area: Rect) -> Rect {
        let [_, inside, _] = Layout::horizontal([
            Constraint::Length(spacing::PANEL_PADDING),
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_PADDING),
        ])
        .areas(area);
        inside
    }
}

impl Widget for Panel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(area, styles::PANEL);
        let [title, _, _] = Self::bands(area);
        Span::styled(self.title, Tone::Strong).render(Self::padded(title), buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{components::snapshot::draw, theme::colors};

    #[test]
    fn fills_its_area_under_its_title() -> anyhow::Result<()> {
        let backend = draw(Panel::new("Agents"), 10, 3)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, colors::PANEL);
        assert_eq!(buffer[(9, 2)].bg, colors::PANEL);
        assert_eq!(buffer[(1, 0)].fg, colors::FOREGROUND);
        Ok(())
    }

    #[test]
    fn puts_the_content_below_the_title_inside_the_padding() {
        assert_eq!(Panel::inner(Rect::new(0, 0, 10, 5)), Rect::new(1, 2, 8, 3));
    }
}
