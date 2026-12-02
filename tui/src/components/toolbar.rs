use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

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
        Line::from_iter(self.spans())
    }

    fn spans(self) -> [Span<'a>; 3] {
        [
            Span::styled(self.key, Tone::Strong),
            gap(spacing::KEY_GAP),
            Span::styled(self.label, Tone::Dim),
        ]
    }
}

/// Shortcuts in a line; the ones past the width are left out whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toolbar<'a> {
    shortcuts: &'a [Shortcut<'a>],
}

impl<'a> Toolbar<'a> {
    /// A toolbar showing `shortcuts` in order.
    #[must_use]
    pub const fn new(shortcuts: &'a [Shortcut<'a>]) -> Self {
        Self { shortcuts }
    }
}

impl Widget for Toolbar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut line = Line::default();
        for (index, shortcut) in self.shortcuts.iter().enumerate() {
            let separator = (index > 0).then(|| gap(spacing::SHORTCUT_GAP));
            let next = Line::from_iter(separator.into_iter().chain(shortcut.spans()));
            if width_of(&line).saturating_add(width_of(&next)) > area.width {
                break;
            }
            line.spans.extend(next.spans);
        }
        line.render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        theme::glyphs,
    };

    const SHORTCUTS: [Shortcut; 3] = [
        Shortcut::new(glyphs::ENTER, "conversation"),
        Shortcut::new("n", "idée"),
        Shortcut::new("?", "aide"),
    ];

    #[test]
    fn shows_each_shortcut() -> anyhow::Result<()> {
        let backend = draw(Toolbar::new(&SHORTCUTS), 34, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(&buffer[(0, 0)], Tone::Strong));
        assert!(styled(&buffer[(2, 0)], Tone::Dim));
        Ok(())
    }

    #[test]
    fn leaves_out_the_shortcuts_past_the_width() -> anyhow::Result<()> {
        let backend = draw(Toolbar::new(&SHORTCUTS), 24, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }
}
