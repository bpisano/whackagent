use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Widget,
};

use super::{gap, width_of};
use crate::theme::{Tone, colors, glyphs, spacing, styles};

/// How a project tab reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    /// The project on screen.
    Open,
    /// A live agent or a PR to merge.
    Busy,
    /// Nothing going on.
    Quiet,
}

/// One project tab, in the project's own hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab<'a> {
    name: &'a str,
    state: TabState,
    focused: bool,
}

impl<'a> Tab<'a> {
    /// A tab for the project `name`.
    #[must_use]
    pub const fn new(name: &'a str, state: TabState) -> Self {
        Self {
            name,
            state,
            focused: false,
        }
    }

    /// Marks the tab on both sides, in its padding: the tabs have the keys.
    #[must_use]
    pub const fn focused(self) -> Self {
        Self {
            focused: true,
            ..self
        }
    }

    /// Cells the tab takes.
    #[must_use]
    pub fn width(&self) -> u16 {
        width_of(&self.into_line())
    }

    /// The tab as a line, to compose with other tabs.
    #[must_use]
    pub fn into_line(self) -> Line<'a> {
        let hue = colors::project(self.name);
        let style = match self.state {
            TabState::Open => styles::open_tab(hue),
            TabState::Busy => styles::busy_tab(hue),
            TabState::Quiet => Style::from(Tone::Dim),
        };
        if !self.focused {
            return Line::from(vec![
                gap(spacing::TAB_PADDING).style(style),
                Span::styled(self.name, style),
                gap(spacing::TAB_PADDING).style(style),
            ]);
        }
        let rest = spacing::TAB_PADDING.saturating_sub(1);
        Line::from(vec![
            gap(rest).style(style),
            Span::styled(glyphs::FOCUS_START, style),
            Span::styled(self.name, style),
            Span::styled(glyphs::FOCUS_END, style),
            gap(rest).style(style),
        ])
    }
}

impl Widget for Tab<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.into_line().render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn open_tab_fills_its_hue() -> anyhow::Result<()> {
        let backend = draw(Tab::new("weathr", TabState::Open), 8, 1)?;
        insta::assert_snapshot!(backend);
        let hue = colors::project("weathr");
        assert!(styled(&backend.buffer()[(0, 0)], styles::open_tab(hue)));
        assert!(styled(&backend.buffer()[(7, 0)], styles::open_tab(hue)));
        Ok(())
    }

    #[test]
    fn busy_tab_writes_in_its_hue() -> anyhow::Result<()> {
        let backend = draw(Tab::new("weathr", TabState::Busy), 8, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(1, 0)].fg, colors::project("weathr"));
        Ok(())
    }

    #[test]
    fn quiet_tab_is_dim() -> anyhow::Result<()> {
        let backend = draw(Tab::new("MacSnow", TabState::Quiet), 9, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(1, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn width_pads_the_name() {
        assert_eq!(Tab::new("weathr", TabState::Quiet).width(), 8);
    }

    #[test]
    fn a_focused_tab_marks_its_padding_without_growing() -> anyhow::Result<()> {
        let tab = Tab::new("weathr", TabState::Open).focused();
        assert_eq!(tab.width(), Tab::new("weathr", TabState::Open).width());
        let backend = draw(tab, 8, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(
            &backend.buffer()[(0, 0)],
            styles::open_tab(colors::project("weathr"))
        ));
        Ok(())
    }
}
