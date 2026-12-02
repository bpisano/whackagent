//! Colors by role, dark palette of the validated prototype.

use ratatui::style::Color;

/// Main text.
pub const FOREGROUND: Color = Color::Rgb(242, 243, 245);
/// Terminal background, used as text on filled shapes.
pub const BACKGROUND: Color = Color::Rgb(14, 16, 20);
/// Secondary text: labels, numbers, hints.
pub const DIM: Color = Color::Rgb(115, 119, 127);
/// Structure: rails, borders, empty progress cells.
pub const FAINT: Color = Color::Rgb(70, 73, 80);
/// Background of a side panel.
pub const PANEL: Color = Color::Rgb(23, 26, 32);
/// Background of the row under the cursor.
pub const SELECTION: Color = Color::Rgb(38, 42, 51);
/// Clickable text.
pub const LINK: Color = Color::Rgb(111, 168, 255);
/// Something waits for an answer.
pub const QUESTION: Color = Color::Rgb(197, 140, 242);
/// Something failed or is blocked.
pub const DANGER: Color = Color::Rgb(239, 107, 107);
/// Something is ready or finished well.
pub const SUCCESS: Color = Color::Rgb(127, 209, 138);
/// Something needs care soon.
pub const WARNING: Color = Color::Rgb(240, 160, 75);
/// Tasks the user picked.
pub const MARK: Color = Color::Rgb(111, 168, 255);
/// Something is in progress.
pub const RUNNING: Color = Color::Rgb(111, 168, 255);

const PROJECTS: [Color; 6] = [
    Color::Rgb(108, 197, 217),
    Color::Rgb(143, 209, 138),
    Color::Rgb(228, 143, 192),
    Color::Rgb(229, 192, 123),
    Color::Rgb(130, 168, 255),
    Color::Rgb(199, 146, 234),
];

/// The hue of a project, stable for its name wherever its tab moves.
#[must_use]
pub fn project(name: &str) -> Color {
    let hash = name.bytes().fold(5381_u32, |hash, byte| {
        hash.wrapping_mul(33) ^ u32::from(byte)
    });
    let slot = usize::try_from(hash).unwrap_or_default() % PROJECTS.len();
    PROJECTS[slot]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_keeps_its_hue() {
        assert_eq!(project("weathr"), project("weathr"));
    }

    #[test]
    fn projects_spread_over_the_palette() {
        assert_ne!(project("weathr"), project("whackagent"));
    }
}
