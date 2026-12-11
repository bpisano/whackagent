use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::Rect,
};

use super::{PlacedLink, Viewport};

/// What one line of a list's page holds for its cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListLine<T> {
    /// Nothing drawn: a section ends there.
    Blank,
    /// Drawn, but the cursor never stands on it.
    Text,
    /// A row the cursor stands on.
    Row(T),
}

/// Where a key moves a list's cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMove {
    /// The row above.
    Up,
    /// The row below.
    Down,
    /// The first row of the cursor's section, of the section above once there.
    SectionUp,
    /// The first row of the next section.
    SectionDown,
}

impl ListMove {
    /// The move a key asks for: `↑` or `k`, `↓` or `j`, `{`, `}`.
    #[must_use]
    pub const fn from_key(key: KeyEvent) -> Option<Self> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => Some(Self::Up),
            KeyCode::Down | KeyCode::Char('j') => Some(Self::Down),
            KeyCode::Char('{') => Some(Self::SectionUp),
            KeyCode::Char('}') => Some(Self::SectionDown),
            _ => None,
        }
    }
}

/// A list's page line by line, top to bottom. Its sections are the blocks of lines between
/// blank lines: the cursor goes from row to row, never on a blank line, and jumps from section
/// to section. Shown through a [`Viewport`], it scrolls only to keep the cursor clear of the
/// edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List<T> {
    lines: Vec<ListLine<T>>,
}

impl<T: PartialEq> List<T> {
    /// The list of `lines`, top to bottom.
    #[must_use]
    pub const fn new(lines: Vec<ListLine<T>>) -> Self {
        Self { lines }
    }

    /// Lines the page takes.
    #[must_use]
    pub fn height(&self) -> u16 {
        u16::try_from(self.lines.len()).unwrap_or(u16::MAX)
    }

    /// A blank page for the list, in the columns of `area`.
    #[must_use]
    pub fn page(&self, area: Rect) -> Buffer {
        Viewport::page(area, self.height())
    }

    /// The line of `row`, none when the list doesn't hold it.
    #[must_use]
    pub fn line_of(&self, row: &T) -> Option<u16> {
        let line = self.index_of(row)?;
        u16::try_from(line).ok()
    }

    /// The row `to` moves the cursor to from `cursor`, none when it stays put.
    #[must_use]
    pub fn moved(&self, cursor: &T, to: ListMove) -> Option<&T> {
        let at = self.index_of(cursor)?;
        let line = match to {
            ListMove::Up => self.lines[..at].iter().rposition(is_row),
            ListMove::Down => self.first_row(at + 1),
            ListMove::SectionDown => {
                let end = self.lines[at..]
                    .iter()
                    .position(|line| *line == ListLine::Blank)?;
                self.first_row(at + end)
            }
            ListMove::SectionUp => {
                let first = self
                    .first_row(self.section_start(at))
                    .filter(|&first| first < at);
                first.or_else(|| {
                    let above = self.lines[..self.section_start(at)]
                        .iter()
                        .rposition(is_row)?;
                    self.first_row(self.section_start(above))
                })
            }
        }?;
        match &self.lines[line] {
            ListLine::Row(row) => Some(row),
            ListLine::Blank | ListLine::Text => None,
        }
    }

    /// `page` in view, its `links` placed on it, from the line of `cursor` while the list has
    /// the keys.
    #[must_use]
    pub fn viewport(&self, page: Buffer, links: Vec<PlacedLink>, cursor: Option<&T>) -> Viewport {
        Viewport::new(page, links, cursor.and_then(|row| self.line_of(row)))
    }

    fn index_of(&self, row: &T) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| matches!(line, ListLine::Row(on) if on == row))
    }

    /// The first row at or below `line`.
    fn first_row(&self, line: usize) -> Option<usize> {
        let below = self.lines.get(line..)?.iter().position(is_row)?;
        Some(line + below)
    }

    /// The first line of the section holding `line`.
    fn section_start(&self, line: usize) -> usize {
        self.lines[..line]
            .iter()
            .rposition(|line| *line == ListLine::Blank)
            .map_or(0, |blank| blank + 1)
    }
}

const fn is_row<T>(line: &ListLine<T>) -> bool {
    matches!(line, ListLine::Row(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Scroll;
    use ratatui::{text::Line, widgets::Widget};

    /// Rows `1`, `2` and `3` under a title, a blank line, row `4` and its detail, two blank
    /// lines, rows `5` and `6`.
    fn list() -> List<u8> {
        List::new(vec![
            ListLine::Text,
            ListLine::Row(1),
            ListLine::Row(2),
            ListLine::Row(3),
            ListLine::Blank,
            ListLine::Row(4),
            ListLine::Text,
            ListLine::Blank,
            ListLine::Blank,
            ListLine::Row(5),
            ListLine::Row(6),
        ])
    }

    fn walk(list: &List<u8>, from: u8, to: ListMove) -> Vec<u8> {
        let mut seen = Vec::new();
        let mut cursor = from;
        while let Some(&row) = list.moved(&cursor, to) {
            seen.push(row);
            cursor = row;
        }
        seen
    }

    #[test]
    fn up_and_down_go_row_to_row_past_blank_and_text_lines() {
        assert_eq!(walk(&list(), 1, ListMove::Down), [2, 3, 4, 5, 6]);
        assert_eq!(walk(&list(), 6, ListMove::Up), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn closing_brace_lands_on_the_first_row_of_each_next_section() {
        assert_eq!(walk(&list(), 2, ListMove::SectionDown), [4, 5]);
    }

    #[test]
    fn opening_brace_goes_to_its_section_start_then_to_the_section_above() {
        assert_eq!(walk(&list(), 6, ListMove::SectionUp), [5, 4, 1]);
    }

    #[test]
    fn a_row_the_list_lacks_goes_nowhere() {
        assert_eq!(list().moved(&9, ListMove::Down), None);
    }

    #[test]
    fn shows_the_cursor_clear_of_the_bottom_edge() {
        let list = list();
        let area = Rect::new(0, 0, 1, 5);
        let mut page = list.page(area);
        for y in 0..list.height() {
            Line::raw(y.to_string()).render(Rect::new(0, y, 1, 1), &mut page);
        }
        let mut buf = Buffer::empty(area);
        let viewport = list.viewport(page, Vec::new(), Some(&4));
        let _ = viewport.show(area, &mut buf, &mut Scroll::default());
        assert_eq!(buf, Buffer::with_lines(["3", "4", "5", "6", "7"]));
    }
}
