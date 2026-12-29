use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};

use super::{Tab, gap, width_of};
use crate::theme::{Tone, glyphs, spacing};

/// The project tabs on one line, whole tabs only. Drawn as a [`StatefulWidget`], it scrolls from
/// where it was, only to keep a tab of margin around the open one, and puts a chevron on each
/// side that hides tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabBar<'a> {
    tabs: &'a [Tab<'a>],
    open: Option<usize>,
    add: Option<&'a str>,
}

/// The first tab a [`TabBar`] shows, kept from one frame to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TabScroll {
    first: usize,
}

impl<'a> TabBar<'a> {
    /// A bar showing `tabs`, left to right, kept in view around the tab at `open`.
    #[must_use]
    pub const fn new(tabs: &'a [Tab<'a>], open: Option<usize>) -> Self {
        Self {
            tabs,
            open,
            add: None,
        }
    }

    /// The same bar ending with `add`, secondary: the key that adds a tab, always in sight.
    #[must_use]
    pub const fn with_add(self, add: &'a str) -> Self {
        Self {
            add: Some(add),
            ..self
        }
    }

    /// What ends the bar: the key adding a tab, a gap before it once there are tabs.
    fn ending(&self) -> Line<'a> {
        let Some(add) = self.add else {
            return Line::default();
        };
        let before = if self.tabs.is_empty() {
            0
        } else {
            spacing::TAB_GAP
        };
        Line::from(vec![
            gap(before + spacing::TAB_PADDING),
            Span::styled(add, Tone::Dim),
            gap(spacing::TAB_PADDING),
        ])
    }

    /// End, past the last tab, of the tabs that fit whole in `width` from `first`, chevrons
    /// counted.
    fn end(&self, first: usize, width: u16) -> usize {
        let count = self.tabs.len();
        let mut used = if first > 0 {
            spacing::TAB_CHEVRON_WIDTH
        } else {
            0
        };
        let mut end = first;
        for (index, tab) in self.tabs.iter().enumerate().skip(first) {
            let gap = if index > first { spacing::TAB_GAP } else { 0 };
            let next = used.saturating_add(gap).saturating_add(tab.width());
            let chevron = if index + 1 < count {
                spacing::TAB_CHEVRON_WIDTH
            } else {
                0
            };
            if next.saturating_add(chevron) > width {
                break;
            }
            used = next;
            end = index + 1;
        }
        end
    }

    fn scroll(&self, scroll: &mut TabScroll, width: u16) -> usize {
        let count = self.tabs.len();
        scroll.first = scroll.first.min(count.saturating_sub(1));
        if let Some(open) = self.open {
            scroll.first = scroll.first.min(open.saturating_sub(1));
            let right = (open + 1).min(count.saturating_sub(1));
            while self.end(scroll.first, width) <= right && scroll.first < open {
                scroll.first += 1;
            }
        }
        while scroll.first > 0 && self.end(scroll.first - 1, width) >= count {
            scroll.first -= 1;
        }
        scroll.first
    }
}

impl StatefulWidget for TabBar<'_> {
    type State = TabScroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        let ending = self.ending();
        let width = area.width.saturating_sub(width_of(&ending));
        let first = self.scroll(scroll, width);
        let end = self.end(first, width).max(first + 1).min(self.tabs.len());
        let mut line = Line::default();
        for (index, tab) in self.tabs.iter().enumerate().take(end).skip(first) {
            if index > first {
                line.spans.push(gap(spacing::TAB_GAP));
            }
            line.spans.extend(tab.into_line().spans);
        }
        let chevron = |hidden: bool| {
            Constraint::Length(if hidden {
                spacing::TAB_CHEVRON_WIDTH
            } else {
                0
            })
        };
        let tabs = if end < self.tabs.len() {
            Constraint::Fill(1)
        } else {
            Constraint::Max(width_of(&line))
        };
        let [left, middle, right, after] = Layout::horizontal([
            chevron(first > 0),
            tabs,
            chevron(end < self.tabs.len()),
            Constraint::Length(width_of(&ending)),
        ])
        .flex(Flex::Start)
        .areas(area);
        let tone = Style::from(Tone::Strong);
        Line::styled(glyphs::CHEVRON_LEFT, tone).render(left, buf);
        Line::styled(glyphs::CHEVRON_RIGHT, tone)
            .right_aligned()
            .render(right, buf);
        line.render(middle, buf);
        ending.render(after, buf);
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::{
        components::{TabState, snapshot::styled},
        theme::{ProjectHue, colors, styles},
    };

    const TABS: [Tab; 3] = [
        Tab::new("Courriel", ProjectHue::Rose.color(), TabState::Busy),
        Tab::new("weathr", ProjectHue::Cyan.color(), TabState::Open),
        Tab::new("MacSnow", ProjectHue::Lime.color(), TabState::Quiet),
    ];

    const MANY: [&str; 10] = [
        "whackagent",
        "RPN-Calculator",
        "whackTV",
        "Vue",
        "weathr",
        "Courriel",
        "french-map",
        "MacSnow",
        "Cocorico_iOS",
        "Fable",
    ];

    fn line(open: usize, scroll: &mut TabScroll) -> anyhow::Result<String> {
        let tabs: Vec<Tab> = MANY
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let state = if index == open {
                    TabState::Open
                } else {
                    TabState::Quiet
                };
                Tab::new(name, ProjectHue::Cyan.color(), state)
            })
            .collect();
        let mut terminal = Terminal::new(TestBackend::new(50, 1))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(TabBar::new(&tabs, Some(open)), frame.area(), scroll);
        })?;
        let buffer = terminal.backend().buffer();
        Ok((0..50).map(|x| buffer[(x, 0)].symbol()).collect())
    }

    #[test]
    fn spaces_the_tabs() -> anyhow::Result<()> {
        let backend = draw_bar(&TABS, Some(1), 31)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(styled(
            &buffer[(12, 0)],
            styles::open_tab(ProjectHue::Cyan.color())
        ));
        assert_eq!(buffer[(23, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn shows_whole_tabs_and_a_chevron_where_tabs_hide() -> anyhow::Result<()> {
        let backend = draw_bar(&TABS, Some(0), 16)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(15, 0)], Tone::Strong));
        Ok(())
    }

    #[test]
    fn the_first_project_shows_only_the_right_chevron() -> anyhow::Result<()> {
        let shown = line(0, &mut TabScroll::default())?;
        insta::assert_snapshot!(shown);
        assert!(!shown.starts_with(glyphs::CHEVRON_LEFT));
        assert!(shown.ends_with(glyphs::CHEVRON_RIGHT));
        Ok(())
    }

    #[test]
    fn a_project_in_the_middle_shows_both_chevrons() -> anyhow::Result<()> {
        let shown = line(5, &mut TabScroll::default())?;
        insta::assert_snapshot!(shown);
        assert!(shown.starts_with(glyphs::CHEVRON_LEFT));
        assert!(shown.ends_with(glyphs::CHEVRON_RIGHT));
        Ok(())
    }

    #[test]
    fn the_last_project_shows_only_the_left_chevron() -> anyhow::Result<()> {
        let shown = line(9, &mut TabScroll::default())?;
        insta::assert_snapshot!(shown);
        assert!(shown.starts_with(glyphs::CHEVRON_LEFT));
        assert!(!shown.ends_with(glyphs::CHEVRON_RIGHT));
        Ok(())
    }

    #[test]
    fn scrolls_only_when_the_next_tab_would_hide() -> anyhow::Result<()> {
        let mut scroll = TabScroll::default();
        let mut firsts = Vec::new();
        for open in (0..10).chain((0..10).rev()) {
            line(open, &mut scroll)?;
            firsts.push(scroll.first);
        }
        assert_eq!(
            firsts,
            [0, 0, 0, 1, 2, 3, 4, 6, 6, 6, 6, 6, 6, 5, 4, 3, 2, 1, 0, 0]
        );
        Ok(())
    }

    #[test]
    fn the_key_adding_a_tab_follows_the_last_one_or_stands_alone() -> anyhow::Result<()> {
        let shown = |tabs: &[Tab], width: u16| -> anyhow::Result<String> {
            let mut terminal = Terminal::new(TestBackend::new(width, 1))?;
            terminal.draw(|frame| {
                let bar = TabBar::new(tabs, Some(0)).with_add("+");
                frame.render_stateful_widget(bar, frame.area(), &mut TabScroll::default());
            })?;
            let buffer = terminal.backend().buffer();
            Ok((0..width).map(|x| buffer[(x, 0)].symbol()).collect())
        };
        assert_eq!(shown(&TABS[..2], 30)?, " Courriel    weathr    +      ");
        assert_eq!(shown(&TABS, 21)?, " Courriel      ›   + ");
        assert_eq!(shown(&[], 6)?, " +    ");
        Ok(())
    }

    fn draw_bar(tabs: &[Tab], open: Option<usize>, width: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(width, 1))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                TabBar::new(tabs, open),
                frame.area(),
                &mut TabScroll::default(),
            );
        })?;
        Ok(terminal.backend().clone())
    }
}
