//! Styles beyond a text tone: fills, carets, project hues.

use ratatui::style::{Color, Modifier, Style};

use super::colors;

/// Row under the cursor.
pub const SELECTED_ROW: Style = Style::new().bg(colors::SELECTION);
/// Row out of the selection while there is one: secondary.
pub const MUTED_ROW: Style = Style::new().fg(colors::DIM).remove_modifier(Modifier::BOLD);
/// Title of a picked row: its colors, bold.
pub const MARKED_TITLE: Style = Style::new().add_modifier(Modifier::BOLD);
/// Title of a plan step done: crossed out.
pub const DONE_STEP: Style = Style::new().add_modifier(Modifier::CROSSED_OUT);
/// Text a search found: yellow, underlined.
pub const FOUND: Style = Style::new()
    .fg(colors::FOUND)
    .add_modifier(Modifier::UNDERLINED);
/// Block caret of a text field.
pub const CARET: Style = Style::new().fg(colors::BACKGROUND).bg(colors::FOREGROUND);
/// Name of a sprint in its bracket.
pub const SPRINT_NAME: Style = Style::new().fg(colors::DIM).add_modifier(Modifier::ITALIC);

/// Tab of the open project: filled with its hue.
#[must_use]
pub const fn open_tab(hue: Color) -> Style {
    Style::new()
        .fg(colors::BACKGROUND)
        .bg(hue)
        .add_modifier(Modifier::BOLD)
}

/// Tab of the open project while the tabs have the keys: filled white.
#[must_use]
pub const fn focused_tab() -> Style {
    Style::new()
        .fg(colors::BACKGROUND)
        .bg(colors::FOREGROUND)
        .add_modifier(Modifier::BOLD)
}

/// Name of a project in its hue, beside something that runs in it.
#[must_use]
pub const fn project_name(hue: Color) -> Style {
    Style::new().fg(hue)
}

/// Name of a project that has something going on.
#[must_use]
pub const fn busy_tab(hue: Color) -> Style {
    Style::new().fg(hue)
}

/// Name of the project a screen belongs to, in its hue.
#[must_use]
pub const fn project_title(hue: Color) -> Style {
    Style::new().fg(hue).add_modifier(Modifier::BOLD)
}
