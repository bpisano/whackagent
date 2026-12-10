use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::Widget,
};

use crate::theme::{Tone, glyphs, spacing};

/// A side panel: a dashed divider down its left side, its title on the first line, its content
/// below a gap, padded from the divider and from its right end.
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

    /// The panel's share of a screen `width` columns wide, within its bounds.
    #[must_use]
    pub fn width(width: u16) -> u16 {
        let share = (u32::from(width) * u32::from(spacing::PANEL_WIDTH_PERCENT) + 50) / 100;
        u16::try_from(share)
            .unwrap_or(u16::MAX)
            .clamp(spacing::PANEL_MIN_WIDTH, spacing::PANEL_MAX_WIDTH)
    }

    /// Where the content goes, inside the panel drawn in `area`.
    #[must_use]
    pub fn inner(area: Rect) -> Rect {
        let [_, _, body] = Self::bands(Self::columns(area)[1]);
        body
    }

    fn columns(area: Rect) -> [Rect; 2] {
        let [divider, _, text, _] = Layout::horizontal([
            Constraint::Length(spacing::DIVIDER_WIDTH),
            Constraint::Length(spacing::PANEL_PADDING),
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_PADDING),
        ])
        .areas(area);
        [divider, text]
    }

    fn bands(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(area)
    }
}

impl Widget for Panel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [divider, text] = Self::columns(area);
        for row in divider.rows() {
            Span::styled(glyphs::DIVIDER, Tone::Faint).render(row, buf);
        }
        let [title, _, _] = Self::bands(text);
        Span::styled(self.title, Tone::Strong).render(title, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{components::snapshot::draw, theme::colors};

    #[test]
    fn divides_itself_from_the_board_under_its_title() -> anyhow::Result<()> {
        let backend = draw(Panel::new("Agents"), 12, 3)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].fg, colors::FAINT);
        assert_eq!(buffer[(0, 2)].fg, colors::FAINT);
        assert_eq!(buffer[(3, 0)].fg, colors::FOREGROUND);
        Ok(())
    }

    #[test]
    fn takes_its_share_of_the_screen_within_bounds() {
        assert_eq!(Panel::width(102), spacing::PANEL_MIN_WIDTH);
        assert_eq!(Panel::width(158), 52);
        assert_eq!(Panel::width(400), spacing::PANEL_MAX_WIDTH);
    }

    #[test]
    fn pads_its_content_from_the_divider_and_its_right_end() {
        assert_eq!(Panel::inner(Rect::new(0, 0, 12, 5)), Rect::new(3, 2, 7, 3));
    }
}
