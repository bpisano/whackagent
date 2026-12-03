use ratatui::{buffer::Buffer, layout::Rect, text::Line, widgets::Widget};

use super::{Badge, Shortcut, gap, width_of};
use crate::theme::spacing;

/// Shortcuts in a line, after an optional status and before an optional pinned one; the ones
/// past the width are left out whole, from the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toolbar<'a> {
    status: Option<Badge<'a>>,
    shortcuts: &'a [Shortcut<'a>],
    pinned: Option<Shortcut<'a>>,
}

impl<'a> Toolbar<'a> {
    /// A toolbar showing `shortcuts` in order.
    #[must_use]
    pub const fn new(shortcuts: &'a [Shortcut<'a>]) -> Self {
        Self {
            status: None,
            shortcuts,
            pinned: None,
        }
    }

    /// Shows `status` before the shortcuts, such as how many tasks are picked.
    #[must_use]
    pub const fn with_status(self, status: Badge<'a>) -> Self {
        Self {
            status: Some(status),
            ..self
        }
    }

    /// Keeps `pinned` last and always shown, such as the help key: the others make room for it.
    #[must_use]
    pub const fn with_pinned(self, pinned: Shortcut<'a>) -> Self {
        Self {
            pinned: Some(pinned),
            ..self
        }
    }
}

impl Widget for Toolbar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let pinned = self.pinned.map(Shortcut::into_line);
        let room = pinned.as_ref().map_or(area.width, |pinned| {
            area.width
                .saturating_sub(width_of(pinned))
                .saturating_sub(spacing::SHORTCUT_GAP)
        });
        let mut line = self.status.map_or_default(Badge::into_line);
        for shortcut in self.shortcuts {
            let next = after(&line, shortcut.into_line());
            if width_of(&line).saturating_add(width_of(&next)) > room {
                break;
            }
            line.spans.extend(next.spans);
        }
        if let Some(pinned) = pinned {
            let next = after(&line, pinned);
            line.spans.extend(next.spans);
        }
        line.render(area, buf);
    }
}

/// `next`, after a gap when `line` already shows something.
fn after<'a>(line: &Line, next: Line<'a>) -> Line<'a> {
    let separator = (!line.spans.is_empty()).then(|| gap(spacing::SHORTCUT_GAP));
    Line::from_iter(separator.into_iter().chain(next.spans))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        theme::{Tone, glyphs},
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
    fn puts_the_status_first() -> anyhow::Result<()> {
        let status = Badge::new("2 sélectionnées", Tone::Mark);
        let backend = draw(Toolbar::new(&SHORTCUTS).with_status(status), 34, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], Tone::Mark));
        Ok(())
    }

    #[test]
    fn leaves_out_the_shortcuts_past_the_width() -> anyhow::Result<()> {
        let backend = draw(Toolbar::new(&SHORTCUTS), 24, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn keeps_the_pinned_shortcut_when_the_width_runs_out() -> anyhow::Result<()> {
        let toolbar = Toolbar::new(&SHORTCUTS[..2]).with_pinned(Shortcut::new("?", "aide"));
        let backend = draw(toolbar, 24, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }
}
