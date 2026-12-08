use std::io::{self, Write};

use ratatui::{
    crossterm::{
        event::{
            DisableMouseCapture, EnableMouseCapture, KeyModifiers, MouseButton, MouseEvent,
            MouseEventKind,
        },
        execute,
    },
    layout::{Position, Rect},
};
use vt100::{MouseProtocolEncoding, MouseProtocolMode};

/// Added to a button code when the mouse moves with it held.
const MOTION: u8 = 32;
/// Added to a button code when Shift is held.
const SHIFT: u8 = 4;
/// Added to a button code when Alt is held.
const ALT: u8 = 8;
/// Added to a button code when Control is held.
const CONTROL: u8 = 16;
/// The button code of a release in the default encodings, and of a move with no button.
const NO_BUTTON: u8 = 3;
const WHEEL_UP: u8 = 64;
const WHEEL_DOWN: u8 = 65;
const WHEEL_LEFT: u8 = 66;
const WHEEL_RIGHT: u8 = 67;
/// Added to a value in the default encodings, to make it a printable byte.
const PRINTABLE: u32 = 32;
/// Largest value the default encoding fits in one byte.
const DEFAULT_MAX: u32 = 0xff;
/// Largest value the UTF-8 encoding fits in a char.
const UTF8_MAX: u32 = 0x7ff;

/// A mouse event as the program gets it: its button code, and whether it is a release.
struct Report {
    code: u8,
    release: bool,
}

/// Whether the outer terminal reports the mouse: on only while the program shown asked for it,
/// so the wheel scrolls the outer terminal everywhere else.
#[derive(Debug, Default)]
pub struct MouseCapture {
    on: bool,
}

impl MouseCapture {
    /// Turns the capture on in `out` when `screen` is shown and its program reads the mouse,
    /// off otherwise. Writes nothing when it already matches.
    ///
    /// # Errors
    /// When `out` can't be written.
    pub fn follow(
        &mut self,
        out: &mut impl Write,
        screen: Option<&vt100::Screen>,
    ) -> io::Result<()> {
        let wanted = screen.is_some_and(reads_mouse);
        if wanted == self.on {
            return Ok(());
        }
        if wanted {
            execute!(out, EnableMouseCapture)?;
        } else {
            execute!(out, DisableMouseCapture)?;
        }
        self.on = wanted;
        Ok(())
    }

    /// Turns the capture off in `out`, whatever it was: on exit, and from a panic.
    ///
    /// # Errors
    /// When `out` can't be written.
    pub fn release(out: &mut impl Write) -> io::Result<()> {
        execute!(out, DisableMouseCapture)
    }
}

/// Whether the program on `screen` asked for mouse reports.
fn reads_mouse(screen: &vt100::Screen) -> bool {
    match screen.mouse_protocol_mode() {
        MouseProtocolMode::None => false,
        MouseProtocolMode::Press
        | MouseProtocolMode::PressRelease
        | MouseProtocolMode::ButtonMotion
        | MouseProtocolMode::AnyMotion => true,
    }
}

/// The bytes a terminal sends the program on `screen` for `event`, its screen drawn at `area`:
/// none outside `area`, for an event its mode doesn't report, or a cell its encoding can't say.
/// The left button never goes out: the program doesn't select on drag, so the user selects
/// with the outer terminal's own selection (⌥-drag in iTerm2).
pub(super) fn bytes_of(event: MouseEvent, area: Rect, screen: &vt100::Screen) -> Option<Vec<u8>> {
    let at = Position::new(event.column, event.row);
    if !area.contains(at) {
        return None;
    }
    let column = u32::from(at.x - area.x) + 1;
    let row = u32::from(at.y - area.y) + 1;
    let mode = screen.mouse_protocol_mode();
    let report = report(event.kind, mode)?;
    let modifiers = match mode {
        MouseProtocolMode::Press => 0,
        MouseProtocolMode::None
        | MouseProtocolMode::PressRelease
        | MouseProtocolMode::ButtonMotion
        | MouseProtocolMode::AnyMotion => modifiers_code(event.modifiers),
    };
    let code = report.code + modifiers;
    let classic_code = if report.release {
        NO_BUTTON + modifiers
    } else {
        code
    };
    match screen.mouse_protocol_encoding() {
        MouseProtocolEncoding::Sgr => {
            let end = if report.release { 'm' } else { 'M' };
            Some(format!("\x1b[<{code};{column};{row}{end}").into_bytes())
        }
        MouseProtocolEncoding::Default => {
            classic([classic_code.into(), column, row], DEFAULT_MAX, |value| {
                u8::try_from(value).ok().map(|byte| vec![byte])
            })
        }
        MouseProtocolEncoding::Utf8 => {
            classic([classic_code.into(), column, row], UTF8_MAX, |value| {
                char::from_u32(value).map(|letter| letter.to_string().into_bytes())
            })
        }
    }
}

/// The report for `kind`, none when `mode` doesn't ask for it or `kind` is the left button.
fn report(kind: MouseEventKind, mode: MouseProtocolMode) -> Option<Report> {
    let (wheels, releases, drags, moves) = match mode {
        MouseProtocolMode::None => return None,
        MouseProtocolMode::Press => (false, false, false, false),
        MouseProtocolMode::PressRelease => (true, true, false, false),
        MouseProtocolMode::ButtonMotion => (true, true, true, false),
        MouseProtocolMode::AnyMotion => (true, true, true, true),
    };
    let (code, release) = match kind {
        MouseEventKind::Down(MouseButton::Left)
        | MouseEventKind::Up(MouseButton::Left)
        | MouseEventKind::Drag(MouseButton::Left) => return None,
        MouseEventKind::Down(button) => (button_code(button), false),
        MouseEventKind::Up(button) if releases => (button_code(button), true),
        MouseEventKind::Drag(button) if drags => (button_code(button) + MOTION, false),
        MouseEventKind::Moved if moves => (NO_BUTTON + MOTION, false),
        MouseEventKind::ScrollUp if wheels => (WHEEL_UP, false),
        MouseEventKind::ScrollDown if wheels => (WHEEL_DOWN, false),
        MouseEventKind::ScrollLeft if wheels => (WHEEL_LEFT, false),
        MouseEventKind::ScrollRight if wheels => (WHEEL_RIGHT, false),
        MouseEventKind::Up(_)
        | MouseEventKind::Drag(_)
        | MouseEventKind::Moved
        | MouseEventKind::ScrollUp
        | MouseEventKind::ScrollDown
        | MouseEventKind::ScrollLeft
        | MouseEventKind::ScrollRight => return None,
    };
    Some(Report { code, release })
}

const fn button_code(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    }
}

fn modifiers_code(modifiers: KeyModifiers) -> u8 {
    SHIFT * u8::from(modifiers.contains(KeyModifiers::SHIFT))
        + ALT * u8::from(modifiers.contains(KeyModifiers::ALT))
        + CONTROL * u8::from(modifiers.contains(KeyModifiers::CONTROL))
}

/// `ESC [ M` then each value made printable and written by `write`; none past `max`.
fn classic(values: [u32; 3], max: u32, write: impl Fn(u32) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut bytes = b"\x1b[M".to_vec();
    for value in values {
        let value = value + PRINTABLE;
        if value > max {
            return None;
        }
        bytes.extend(write(value)?);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The conversation's screen, under a nav bar and a gap.
    const AREA: Rect = Rect::new(0, 2, 80, 22);

    fn screen(modes: &[u8]) -> vt100::Parser {
        let mut parser = vt100::Parser::new(22, 80, 0);
        parser.process(modes);
        parser
    }

    fn event(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    #[test]
    fn the_wheel_goes_out_as_sgr_at_the_cell_of_the_conversation() {
        let parser = screen(b"\x1b[?1000h\x1b[?1006h");
        let up = event(MouseEventKind::ScrollUp, 9, 6);
        let down = event(MouseEventKind::ScrollDown, 0, 2);
        assert_eq!(
            bytes_of(up, AREA, parser.screen()),
            Some(b"\x1b[<64;10;5M".to_vec())
        );
        assert_eq!(
            bytes_of(down, AREA, parser.screen()),
            Some(b"\x1b[<65;1;1M".to_vec())
        );
    }

    #[test]
    fn the_wheel_goes_out_in_the_default_encoding_without_sgr() {
        let parser = screen(b"\x1b[?1000h");
        let up = event(MouseEventKind::ScrollUp, 9, 6);
        assert_eq!(
            bytes_of(up, AREA, parser.screen()),
            Some(vec![0x1b, b'[', b'M', 32 + 64, 32 + 10, 32 + 5])
        );
    }

    #[test]
    fn a_release_ends_in_m_in_sgr_and_is_button_3_by_default() {
        let release = event(MouseEventKind::Up(MouseButton::Right), 4, 3);
        let sgr = screen(b"\x1b[?1000h\x1b[?1006h");
        let default = screen(b"\x1b[?1000h");
        assert_eq!(
            bytes_of(release, AREA, sgr.screen()),
            Some(b"\x1b[<2;5;2m".to_vec())
        );
        assert_eq!(
            bytes_of(release, AREA, default.screen()),
            Some(vec![0x1b, b'[', b'M', 32 + 3, 32 + 5, 32 + 2])
        );
    }

    #[test]
    fn a_click_carries_its_modifiers() {
        let parser = screen(b"\x1b[?1000h\x1b[?1006h");
        let click = MouseEvent {
            modifiers: KeyModifiers::CONTROL,
            ..event(MouseEventKind::Down(MouseButton::Right), 0, 2)
        };
        assert_eq!(
            bytes_of(click, AREA, parser.screen()),
            Some(b"\x1b[<18;1;1M".to_vec())
        );
    }

    #[test]
    fn a_release_keeps_its_modifiers_in_the_default_encodings() {
        let release = MouseEvent {
            modifiers: KeyModifiers::SHIFT,
            ..event(MouseEventKind::Up(MouseButton::Middle), 4, 3)
        };
        let default = screen(b"\x1b[?1000h");
        let utf8 = screen(b"\x1b[?1000h\x1b[?1005h");
        let expected = vec![0x1b, b'[', b'M', 32 + 3 + 4, 32 + 5, 32 + 2];
        assert_eq!(
            bytes_of(release, AREA, default.screen()),
            Some(expected.clone())
        );
        assert_eq!(bytes_of(release, AREA, utf8.screen()), Some(expected));
    }

    #[test]
    fn x10_gets_clicks_without_modifiers_and_no_wheel() {
        let parser = screen(b"\x1b[?9h");
        let click = MouseEvent {
            modifiers: KeyModifiers::CONTROL,
            ..event(MouseEventKind::Down(MouseButton::Middle), 4, 3)
        };
        let up = event(MouseEventKind::ScrollUp, 4, 3);
        assert_eq!(
            bytes_of(click, AREA, parser.screen()),
            Some(vec![0x1b, b'[', b'M', 32 + 1, 32 + 5, 32 + 2])
        );
        assert_eq!(bytes_of(up, AREA, parser.screen()), None);
    }

    #[test]
    fn the_left_button_never_goes_out_but_the_wheel_does() {
        let parser = screen(b"\x1b[?1002h\x1b[?1006h");
        let left = [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
        ];
        for kind in left {
            assert_eq!(bytes_of(event(kind, 4, 3), AREA, parser.screen()), None);
        }
        let up = event(MouseEventKind::ScrollUp, 4, 3);
        assert_eq!(
            bytes_of(up, AREA, parser.screen()),
            Some(b"\x1b[<64;5;2M".to_vec())
        );
    }

    #[test]
    fn nothing_goes_out_above_the_conversation() {
        let parser = screen(b"\x1b[?1000h\x1b[?1006h");
        let on_nav_bar = event(MouseEventKind::ScrollUp, 9, 0);
        assert_eq!(bytes_of(on_nav_bar, AREA, parser.screen()), None);
    }

    #[test]
    fn nothing_goes_out_when_the_program_reads_no_mouse() {
        let parser = screen(b"");
        let up = event(MouseEventKind::ScrollUp, 9, 6);
        assert_eq!(bytes_of(up, AREA, parser.screen()), None);
    }

    #[test]
    fn a_move_goes_out_only_when_the_program_asks_for_every_move() {
        let moved = event(MouseEventKind::Moved, 9, 6);
        let clicks_only = screen(b"\x1b[?1000h\x1b[?1006h");
        let every_move = screen(b"\x1b[?1003h\x1b[?1006h");
        assert_eq!(bytes_of(moved, AREA, clicks_only.screen()), None);
        assert_eq!(
            bytes_of(moved, AREA, every_move.screen()),
            Some(b"\x1b[<35;10;5M".to_vec())
        );
    }

    #[test]
    fn a_cell_past_the_default_encoding_goes_nowhere() {
        let mut parser = vt100::Parser::new(22, 300, 0);
        parser.process(b"\x1b[?1000h");
        let far = event(MouseEventKind::ScrollUp, 250, 2);
        let wide = Rect::new(0, 2, 300, 22);
        assert_eq!(bytes_of(far, wide, parser.screen()), None);
    }

    fn captured(parser: Option<&vt100::Parser>, capture: &mut MouseCapture) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        capture.follow(&mut out, parser.map(vt100::Parser::screen))?;
        Ok(out)
    }

    fn enable() -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        execute!(out, EnableMouseCapture)?;
        Ok(out)
    }

    fn disable() -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        execute!(out, DisableMouseCapture)?;
        Ok(out)
    }

    #[test]
    fn the_capture_turns_on_once_the_program_reads_the_mouse() -> io::Result<()> {
        let mut capture = MouseCapture::default();
        let reading = screen(b"\x1b[?1000h");
        assert_eq!(captured(Some(&reading), &mut capture)?, enable()?);
        assert_eq!(captured(Some(&reading), &mut capture)?, Vec::<u8>::new());
        Ok(())
    }

    #[test]
    fn the_capture_stays_off_for_a_program_that_reads_no_mouse() -> io::Result<()> {
        let mut capture = MouseCapture::default();
        assert_eq!(
            captured(Some(&screen(b"")), &mut capture)?,
            Vec::<u8>::new()
        );
        assert_eq!(captured(None, &mut capture)?, Vec::<u8>::new());
        Ok(())
    }

    #[test]
    fn the_capture_turns_off_when_the_mode_goes_off_or_the_conversation_is_left() -> io::Result<()>
    {
        let mut capture = MouseCapture::default();
        let reading = screen(b"\x1b[?1000h");
        let stopped = screen(b"\x1b[?1000h\x1b[?1000l");
        captured(Some(&reading), &mut capture)?;
        assert_eq!(captured(Some(&stopped), &mut capture)?, disable()?);
        captured(Some(&reading), &mut capture)?;
        assert_eq!(captured(None, &mut capture)?, disable()?);
        Ok(())
    }
}
