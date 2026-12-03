use crate::theme::spacing;

/// The first line a list shows, kept from one frame to the next: it moves only when the cursor
/// comes within [`spacing::SCROLL_PADDING`] lines of an edge, never past the list's ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Scroll {
    top: u16,
}

impl Scroll {
    /// The first line to show of a list `total` lines long in a view `height` lines tall,
    /// `cursor` on that line when the list has the keys. Kept for the next frame.
    pub fn follow(&mut self, cursor: Option<u16>, height: u16, total: u16) -> u16 {
        let padding = spacing::SCROLL_PADDING.min(height.saturating_sub(1) / 2);
        if let Some(cursor) = cursor {
            let lowest = cursor
                .saturating_add(padding)
                .saturating_add(1)
                .saturating_sub(height);
            self.top = self.top.max(lowest).min(cursor.saturating_sub(padding));
        }
        self.top = self.top.min(total.saturating_sub(height));
        self.top
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(scroll: &mut Scroll, cursors: impl IntoIterator<Item = u16>) -> Vec<u16> {
        cursors
            .into_iter()
            .map(|cursor| scroll.follow(Some(cursor), 10, 30))
            .collect()
    }

    #[test]
    fn scrolls_down_once_the_cursor_nears_the_bottom_edge() {
        assert_eq!(walk(&mut Scroll::default(), 5..=9), [0, 0, 0, 1, 2]);
    }

    #[test]
    fn moving_back_up_moves_the_cursor_not_the_view() {
        let mut scroll = Scroll::default();
        walk(&mut scroll, 0..=12);
        assert_eq!(walk(&mut scroll, (5..=12).rev()), [5, 5, 5, 5, 5, 5, 4, 3]);
    }

    #[test]
    fn stops_at_the_end_of_the_list() {
        let mut scroll = Scroll::default();
        assert_eq!(walk(&mut scroll, [29]), [20]);
    }

    #[test]
    fn keeps_its_place_without_a_cursor() {
        let mut scroll = Scroll::default();
        walk(&mut scroll, [15]);
        assert_eq!(scroll.follow(None, 10, 30), 8);
    }

    #[test]
    fn a_shorter_list_shows_from_its_first_line() {
        let mut scroll = Scroll::default();
        walk(&mut scroll, [15]);
        assert_eq!(scroll.follow(None, 10, 6), 0);
    }
}
