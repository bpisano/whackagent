use ratatui::text::{Line, Span};

use super::gap;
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
}
