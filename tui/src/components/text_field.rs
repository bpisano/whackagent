use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::Widget,
};

use super::{Shortcut, gap};
use crate::theme::{Tone, glyphs, spacing, styles};

mod edit;
mod input;

pub use edit::Edit;
pub use input::TextInput;

/// A labelled one-line field: `Idée › value`, block caret, no background on the text. A
/// completion shows faint after the caret, with the key that takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextField<'a> {
    label: &'a str,
    input: &'a TextInput,
    completion: Option<(&'a str, Shortcut<'a>)>,
}

impl<'a> TextField<'a> {
    /// A field named `label` showing `input`.
    #[must_use]
    pub const fn new(label: &'a str, input: &'a TextInput) -> Self {
        Self {
            label,
            input,
            completion: None,
        }
    }

    /// Shows `rest`, what completing would add, then `hint`, the key that completes.
    #[must_use]
    pub const fn with_completion(self, rest: &'a str, hint: Shortcut<'a>) -> Self {
        Self {
            completion: Some((rest, hint)),
            ..self
        }
    }
}

impl Widget for TextField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (before, caret, after) = self.input.around_cursor();
        let caret = caret.map_or_else(|| " ".to_owned(), String::from);
        let mut line = Line::from(vec![
            Span::styled(self.label, Tone::Strong),
            gap(spacing::WORD_GAP),
            Span::styled(glyphs::PROMPT, Tone::Strong),
            gap(spacing::WORD_GAP),
            Span::styled(before, Tone::Normal),
            Span::styled(caret, styles::CARET),
            Span::styled(after, Tone::Normal),
        ]);
        if let Some((rest, hint)) = self.completion {
            line.spans.push(Span::styled(rest, Tone::Faint));
            line.spans.push(gap(spacing::SHORTCUT_GAP));
            line.spans.extend(hint.into_line().spans);
        }
        line.render(area, buf);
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
    fn shows_the_completion_faint_with_its_key() -> anyhow::Result<()> {
        let input = input("Lo", &[]);
        let hint = Shortcut::new(glyphs::TAB, "compléter");
        let field = TextField::new("Sprint", &input).with_completion("gin", hint);
        let backend = draw(field, 29, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(12, 0)], Tone::Faint));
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
