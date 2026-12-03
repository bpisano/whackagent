use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
};

use super::{PlacedLink, Scroll};

/// A page taller than its view, drawn whole off screen, then shown from the line that keeps the
/// cursor clear of the edges. Its links land on the frame where they show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewport {
    page: Buffer,
    links: Vec<PlacedLink>,
    cursor: Option<u16>,
}

impl Viewport {
    /// A blank page `height` lines tall, in the columns of `area`.
    #[must_use]
    pub fn page(area: Rect, height: u16) -> Buffer {
        Buffer::empty(Rect::new(area.x, 0, area.width, height))
    }

    /// The view of `page`, its `links` placed on it, `cursor` on that line when the list has the
    /// keys.
    #[must_use]
    pub const fn new(page: Buffer, links: Vec<PlacedLink>, cursor: Option<u16>) -> Self {
        Self {
            page,
            links,
            cursor,
        }
    }

    /// Copies the lines that fit in `area`, from where `scroll` was, moved only to keep the
    /// cursor clear of the edges. The links shown, placed on the frame.
    pub fn show(self, area: Rect, buf: &mut Buffer, scroll: &mut Scroll) -> Vec<PlacedLink> {
        let top = scroll.follow(self.cursor, area.height, self.page.area.height);
        let shown = top..top.saturating_add(area.height);
        for (screen_y, page_y) in (area.top()..area.bottom()).zip(shown.clone()) {
            for x in area.left()..area.right() {
                let (Some(cell), Some(target)) = (
                    self.page.cell(Position::new(x, page_y)),
                    buf.cell_mut(Position::new(x, screen_y)),
                ) else {
                    continue;
                };
                *target = cell.clone();
            }
        }
        self.links
            .into_iter()
            .filter(|link| shown.contains(&link.position.y))
            .map(|link| PlacedLink {
                position: Position::new(link.position.x, link.position.y - top + area.y),
                ..link
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Link;
    use ratatui::{text::Line, widgets::Widget};

    #[test]
    fn shows_the_lines_around_the_cursor_and_their_links() {
        let area = Rect::new(2, 3, 6, 2);
        let mut page = Viewport::page(area, 6);
        for y in 0..6 {
            Line::raw(format!("line {y}")).render(Rect::new(2, y, 6, 1), &mut page);
        }
        let links = vec![
            Link::new("#1", "u1").placed_at(Position::new(2, 1)),
            Link::new("#5", "u5").placed_at(Position::new(2, 5)),
        ];
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 6));
        let shown =
            Viewport::new(page, links, Some(5)).show(area, &mut buf, &mut Scroll::default());
        assert_eq!(
            buf,
            Buffer::with_lines([
                "          ",
                "          ",
                "          ",
                "  line 4  ",
                "  line 5  ",
                "          ",
            ])
        );
        assert_eq!(
            shown,
            vec![Link::new("#5", "u5").placed_at(Position::new(2, 4))]
        );
    }
}
