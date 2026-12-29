//! Colors by role, dark palette of the validated prototype.

use ratatui::style::Color;

/// Main text.
pub const FOREGROUND: Color = Color::Rgb(242, 243, 245);
/// Terminal background, used as text on filled shapes.
pub const BACKGROUND: Color = Color::Rgb(14, 16, 20);
/// Secondary text: labels, numbers, hints.
pub const DIM: Color = Color::Rgb(115, 119, 127);
/// A question quoted under its task: brighter than [`DIM`], quieter than the text.
pub const SECONDARY: Color = Color::Rgb(180, 184, 192);
/// Structure: rails, borders, empty progress cells.
pub const FAINT: Color = Color::Rgb(70, 73, 80);
/// Background of the row under the cursor.
pub const SELECTION: Color = Color::Rgb(38, 42, 51);
/// Clickable text.
pub const LINK: Color = Color::Rgb(111, 168, 255);
/// Something waits for an answer.
pub const QUESTION: Color = Color::Rgb(197, 140, 242);
/// The question color dimmed toward the background, the low point of its pulse.
pub const QUESTION_DIM: Color = Color::Rgb(74, 58, 90);
/// Something failed or is blocked.
pub const DANGER: Color = Color::Rgb(239, 107, 107);
/// Something is ready or finished well.
pub const SUCCESS: Color = Color::Rgb(127, 209, 138);
/// Behind a line telling something was added: the success color faded into the background.
pub const SUCCESS_SOFT: Color = Color::Rgb(31, 45, 38);
/// Behind a line telling something was removed: the danger color faded into the background.
pub const DANGER_SOFT: Color = Color::Rgb(48, 30, 33);
/// Something needs care soon.
pub const WARNING: Color = Color::Rgb(240, 160, 75);
/// Tasks the user picked.
pub const MARK: Color = Color::Rgb(111, 168, 255);
/// Something is in progress.
pub const RUNNING: Color = Color::Rgb(111, 168, 255);
/// Text a search found.
pub const FOUND: Color = Color::Rgb(240, 208, 96);

/// Steps of one question pulse: one cycle per second at the 100 ms tick.
pub const QUESTION_PULSE_STEPS: usize = 10;

// A cosine from `QUESTION` down to `QUESTION_DIM` and back.
const QUESTION_PULSE: [Color; QUESTION_PULSE_STEPS] = [
    QUESTION,
    Color::Rgb(185, 132, 227),
    Color::Rgb(155, 112, 189),
    Color::Rgb(116, 86, 143),
    Color::Rgb(86, 66, 105),
    QUESTION_DIM,
    Color::Rgb(86, 66, 105),
    Color::Rgb(116, 86, 143),
    Color::Rgb(155, 112, 189),
    Color::Rgb(185, 132, 227),
];

/// The question color at pulse `step`, below [`QUESTION_PULSE_STEPS`]: bright, then dim halfway.
#[must_use]
pub const fn question_pulse(step: usize) -> Color {
    QUESTION_PULSE[step]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_pulse_starts_bright_and_dims_halfway() {
        assert_eq!(question_pulse(0), QUESTION);
        assert_eq!(question_pulse(5), QUESTION_DIM);
    }
}
