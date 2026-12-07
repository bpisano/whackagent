use ratatui::text::{Line, Span};

use super::{gap, width_of};
use crate::theme::{Tone, spacing};

/// A key and what it does: `↵ conversation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut<'a> {
    key: &'a str,
    label: &'a str,
}

impl<'a> Shortcut<'a> {
    /// The shortcut `key`, doing `label`.
    #[must_use]
    pub const fn new(key: &'a str, label: &'a str) -> Self {
        Self { key, label }
    }

    /// The shortcut as a line, to compose with other text.
    #[must_use]
    pub fn into_line(self) -> Line<'a> {
        Line::from(vec![
            Span::styled(self.key, Tone::Strong),
            gap(spacing::KEY_GAP),
            Span::styled(self.label, Tone::Dim),
        ])
    }

    /// Cells its key takes.
    #[must_use]
    pub fn key_width(&self) -> u16 {
        width_of(&Line::from(self.key))
    }

    /// The shortcut as a line, its label starting `key_column` cells in: labels of a list line up.
    #[must_use]
    pub fn into_aligned_line(self, key_column: u16) -> Line<'a> {
        Line::from(vec![
            Span::styled(self.key, Tone::Strong),
            gap(key_column.saturating_sub(self.key_width())),
            Span::styled(self.label, Tone::Dim),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aligned_line_starts_its_label_at_the_key_column() {
        let line = Shortcut::new("esc", "vider").into_aligned_line(8);
        assert_eq!(line.to_string(), "esc     vider");
    }
}
