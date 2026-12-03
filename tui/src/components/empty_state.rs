use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::Widget,
};

use super::{Shortcut, Toolbar};
use crate::theme::{Tone, spacing};

/// Why a place is empty or not filled yet, and the key that fills it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyState<'a> {
    reason: &'a str,
    next: Option<Shortcut<'a>>,
}

impl<'a> EmptyState<'a> {
    /// Says `reason`.
    #[must_use]
    pub const fn new(reason: &'a str) -> Self {
        Self { reason, next: None }
    }

    /// Offers `next` under the reason.
    #[must_use]
    pub const fn with_next(self, next: Shortcut<'a>) -> Self {
        Self {
            next: Some(next),
            ..self
        }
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
        if let Some(shortcut) = self.next {
            Toolbar::new(&[shortcut]).render(next, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn says_why_and_what_next() -> anyhow::Result<()> {
        let empty =
            EmptyState::new("Rien en cours.").with_next(Shortcut::new("n", "pour noter une idée"));
        let backend = draw(empty, 22, 3)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], Tone::Dim));
        assert!(styled(&backend.buffer()[(0, 2)], Tone::Strong));
        Ok(())
    }

    #[test]
    fn says_only_why_without_a_next_key() -> anyhow::Result<()> {
        let backend = draw(EmptyState::new("Chargement…"), 14, 3)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }
}
