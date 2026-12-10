use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const ESC: u8 = 0x1b;
const DEL: u8 = 0x7f;
/// `^A`: line start, what `⌘←` means.
const LINE_START: u8 = 0x01;
/// `^E`: line end, what `⌘→` means.
const LINE_END: u8 = 0x05;
/// `^U`: clear to the line start, what `⌘⌫` means.
const CLEAR_TO_START: u8 = 0x15;
/// Control turns a char of `@`..`_` (or its lowercase) into its low five bits.
const CONTROL_MASK: u8 = 0x1f;
/// Opens a bracketed paste.
const PASTE_START: &str = "\x1b[200~";
/// Closes a bracketed paste.
const PASTE_END: &str = "\x1b[201~";

/// The bytes a terminal sends for `key`, none for a key it can't send. `application_cursor`:
/// the program asked arrows as `ESC O A` rather than `ESC [ A`.
///
/// macOS shortcuts go out as the readline keys a terminal sends for them, like the TUI's text
/// field reads them: `⌘←→` `^A` / `^E`, `⌘⌫` `^U`, `⌥←→` `ESC b` / `ESC f`. `⇧↵` goes as
/// `⌥↵`, the new line a terminal without the kitty keyboard protocol can send. A `⌘` letter,
/// told only under that protocol, is the outer terminal's shortcut: it types nothing.
pub(super) fn bytes_of(key: KeyEvent, application_cursor: bool) -> Option<Vec<u8>> {
    let command = key.modifiers.contains(KeyModifiers::SUPER);
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    let new_line = key.code == KeyCode::Enter && key.modifiers.contains(KeyModifiers::SHIFT);
    let option = key.modifiers.contains(KeyModifiers::ALT);
    let bytes = match key.code {
        KeyCode::Enter if new_line => return Some(vec![ESC, b'\r']),
        KeyCode::Left if command => vec![LINE_START],
        KeyCode::Right if command => vec![LINE_END],
        KeyCode::Backspace if command => vec![CLEAR_TO_START],
        KeyCode::Left if option => vec![ESC, b'b'],
        KeyCode::Right if option => vec![ESC, b'f'],
        KeyCode::Char(_) if command => return None,
        KeyCode::Char(letter) if control => vec![control_byte(letter)?],
        KeyCode::Char(letter) => letter.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace => vec![DEL],
        KeyCode::Esc => vec![ESC],
        KeyCode::Up => cursor(b'A', key.modifiers, application_cursor),
        KeyCode::Down => cursor(b'B', key.modifiers, application_cursor),
        KeyCode::Right => cursor(b'C', key.modifiers, application_cursor),
        KeyCode::Left => cursor(b'D', key.modifiers, application_cursor),
        KeyCode::Home => cursor(b'H', key.modifiers, application_cursor),
        KeyCode::End => cursor(b'F', key.modifiers, application_cursor),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        _ => return None,
    };
    let arrow_sent_its_modifiers = matches!(
        key.code,
        KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End
    );
    Some(if option && !arrow_sent_its_modifiers {
        [&[ESC], bytes.as_slice()].concat()
    } else {
        bytes
    })
}

/// The bytes a terminal sends for `text` pasted: between paste marks when the program asked
/// for them (`bracketed`), so it gets the text as one paste, raw otherwise. An end mark inside
/// `text` would close the paste early: it is dropped.
pub(super) fn pasted(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        format!("{PASTE_START}{}{PASTE_END}", text.replace(PASTE_END, "")).into_bytes()
    } else {
        text.as_bytes().to_vec()
    }
}

/// `^C` for `c`; `^@` for space, `DEL` for `?`.
fn control_byte(letter: char) -> Option<u8> {
    let byte = u8::try_from(letter).ok()?;
    match byte {
        b' ' => Some(0),
        b'?' => Some(DEL),
        b'@'..=b'_' | b'a'..=b'z' => Some(byte & CONTROL_MASK),
        _ => None,
    }
}

/// A cursor key: `ESC [ A`, `ESC O A` in application mode, `ESC [ 1 ; <m> A` with modifiers.
fn cursor(last: u8, modifiers: KeyModifiers, application_cursor: bool) -> Vec<u8> {
    let code = 1
        + u8::from(modifiers.contains(KeyModifiers::SHIFT))
        + 2 * u8::from(modifiers.contains(KeyModifiers::ALT))
        + 4 * u8::from(modifiers.contains(KeyModifiers::CONTROL));
    if code > 1 {
        format!("\x1b[1;{code}{}", char::from(last)).into_bytes()
    } else if application_cursor {
        vec![ESC, b'O', last]
    } else {
        vec![ESC, b'[', last]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> Option<Vec<u8>> {
        bytes_of(KeyEvent::new(code, modifiers), false)
    }

    #[test]
    fn a_letter_goes_as_its_utf8() {
        assert_eq!(
            press(KeyCode::Char('é'), KeyModifiers::NONE),
            Some("é".as_bytes().to_vec())
        );
    }

    #[test]
    fn control_c_goes_as_its_control_byte() {
        assert_eq!(
            press(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(vec![0x03])
        );
    }

    #[test]
    fn enter_goes_as_a_carriage_return() {
        assert_eq!(press(KeyCode::Enter, KeyModifiers::NONE), Some(vec![b'\r']));
    }

    #[test]
    fn option_enter_goes_with_escape_first() {
        assert_eq!(
            press(KeyCode::Enter, KeyModifiers::ALT),
            Some(vec![ESC, b'\r'])
        );
    }

    #[test]
    fn shift_enter_goes_as_option_enter() {
        assert_eq!(
            press(KeyCode::Enter, KeyModifiers::SHIFT),
            Some(vec![ESC, b'\r'])
        );
    }

    #[test]
    fn shift_option_enter_goes_as_option_enter() {
        assert_eq!(
            press(KeyCode::Enter, KeyModifiers::SHIFT | KeyModifiers::ALT),
            Some(vec![ESC, b'\r'])
        );
    }

    #[test]
    fn a_paste_goes_between_marks_when_the_program_asked_for_them() {
        assert_eq!(pasted("a\rb", true), b"\x1b[200~a\rb\x1b[201~".to_vec());
    }

    #[test]
    fn a_paste_goes_raw_when_the_program_asked_no_marks() {
        assert_eq!(
            pasted("/tmp/capture.png", false),
            b"/tmp/capture.png".to_vec()
        );
    }

    #[test]
    fn an_end_mark_inside_a_paste_is_dropped() {
        assert_eq!(
            pasted("a\x1b[201~b", true),
            b"\x1b[200~ab\x1b[201~".to_vec()
        );
    }

    #[test]
    fn backspace_goes_as_delete() {
        assert_eq!(
            press(KeyCode::Backspace, KeyModifiers::NONE),
            Some(vec![DEL])
        );
    }

    #[test]
    fn an_arrow_follows_the_cursor_mode() {
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(bytes_of(up, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(bytes_of(up, true), Some(b"\x1bOA".to_vec()));
    }

    #[test]
    fn a_shifted_arrow_names_its_modifier() {
        assert_eq!(
            press(KeyCode::Right, KeyModifiers::SHIFT),
            Some(b"\x1b[1;2C".to_vec())
        );
    }

    #[test]
    fn command_arrows_go_to_the_line_ends() {
        assert_eq!(
            press(KeyCode::Left, KeyModifiers::SUPER),
            Some(vec![LINE_START])
        );
        assert_eq!(
            press(KeyCode::Right, KeyModifiers::SUPER),
            Some(vec![LINE_END])
        );
    }

    #[test]
    fn option_arrows_move_by_word() {
        assert_eq!(
            press(KeyCode::Left, KeyModifiers::ALT),
            Some(vec![ESC, b'b'])
        );
        assert_eq!(
            press(KeyCode::Right, KeyModifiers::ALT),
            Some(vec![ESC, b'f'])
        );
    }

    #[test]
    fn option_backspace_deletes_the_word_before() {
        assert_eq!(
            press(KeyCode::Backspace, KeyModifiers::ALT),
            Some(vec![ESC, DEL])
        );
    }

    #[test]
    fn command_backspace_clears_to_the_start() {
        assert_eq!(
            press(KeyCode::Backspace, KeyModifiers::SUPER),
            Some(vec![CLEAR_TO_START])
        );
    }

    #[test]
    fn a_command_letter_types_nothing() {
        assert_eq!(press(KeyCode::Char('c'), KeyModifiers::SUPER), None);
    }

    #[test]
    fn a_key_no_terminal_sends_goes_nowhere() {
        assert_eq!(press(KeyCode::F(5), KeyModifiers::NONE), None);
    }
}
