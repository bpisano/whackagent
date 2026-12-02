use super::Edit;

/// Text being typed in a field, with its cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    chars: Vec<char>,
    cursor: usize,
}

impl TextInput {
    /// The typed text.
    #[must_use]
    pub fn value(&self) -> String {
        self.chars.iter().collect()
    }

    /// Cursor position, in chars from the start.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Applies one line edit.
    pub fn apply(&mut self, edit: Edit) {
        match edit {
            Edit::Insert(letter) => {
                self.chars.insert(self.cursor, letter);
                self.cursor += 1;
            }
            Edit::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.chars.remove(self.cursor);
                }
            }
            Edit::Delete => {
                if self.cursor < self.chars.len() {
                    self.chars.remove(self.cursor);
                }
            }
            Edit::ClearToStart => self.delete_back_to(0),
            Edit::DeleteWordBack => self.delete_back_to(self.word_start()),
            Edit::DeleteWordForward => {
                let end = self.word_end();
                self.chars.drain(self.cursor..end);
            }
            Edit::Left => self.cursor = self.cursor.saturating_sub(1),
            Edit::Right => self.cursor = (self.cursor + 1).min(self.chars.len()),
            Edit::WordLeft => self.cursor = self.word_start(),
            Edit::WordRight => self.cursor = self.word_end(),
            Edit::Start => self.cursor = 0,
            Edit::End => self.cursor = self.chars.len(),
        }
    }

    /// The text before the cursor, the char under it if any, the text after it.
    #[must_use]
    pub fn around_cursor(&self) -> (String, Option<char>, String) {
        let (before, rest) = self.chars.split_at(self.cursor);
        let under = rest.first().copied();
        let after = rest.iter().skip(1).collect();
        (before.iter().collect(), under, after)
    }

    fn delete_back_to(&mut self, start: usize) {
        self.chars.drain(start..self.cursor);
        self.cursor = start;
    }

    fn word_start(&self) -> usize {
        let before = self.chars.iter().take(self.cursor).rev();
        let spaces = before
            .clone()
            .take_while(|letter| letter.is_whitespace())
            .count();
        let word = before
            .skip(spaces)
            .take_while(|letter| !letter.is_whitespace())
            .count();
        self.cursor - spaces - word
    }

    fn word_end(&self) -> usize {
        let after = self.chars.iter().skip(self.cursor);
        let spaces = after
            .clone()
            .take_while(|letter| letter.is_whitespace())
            .count();
        let word = after
            .skip(spaces)
            .take_while(|letter| !letter.is_whitespace())
            .count();
        self.cursor + spaces + word
    }
}

impl From<&str> for TextInput {
    /// `value` with the cursor at its end.
    fn from(value: &str) -> Self {
        let chars: Vec<char> = value.chars().collect();
        Self {
            cursor: chars.len(),
            chars,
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
}
