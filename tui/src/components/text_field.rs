use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

use super::gap;
use crate::theme::{Tone, glyphs, spacing, styles};

mod edit;
mod input;

pub use edit::Edit;
pub use input::TextInput;

/// A labelled one-line field: `Idée › value`, block caret, no background on the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextField<'a> {
    label: &'a str,
    input: &'a TextInput,
}

impl<'a> TextField<'a> {
    /// A field named `label` showing `input`.
    #[must_use]
    pub const fn new(label: &'a str, input: &'a TextInput) -> Self {
        Self { label, input }
    }
}

impl Widget for TextField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (before, caret, after) = self.input.around_cursor();
        let caret = caret.map_or_else(|| " ".to_owned(), String::from);
        Line::from(vec![
            Span::styled(self.label, Tone::Strong),
            gap(spacing::WORD_GAP),
            Span::styled(glyphs::PROMPT, Tone::Strong),
            gap(spacing::WORD_GAP),
            Span::styled(before, Tone::Normal),
            Span::styled(caret, styles::CARET),
            Span::styled(after, Tone::Normal),
        ])
        .render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    fn input(value: &str, moves: &[Edit]) -> TextInput {
        let mut input = TextInput::from(value);
        for &edit in moves {
            input.apply(edit);
        }
        input
    }

    #[test]
    fn puts_the_caret_after_the_text() -> anyhow::Result<()> {
        let input = input("Partager", &[]);
        let backend = draw(TextField::new("Idée", &input), 18, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(&buffer[(15, 0)], styles::CARET));
        assert!(styled(&buffer[(14, 0)], Tone::Normal));
        Ok(())
    }

    #[test]
    fn puts_the_caret_on_the_char_under_the_cursor() -> anyhow::Result<()> {
        let input = input("Partager", &[Edit::Start]);
        let backend = draw(TextField::new("Idée", &input), 18, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(7, 0)], styles::CARET));
        Ok(())
    }
}
