//! Primitives: pure widgets drawn from props, styled with theme tokens only. They know no domain type.

mod badge;
mod dialog;
mod empty_state;
mod found;
mod link;
mod list;
mod muted;
mod nav_bar;
mod panel;
mod progress;
mod row;
mod scroll;
mod shortcut;
mod sprint_bracket;
mod tab;
mod tab_bar;
mod text_field;
mod toolbar;
mod viewport;
mod wrap;

pub use badge::Badge;
pub use dialog::Dialog;
pub use empty_state::EmptyState;
pub use found::Found;
pub use link::{Link, PlacedLink};
pub use list::{List, ListLine, ListMove};
pub use muted::Muted;
pub use nav_bar::NavBar;
pub use panel::Panel;
pub use progress::Progress;
pub use row::{Emphasis, Row};
pub use scroll::Scroll;
pub use shortcut::Shortcut;
pub use sprint_bracket::SprintBracket;
pub use tab::{Tab, TabState};
pub use tab_bar::{TabBar, TabScroll};
pub use text_field::{Edit, TextField, TextInput};
pub use toolbar::Toolbar;
pub use viewport::Viewport;
pub use wrap::wrap;

use ratatui::text::{Line, Span};

/// Blank cells, sized by a spacing token.
pub(crate) fn gap(cells: u16) -> Span<'static> {
    Span::raw(" ".repeat(usize::from(cells)))
}

/// Width of a line in cells, saturated to what a terminal can hold.
pub(crate) fn width_of(line: &Line) -> u16 {
    u16::try_from(line.width()).unwrap_or(u16::MAX)
}

#[cfg(test)]
pub(crate) mod snapshot {
    use ratatui::{Terminal, backend::TestBackend, buffer::Cell, style::Style, widgets::Widget};

    /// Draws one widget alone on a terminal of the given size.
    pub(crate) fn draw(
        widget: impl Widget,
        width: u16,
        height: u16,
    ) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(width, height))?;
        terminal.draw(|frame| frame.render_widget(widget, frame.area()))?;
        Ok(terminal.backend().clone())
    }

    /// Whether `cell` shows every color and modifier `style` sets.
    pub(crate) fn styled(cell: &Cell, style: impl Into<Style>) -> bool {
        let style = style.into();
        style.fg.is_none_or(|fg| fg == cell.fg)
            && style.bg.is_none_or(|bg| bg == cell.bg)
            && cell.modifier.contains(style.add_modifier)
    }
}
