use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::theme::styles;

/// Drawn over an area already drawn: its text goes secondary, its fills stay. What waits on the
/// user stands out from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Muted;

impl Widget for Muted {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(area, styles::MUTED_ROW);
    }
}
