use unicode_segmentation::UnicodeSegmentation;

use super::Edit;

/// Text being typed in a field, with its cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    text: String,
    cursor: usize,
}

impl TextInput {
    /// The typed text.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.text
    }

    /// Cursor position, in bytes from the start, always between two graphemes.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Applies one line edit.
    pub fn apply(&mut self, edit: Edit) {
        match edit {
            Edit::Insert(letter) => {
                self.text.insert(self.cursor, letter);
                self.cursor += letter.len_utf8();
            }
            Edit::Backspace => self.delete_back_to(self.previous()),
            Edit::Delete => {
                let end = self.next();
                self.text.replace_range(self.cursor..end, "");
            }
            Edit::ClearToStart => self.delete_back_to(0),
            Edit::DeleteWordBack => self.delete_back_to(self.word_start()),
            Edit::DeleteWordForward => {
                let end = self.word_end();
                self.text.replace_range(self.cursor..end, "");
            }
            Edit::Left => self.cursor = self.previous(),
            Edit::Right => self.cursor = self.next(),
            Edit::WordLeft => self.cursor = self.word_start(),
            Edit::WordRight => self.cursor = self.word_end(),
            Edit::Start => self.cursor = 0,
            Edit::End => self.cursor = self.text.len(),
        }
    }

    /// The text before the cursor, the grapheme under it if any, the text after it.
    #[must_use]
    pub fn around_cursor(&self) -> (&str, Option<&str>, &str) {
        let (before, rest) = self.split();
        let mut graphemes = rest.graphemes(true);
        let under = graphemes.next();
        (before, under, graphemes.as_str())
    }

    fn split(&self) -> (&str, &str) {
        self.text.split_at(self.cursor)
    }

    fn previous(&self) -> usize {
        let (before, _) = self.split();
        before
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn next(&self) -> usize {
        let (_, after) = self.split();
        self.cursor + after.graphemes(true).next().map_or(0, str::len)
    }

    fn delete_back_to(&mut self, start: usize) {
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
    }

    fn word_start(&self) -> usize {
        let (before, _) = self.split();
        let spaces = before.trim_end_matches(char::is_whitespace);
        spaces
            .trim_end_matches(|letter: char| !letter.is_whitespace())
            .len()
    }

    fn word_end(&self) -> usize {
        let (_, after) = self.split();
        let spaces = after.trim_start_matches(char::is_whitespace);
        let rest = spaces.trim_start_matches(|letter: char| !letter.is_whitespace());
        self.text.len() - rest.len()
    }
}

impl From<&str> for TextInput {
    /// `value` with the cursor at its end.
    fn from(value: &str) -> Self {
        Self {
            text: value.to_owned(),
            cursor: value.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_inserts_at_the_cursor() {
        let mut input = TextInput::from("Parger");
        input.apply(Edit::Left);
        input.apply(Edit::Left);
        input.apply(Edit::Left);
        "ta".chars()
            .for_each(|letter| input.apply(Edit::Insert(letter)));
        assert_eq!(input.value(), "Partager");
        assert_eq!(input.cursor(), 5);
    }

    #[test]
    fn backspace_at_the_start_keeps_the_text() {
        let mut input = TextInput::from("ville");
        input.apply(Edit::Start);
        input.apply(Edit::Backspace);
        assert_eq!(input.value(), "ville");
    }

    #[test]
    fn delete_removes_the_char_under_the_cursor() {
        let mut input = TextInput::from("villes");
        input.apply(Edit::Left);
        input.apply(Edit::Delete);
        assert_eq!(input.value(), "ville");
    }

    #[test]
    fn delete_at_the_end_keeps_the_text() {
        let mut input = TextInput::from("ville");
        input.apply(Edit::Delete);
        assert_eq!(input.value(), "ville");
    }

    #[test]
    fn right_stops_at_the_end() {
        let mut input = TextInput::from("ville");
        input.apply(Edit::Right);
        assert_eq!(input.cursor(), 5);
    }

    #[test]
    fn word_moves_skip_the_spaces_first() {
        let mut input = TextInput::from("une  ville");
        input.apply(Edit::WordLeft);
        input.apply(Edit::WordLeft);
        assert_eq!(input.cursor(), 0);
        input.apply(Edit::WordRight);
        input.apply(Edit::WordRight);
        assert_eq!(input.cursor(), 10);
    }

    #[test]
    fn combining_accents_move_and_delete_with_their_letter() {
        let mut input = TextInput::from("cafe\u{301}s");
        input.apply(Edit::Left);
        input.apply(Edit::Left);
        assert_eq!(input.around_cursor(), ("caf", Some("e\u{301}"), "s"));
        input.apply(Edit::Delete);
        assert_eq!(input.value(), "cafs");
        let mut input = TextInput::from("cafe\u{301}");
        input.apply(Edit::Backspace);
        assert_eq!(input.value(), "caf");
    }
}
