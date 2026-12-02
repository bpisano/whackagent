use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use super::{Badge, Progress, gap, width_of};
use crate::theme::{Tone, glyphs, spacing};

/// Top line: logo and title left, a notice and the running sync right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavBar<'a> {
    title: &'a str,
    notice: Option<Badge<'a>>,
    progress: Option<Progress<'a>>,
}

impl<'a> NavBar<'a> {
    /// A nav bar titled `title`.
    #[must_use]
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            notice: None,
            progress: None,
        }
    }

    /// Shows `notice` left of the progress, such as data kept from a failed source.
    #[must_use]
    pub const fn with_notice(self, notice: Badge<'a>) -> Self {
        Self {
            notice: Some(notice),
            ..self
        }
    }

    /// Shows `progress` at the right end.
    #[must_use]
    pub const fn with_progress(self, progress: Progress<'a>) -> Self {
        Self {
            progress: Some(progress),
            ..self
        }
    }
}

impl NavBar<'_> {
    fn right(&self) -> Line<'_> {
        let parts: Vec<Line> = self
            .notice
            .map(Badge::into_line)
            .into_iter()
            .chain(self.progress.map(Progress::into_line))
            .collect();
        let mut right = Line::default();
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                right.spans.push(gap(spacing::NAV_GAP));
            }
            right.spans.extend(part.spans);
        }
        right
    }
}

impl Widget for NavBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let right = self.right();
        let [brand, right_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(width_of(&right))])
                .areas(area);
        Line::from(vec![
            Span::styled(glyphs::LOGO, Tone::Strong),
            gap(spacing::LOGO_GAP),
            Span::styled(self.title, Tone::Strong),
        ])
        .render(brand, buf);
        right.render(right_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};

    #[test]
    fn shows_the_logo_and_title() -> anyhow::Result<()> {
        let backend = draw(NavBar::new("whackagent"), 40, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(7, 0)], Tone::Strong));
        Ok(())
    }

    #[test]
    fn puts_the_progress_at_the_right_end() -> anyhow::Result<()> {
        let nav_bar = NavBar::new("whackagent").with_progress(Progress::new("board", 3, 5));
        let backend = draw(nav_bar, 40, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn puts_the_notice_left_of_the_progress() -> anyhow::Result<()> {
        let nav_bar = NavBar::new("whackagent")
            .with_notice(Badge::new("en cache", Tone::Warning).with_symbol(glyphs::STALE))
            .with_progress(Progress::new("synchro", 1, 2));
        let backend = draw(nav_bar, 60, 1)?;
        insta::assert_snapshot!(backend);
        assert!(styled(&backend.buffer()[(24, 0)], Tone::Warning));
        Ok(())
    }
}
