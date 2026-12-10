use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Widget,
};

use super::{gap, width_of};
use crate::theme::{Tone, spacing, styles};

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
    hue: Color,
    state: TabState,
    focused: bool,
}

impl<'a> Tab<'a> {
    /// A tab for the project `name`, in its `hue`.
    #[must_use]
    pub const fn new(name: &'a str, hue: Color, state: TabState) -> Self {
        Self {
            name,
            hue,
            state,
            focused: false,
        }
    }

    /// Fills the open tab white: the tabs have the keys.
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
        let hue = self.hue;
        let style = match self.state {
            TabState::Open if self.focused => styles::focused_tab(),
            TabState::Open => styles::open_tab(hue),
            TabState::Busy => styles::busy_tab(hue),
            TabState::Quiet => Style::from(Tone::Dim),
        };
        Line::from(vec![
            gap(spacing::TAB_PADDING).style(style),
            Span::styled(self.name, style),
            gap(spacing::TAB_PADDING).style(style),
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
    use crate::{
        components::snapshot::{draw, styled},
        theme::{ProjectHue, colors},
    };

    const HUE: Color = ProjectHue::Cyan.color();

    #[test]
    fn open_tab_fills_its_hue() -> anyhow::Result<()> {
        let backend = draw(Tab::new("weathr", HUE, TabState::Open), 8, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(0, 0)], styles::open_tab(HUE)));
        assert!(styled(&backend.buffer()[(7, 0)], styles::open_tab(HUE)));
        Ok(())
    }

    #[test]
    fn busy_tab_writes_in_its_hue() -> anyhow::Result<()> {
        let backend = draw(Tab::new("weathr", HUE, TabState::Busy), 8, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(1, 0)].fg, HUE);
        Ok(())
    }

    #[test]
    fn quiet_tab_is_dim() -> anyhow::Result<()> {
        let backend = draw(Tab::new("MacSnow", HUE, TabState::Quiet), 9, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(1, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn width_pads_the_name() {
        assert_eq!(Tab::new("weathr", HUE, TabState::Quiet).width(), 8);
    }

    #[test]
    fn a_focused_tab_fills_white_without_growing() -> anyhow::Result<()> {
        let tab = Tab::new("weathr", HUE, TabState::Open).focused();
        assert_eq!(tab.width(), Tab::new("weathr", HUE, TabState::Open).width());
        let backend = draw(tab, 8, 1)?;
        insta::assert_snapshot!(backend);
        for x in 0..8 {
            assert!(styled(&backend.buffer()[(x, 0)], styles::focused_tab()));
        }
        Ok(())
    }
}
