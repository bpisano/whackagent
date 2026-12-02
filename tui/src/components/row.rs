use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use super::{Badge, gap, width_of};
use crate::theme::{Tone, glyphs, spacing, styles};

/// One line of a list: state glyph, optional reference, title cut to fit, badges at the right end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    icon: Badge<'a>,
    reference: Option<&'a str>,
    title: &'a str,
    badges: &'a [Badge<'a>],
    selected: bool,
}

impl<'a> Row<'a> {
    /// A row showing `icon` then `title`.
    #[must_use]
    pub const fn new(icon: Badge<'a>, title: &'a str) -> Self {
        Self {
            icon,
            reference: None,
            title,
            badges: &[],
            selected: false,
        }
    }

    /// Shows `reference`, such as `#9`, before the title.
    #[must_use]
    pub const fn with_reference(self, reference: &'a str) -> Self {
        Self {
            reference: Some(reference),
            ..self
        }
    }

    /// Shows `badges` at the right end.
    #[must_use]
    pub const fn with_badges(self, badges: &'a [Badge<'a>]) -> Self {
        Self { badges, ..self }
    }

    /// Marks the row as the one under the cursor.
    #[must_use]
    pub const fn selected(self) -> Self {
        Self {
            selected: true,
            ..self
        }
    }

    fn lead(&self) -> Line<'a> {
        let mut lead = Line::from(gap(spacing::ROW_INDENT));
        lead.spans.extend(self.icon.into_line().spans);
        lead.spans.push(gap(spacing::ICON_GAP));
        if let Some(reference) = self.reference {
            lead.spans.push(Span::styled(reference, Tone::Dim));
            lead.spans.push(gap(spacing::WORD_GAP));
        }
        lead
    }

    fn trailing(&self) -> Line<'a> {
        let mut trailing = Line::default();
        for badge in self.badges {
            trailing.spans.push(gap(spacing::WORD_GAP));
            trailing.spans.extend(badge.into_line().spans);
        }
        trailing.right_aligned()
    }
}

impl Widget for Row<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let lead = self.lead();
        let trailing = self.trailing();
        let [lead_area, title_area, trailing_area] = Layout::horizontal([
            Constraint::Length(width_of(&lead)),
            Constraint::Fill(1),
            Constraint::Length(width_of(&trailing)),
        ])
        .areas(area);
        lead.render(lead_area, buf);
        Span::styled(fit(self.title, title_area.width), Tone::Normal).render(title_area, buf);
        trailing.render(trailing_area, buf);
        if self.selected {
            buf.set_style(area, styles::SELECTED_ROW);
        }
    }
}

/// `text` cut to `width` cells, an ellipsis marking the cut.
fn fit(text: &str, width: u16) -> Cow<'_, str> {
    let width = usize::from(width);
    if text.chars().count() <= width {
        return Cow::Borrowed(text);
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    Cow::Owned(kept + glyphs::ELLIPSIS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{components::snapshot::draw, theme::colors};

    const READY: Badge = Badge::new(glyphs::READY, Tone::Dim);
    const BLOCKER: Badge = Badge::new("#6", Tone::Dim).with_symbol(glyphs::BLOCKER);

    #[test]
    fn shows_the_glyph_then_the_title() -> anyhow::Result<()> {
        let backend = draw(
            Row::new(Badge::new(glyphs::QUESTION, Tone::Question), "question"),
            16,
            1,
        )?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 0)].fg, colors::QUESTION);
        Ok(())
    }

    #[test]
    fn shows_the_reference_and_badges() -> anyhow::Result<()> {
        let badges = [BLOCKER];
        let row = Row::new(READY, "Add TUI skeleton")
            .with_reference("#9")
            .with_badges(&badges);
        let backend = draw(row, 34, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(5, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn cuts_a_long_title() -> anyhow::Result<()> {
        let badges = [BLOCKER];
        let row = Row::new(READY, "Add conversation and task collection")
            .with_reference("#10")
            .with_badges(&badges);
        let backend = draw(row, 30, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn fills_the_selected_row() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add TUI skeleton")
            .with_reference("#9")
            .selected();
        let backend = draw(row, 24, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, colors::SELECTION);
        assert_eq!(buffer[(23, 0)].bg, colors::SELECTION);
        Ok(())
    }
}
