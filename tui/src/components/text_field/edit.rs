use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// One line edit on a text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Types a char at the cursor.
    Insert(char),
    /// Deletes the char before the cursor.
    Backspace,
    /// Deletes the char under the cursor.
    Delete,
    /// Deletes from the start to the cursor.
    ClearToStart,
    /// Deletes the word before the cursor.
    DeleteWordBack,
    /// Deletes the word after the cursor.
    DeleteWordForward,
    /// Moves one char left.
    Left,
    /// Moves one char right.
    Right,
    /// Moves to the start of the word before.
    WordLeft,
    /// Moves to the end of the word after.
    WordRight,
    /// Moves to the start.
    Start,
    /// Moves to the end.
    End,
}

impl Edit {
    /// The edit a key asks for. Takes both forms a terminal sends for macOS shortcuts:
    /// `⌘⌫` or `^U`, `⌥⌫` (`ESC DEL`) or `^W`, `⌥⌦` or `ESC d`, `⌥←→` or `ESC b` / `ESC f`,
    /// `⌘←→` or `^A` / `^E`.
    #[must_use]
    pub fn from_key(key: KeyEvent) -> Option<Self> {
        let command = key.modifiers.contains(KeyModifiers::SUPER);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let option = key.modifiers.contains(KeyModifiers::ALT);
        let edit = match key.code {
            KeyCode::Backspace if command => Self::ClearToStart,
            KeyCode::Char('u') if control => Self::ClearToStart,
            KeyCode::Backspace if option => Self::DeleteWordBack,
            KeyCode::Char('w') if control => Self::DeleteWordBack,
            KeyCode::Delete | KeyCode::Char('d') if option => Self::DeleteWordForward,
            KeyCode::Left if command => Self::Start,
            KeyCode::Char('a') if control => Self::Start,
            KeyCode::Right if command => Self::End,
            KeyCode::Char('e') if control => Self::End,
            KeyCode::Left | KeyCode::Char('b') if option => Self::WordLeft,
            KeyCode::Right | KeyCode::Char('f') if option => Self::WordRight,
            KeyCode::Home => Self::Start,
            KeyCode::End => Self::End,
            KeyCode::Left => Self::Left,
            KeyCode::Right => Self::Right,
            KeyCode::Backspace => Self::Backspace,
            KeyCode::Delete => Self::Delete,
            KeyCode::Char(letter) if !(command || control || option) => Self::Insert(letter),
            _ => return None,
        };
        Some(edit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::TextInput;

    const COMMAND: KeyModifiers = KeyModifiers::SUPER;
    const CONTROL: KeyModifiers = KeyModifiers::CONTROL;
    const OPTION: KeyModifiers = KeyModifiers::ALT;

    /// `value` typed, cursor moved `left` chars back, then `key` pressed.
    fn press(value: &str, left: usize, code: KeyCode, modifiers: KeyModifiers) -> TextInput {
        let mut input = TextInput::from(value);
        (0..left).for_each(|_| input.apply(Edit::Left));
        if let Some(edit) = Edit::from_key(KeyEvent::new(code, modifiers)) {
            input.apply(edit);
        }
        input
    }

    #[test]
    fn command_backspace_clears_to_start() {
        let input = press("Partager une ville", 5, KeyCode::Backspace, COMMAND);
        assert_eq!((input.value().as_str(), input.cursor()), ("ville", 0));
    }

    #[test]
    fn control_u_clears_to_start() {
        let input = press("Partager une ville", 5, KeyCode::Char('u'), CONTROL);
        assert_eq!((input.value().as_str(), input.cursor()), ("ville", 0));
    }

    #[test]
    fn option_backspace_deletes_the_word_before() {
        let input = press("Partager une ville", 0, KeyCode::Backspace, OPTION);
        assert_eq!(
            (input.value().as_str(), input.cursor()),
            ("Partager une ", 13)
        );
    }

    #[test]
    fn control_w_deletes_the_word_before() {
        let input = press("Partager une ville", 0, KeyCode::Char('w'), CONTROL);
        assert_eq!(
            (input.value().as_str(), input.cursor()),
            ("Partager une ", 13)
        );
    }

    #[test]
    fn option_delete_deletes_the_word_after() {
        let input = press("Partager une ville", 10, KeyCode::Delete, OPTION);
        assert_eq!(
            (input.value().as_str(), input.cursor()),
            ("Partager ville", 8)
        );
    }

    #[test]
    fn escape_d_deletes_the_word_after() {
        let input = press("Partager une ville", 10, KeyCode::Char('d'), OPTION);
        assert_eq!(
            (input.value().as_str(), input.cursor()),
            ("Partager ville", 8)
        );
    }

    #[test]
    fn option_left_jumps_to_the_word_before() {
        let input = press("Partager une ville", 0, KeyCode::Left, OPTION);
        assert_eq!(input.cursor(), 13);
    }

    #[test]
    fn escape_b_jumps_to_the_word_before() {
        let input = press("Partager une ville", 0, KeyCode::Char('b'), OPTION);
        assert_eq!(input.cursor(), 13);
    }

    #[test]
    fn option_right_jumps_past_the_word_after() {
        let input = press("Partager une ville", 10, KeyCode::Right, OPTION);
        assert_eq!(input.cursor(), 12);
    }

    #[test]
    fn escape_f_jumps_past_the_word_after() {
        let input = press("Partager une ville", 10, KeyCode::Char('f'), OPTION);
        assert_eq!(input.cursor(), 12);
    }

    #[test]
    fn command_left_moves_to_start() {
        let input = press("Partager une ville", 0, KeyCode::Left, COMMAND);
        assert_eq!(input.cursor(), 0);
    }

    #[test]
    fn control_a_moves_to_start() {
        let input = press("Partager une ville", 0, KeyCode::Char('a'), CONTROL);
        assert_eq!(input.cursor(), 0);
    }

    #[test]
    fn command_right_moves_to_end() {
        let input = press("Partager une ville", 18, KeyCode::Right, COMMAND);
        assert_eq!(input.cursor(), 18);
    }

    #[test]
    fn control_e_moves_to_end() {
        let input = press("Partager une ville", 18, KeyCode::Char('e'), CONTROL);
        assert_eq!(input.cursor(), 18);
    }

    #[test]
    fn left_moves_one_char_back() {
        let input = press("ville", 0, KeyCode::Left, KeyModifiers::NONE);
        assert_eq!(input.cursor(), 4);
    }

    #[test]
    fn right_moves_one_char_on() {
        let input = press("ville", 2, KeyCode::Right, KeyModifiers::NONE);
        assert_eq!(input.cursor(), 4);
    }

    #[test]
    fn a_plain_letter_is_typed() {
        let input = press("vill", 0, KeyCode::Char('e'), KeyModifiers::NONE);
        assert_eq!(input.value(), "ville");
    }

    #[test]
    fn a_shifted_letter_is_typed() {
        let input = press("", 0, KeyCode::Char('V'), KeyModifiers::SHIFT);
        assert_eq!(input.value(), "V");
    }
}
