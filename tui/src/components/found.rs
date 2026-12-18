use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::theme::styles;

/// Drawn over an area already drawn: its text goes secondary, each place `query` shows in a
/// line, case aside, yellow and underlined. Fills, such as the cursor's row, stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found<'a> {
    query: &'a str,
}

impl<'a> Found<'a> {
    /// Marks where `query` shows.
    #[must_use]
    pub const fn new(query: &'a str) -> Self {
        Self { query }
    }
}

impl Widget for Found<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let query: Vec<String> = self.query.chars().map(|c| c.to_lowercase().collect()).collect();
        for y in area.top()..area.bottom() {
            // A wide glyph's second cell holds no symbol: it is no letter to match.
            let cells: Vec<(u16, String)> = (area.left()..area.right())
                .filter_map(|x| {
                    let symbol = buf[(x, y)].symbol();
                    (!symbol.is_empty()).then(|| (x, symbol.to_lowercase()))
                })
                .collect();
            for x in area.left()..area.right() {
                buf[(x, y)].set_style(styles::MUTED_ROW);
            }
            if query.is_empty() || cells.len() < query.len() {
                continue;
            }
            for start in 0..=cells.len() - query.len() {
                let here = &cells[start..start + query.len()];
                if here.iter().map(|(_, symbol)| symbol).eq(query.iter()) {
                    for (x, _) in here {
                        buf[(*x, y)].set_style(styles::FOUND);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{style::Style, text::Line};

    use crate::{
        components::snapshot::styled,
        theme::{Tone, colors},
    };

    fn marked(text: &str, query: &str) -> Buffer {
        let area = Rect::new(0, 0, 20, 1);
        let mut buf = Buffer::empty(area);
        Line::styled(text, Tone::Strong).render(area, &mut buf);
        buf.set_style(Rect::new(0, 0, 3, 1), styles::SELECTED_ROW);
        Found::new(query).render(area, &mut buf);
        buf
    }

    #[test]
    fn marks_each_match_whatever_its_case() {
        let buf = marked("Timeline time", "tim");
        for x in [0, 1, 2, 9, 10, 11] {
            assert!(styled(&buf[(x, 0)], styles::FOUND), "cell {x} is found");
        }
        assert!(styled(&buf[(3, 0)], Style::new().fg(colors::DIM)));
        assert!(!buf[(3, 0)].modifier.contains(ratatui::style::Modifier::BOLD));
    }

    #[test]
    fn keeps_the_fills() {
        let buf = marked("Timeline", "x");
        assert!(styled(&buf[(0, 0)], styles::SELECTED_ROW));
        assert!(styled(&buf[(0, 0)], Style::new().fg(colors::DIM)));
    }
}
