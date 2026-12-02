use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::Widget,
};

use super::{Badge, Progress, Shortcut, gap, width_of};
use crate::theme::{Tone, colors, glyphs, spacing, styles};

/// Top line: logo, title and subtitle left; a notice, the running sync and a shortcut right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavBar<'a> {
    title: &'a str,
    title_style: Style,
    subtitle: Option<&'a str>,
    notice: Option<Badge<'a>>,
    progress: Option<Progress<'a>>,
    shortcut: Option<Shortcut<'a>>,
}

impl<'a> NavBar<'a> {
    /// A nav bar titled `title`.
    #[must_use]
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            title_style: Tone::Strong.into(),
            subtitle: None,
            notice: None,
            progress: None,
            shortcut: None,
        }
    }

    /// A nav bar titled by the project `name`, in its hue.
    #[must_use]
    pub fn in_project(name: &'a str) -> Self {
        Self {
            title_style: styles::project_title(colors::project(name)),
            ..Self::new(name)
        }
    }

    /// Shows `subtitle` after the title, secondary.
    #[must_use]
    pub const fn with_subtitle(self, subtitle: &'a str) -> Self {
        Self {
            subtitle: Some(subtitle),
            ..self
        }
    }

    /// Shows `shortcut` at the right end.
    #[must_use]
    pub const fn with_shortcut(self, shortcut: Shortcut<'a>) -> Self {
        Self {
            shortcut: Some(shortcut),
            ..self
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
            .chain(self.shortcut.map(Shortcut::into_line))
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
        let mut left = Line::from(vec![
            Span::styled(glyphs::LOGO, Tone::Strong),
            gap(spacing::LOGO_GAP),
            Span::styled(self.title, self.title_style),
        ]);
        if let Some(subtitle) = self.subtitle {
            left.spans.push(gap(spacing::SUBTITLE_GAP));
            left.spans.push(Span::styled(subtitle, Tone::Dim));
        }
        left.render(brand, buf);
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

    #[test]
    fn shows_the_project_and_task_of_a_conversation() -> anyhow::Result<()> {
        let nav_bar = NavBar::in_project("whackagent")
            .with_subtitle("#16 Embed conversations")
            .with_shortcut(Shortcut::new(glyphs::CONTROL_Z, "quitter"));
        let backend = draw(nav_bar, 60, 1)?;
        insta::assert_snapshot!(backend);
        let hue = colors::project("whackagent");
        assert!(styled(
            &backend.buffer()[(7, 0)],
            styles::project_title(hue)
        ));
        assert!(styled(&backend.buffer()[(19, 0)], Tone::Dim));
        assert!(styled(&backend.buffer()[(50, 0)], Tone::Strong));
        Ok(())
    }
}
