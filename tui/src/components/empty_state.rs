use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::Widget,
};

use super::{Shortcut, Toolbar};
use crate::theme::{Tone, spacing};

/// Why a place is empty, and the key that fills it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyState<'a> {
    reason: &'a str,
    next: Shortcut<'a>,
}

impl<'a> EmptyState<'a> {
    /// Says `reason`, then offers `next`.
    #[must_use]
    pub const fn new(reason: &'a str, next: Shortcut<'a>) -> Self {
        Self { reason, next }
    }
}

impl Widget for EmptyState<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [reason, _, next] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ])
        .areas(area);
        Span::styled(self.reason, Tone::Dim).render(reason, buf);
        Toolbar::new(&[self.next]).render(next, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn says_why_and_what_next() -> anyhow::Result<()> {
        let empty = EmptyState::new("Rien en cours.", Shortcut::new("n", "pour noter une idée"));
        let backend = draw(empty, 22, 3)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], Tone::Dim));
        assert!(styled(&backend.buffer()[(0, 2)], Tone::Strong));
        Ok(())
    }
}
