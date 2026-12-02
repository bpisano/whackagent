use ratatui::{buffer::Buffer, layout::Rect, text::Line, widgets::Widget};

use super::{Tab, gap};
use crate::theme::spacing;

/// The project tabs on one line, cut at the right edge when they overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabBar<'a> {
    tabs: &'a [Tab<'a>],
}

impl<'a> TabBar<'a> {
    /// A bar showing `tabs`, left to right.
    #[must_use]
    pub const fn new(tabs: &'a [Tab<'a>]) -> Self {
        Self { tabs }
    }
}

impl Widget for TabBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut line = Line::default();
        for (index, tab) in self.tabs.iter().enumerate() {
            if index > 0 {
                line.spans.push(gap(spacing::TAB_GAP));
            }
            line.spans.extend(tab.into_line().spans);
        }
        line.render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::{
            TabState,
            snapshot::{draw, styled},
        },
        theme::{colors, styles},
    };

    const TABS: [Tab; 3] = [
        Tab::new("Courriel", TabState::Busy),
        Tab::new("weathr", TabState::Open),
        Tab::new("MacSnow", TabState::Quiet),
    ];

    #[test]
    fn spaces_the_tabs() -> anyhow::Result<()> {
        let backend = draw(TabBar::new(&TABS), 31, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(
            &buffer[(12, 0)],
            styles::open_tab(colors::project("weathr"))
        ));
        assert_eq!(buffer[(23, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn cuts_the_tabs_past_the_width() -> anyhow::Result<()> {
        insta::assert_snapshot!(draw(TabBar::new(&TABS), 16, 1)?);
        Ok(())
    }
}
