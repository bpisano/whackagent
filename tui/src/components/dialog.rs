use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Rect},
    style::Style,
    text::Span,
    widgets::{Block, Clear, Padding, Widget},
};

use crate::theme::{Tone, spacing};

/// A titled box drawn over the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dialog<'a> {
    title: &'a str,
    title_style: Style,
}

impl<'a> Dialog<'a> {
    /// A dialog titled `title`.
    #[must_use]
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            title_style: Tone::Strong.into(),
        }
    }

    /// Draws the title in `style` instead, such as a project name in its hue.
    #[must_use]
    pub const fn with_title_style(self, style: Style) -> Self {
        Self {
            title_style: style,
            ..self
        }
    }

    /// Where a dialog with `content_height` rows of content sits over a screen drawn in `area`:
    /// near its top left corner.
    #[must_use]
    pub fn area(area: Rect, content_height: u16) -> Rect {
        let [_, band] = Layout::vertical([
            Constraint::Length(spacing::DIALOG_OFFSET),
            Constraint::Length(Self::height(content_height)),
        ])
        .flex(Flex::Start)
        .areas(area);
        let [_, dialog] = Layout::horizontal([
            Constraint::Length(spacing::DIALOG_OFFSET),
            Constraint::Max(spacing::DIALOG_MAX_WIDTH),
        ])
        .flex(Flex::Start)
        .areas(band);
        dialog
    }

    /// Where the content goes, below the title of the dialog drawn in `area`.
    #[must_use]
    pub fn inner(area: Rect) -> Rect {
        let [_, content] = Self::split(area);
        content
    }

    /// Rows the dialog needs around `content_height` rows of content.
    #[must_use]
    pub const fn height(content_height: u16) -> u16 {
        content_height.saturating_add(3)
    }

    fn block() -> Block<'static> {
        Block::bordered()
            .border_style(Style::from(Tone::Faint))
            .padding(Padding::horizontal(spacing::DIALOG_PADDING))
    }

    fn split(area: Rect) -> [Rect; 2] {
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
            .areas(Self::block().inner(area))
    }
}

impl Widget for Dialog<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [title, _] = Self::split(area);
        Clear.render(area, buf);
        Self::block().render(area, buf);
        Span::styled(self.title, self.title_style).render(title, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn frames_its_title() -> anyhow::Result<()> {
        let backend = draw(Dialog::new("Légende"), 14, Dialog::height(1))?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(&buffer[(0, 0)], Tone::Faint));
        assert!(styled(&buffer[(2, 1)], Tone::Strong));
        Ok(())
    }

    #[test]
    fn inner_sits_below_the_title() {
        assert_eq!(
            Dialog::inner(Rect::new(0, 0, 14, 5)),
            Rect::new(2, 2, 10, 2)
        );
    }
}
