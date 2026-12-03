use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use super::{Progress, gap};
use crate::theme::{Tone, glyphs, spacing};

/// Top line: logo and title left, the running sync right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavBar<'a> {
    title: &'a str,
    progress: Option<Progress<'a>>,
}

impl<'a> NavBar<'a> {
    /// A nav bar titled `title`.
    #[must_use]
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            progress: None,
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

impl Widget for NavBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let progress_width = self.progress.as_ref().map_or(0, Progress::width);
        let [brand, right] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(progress_width)])
                .areas(area);
        Line::from(vec![
            Span::styled(glyphs::LOGO, Tone::Strong),
            gap(spacing::LOGO_GAP),
            Span::styled(self.title, Tone::Strong),
        ])
        .render(brand, buf);
        if let Some(progress) = self.progress {
            progress.render(right, buf);
        }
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
}
