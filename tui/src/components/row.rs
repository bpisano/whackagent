use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{Badge, Link, PlacedLink, gap, width_of};
use crate::theme::{Tone, glyphs, spacing, styles};

/// How a row stands out while some rows are picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Emphasis {
    /// Nothing picked: as it is.
    #[default]
    Plain,
    /// Picked: its colors, a bold title.
    Marked,
    /// Not picked while others are: secondary.
    Muted,
}

/// One line of a list: state glyph, optional reference, title cut to fit, badges, a link and a
/// project name at the right end.
///
/// Drawn as a [`StatefulWidget`], it adds its link to the links placed on the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    icon: Badge<'a>,
    reference: Option<&'a str>,
    reference_tone: Tone,
    title: &'a str,
    title_tone: Tone,
    crossed_out: bool,
    spare_badges: &'a [Badge<'a>],
    badges: &'a [Badge<'a>],
    link: Option<Link<'a>>,
    project: Option<(&'a str, Color)>,
    tint: Option<Color>,
    guide: Option<&'a str>,
    selected: bool,
    emphasis: Emphasis,
    indent: u16,
    icon_gap: u16,
}

impl<'a> Row<'a> {
    /// A row showing `icon` then `title`.
    #[must_use]
    pub const fn new(icon: Badge<'a>, title: &'a str) -> Self {
        Self {
            icon,
            reference: None,
            reference_tone: Tone::Dim,
            title,
            title_tone: Tone::Normal,
            crossed_out: false,
            spare_badges: &[],
            badges: &[],
            link: None,
            project: None,
            tint: None,
            guide: None,
            selected: false,
            emphasis: Emphasis::Plain,
            indent: spacing::ROW_INDENT,
            icon_gap: spacing::ICON_GAP,
        }
    }

    /// Shows `reference`, such as `#9`, before the title.
    #[must_use]
    pub const fn with_reference(self, reference: &'a str) -> Self {
        Self {
            reference: Some(reference),
            ..self
        }
    }

    /// Writes the reference in `reference_tone`: a label leading a secondary title.
    #[must_use]
    pub const fn with_reference_tone(self, reference_tone: Tone) -> Self {
        Self {
            reference_tone,
            ..self
        }
    }

    /// Shows `badges` at the right end.
    #[must_use]
    pub const fn with_badges(self, badges: &'a [Badge<'a>]) -> Self {
        Self { badges, ..self }
    }

    /// Shows `link` at the right end, after the badges.
    #[must_use]
    pub const fn with_link(self, link: Link<'a>) -> Self {
        Self {
            link: Some(link),
            ..self
        }
    }

    /// Writes the title in `tone`, such as dim for a finished task.
    #[must_use]
    pub const fn with_title_tone(self, title_tone: Tone) -> Self {
        Self { title_tone, ..self }
    }

    /// Crosses the title out, such as a step done.
    #[must_use]
    pub const fn crossed_out(self) -> Self {
        Self {
            crossed_out: true,
            ..self
        }
    }

    /// Shows `spare_badges` before the badges, each only while the whole title still fits:
    /// they drop, the first ones first, before the title gets cut.
    #[must_use]
    pub const fn with_spare_badges(self, spare_badges: &'a [Badge<'a>]) -> Self {
        Self {
            spare_badges,
            ..self
        }
    }

    /// Shows the tree `guide`, such as `├─`, before the glyph: the row hangs under the one above.
    #[must_use]
    pub const fn with_guide(self, guide: &'a str) -> Self {
        Self {
            guide: Some(guide),
            ..self
        }
    }

    /// Shows the project `name` in its `hue` at the right end, after the link.
    #[must_use]
    pub const fn with_project(self, name: &'a str, hue: Color) -> Self {
        Self {
            project: Some((name, hue)),
            ..self
        }
    }

    /// Fills the background with `tint` from the reference, else the title, to the right end.
    #[must_use]
    pub const fn with_tint(self, tint: Color) -> Self {
        Self {
            tint: Some(tint),
            ..self
        }
    }

    /// Starts the glyph at the left edge, for a container that pads its rows itself.
    #[must_use]
    pub const fn flush(self) -> Self {
        Self { indent: 0, ..self }
    }

    /// Leaves a word gap, not the icon gap, between the glyph and the title: a marker hugging
    /// its title.
    #[must_use]
    pub const fn tight(self) -> Self {
        Self {
            icon_gap: spacing::WORD_GAP,
            ..self
        }
    }

    /// Marks the row as the one under the cursor.
    #[must_use]
    pub const fn selected(self) -> Self {
        Self {
            selected: true,
            ..self
        }
    }

    /// Makes the row stand out, or step back, among picked rows.
    #[must_use]
    pub const fn with_emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }

    fn lead(&self) -> Line<'a> {
        let mut lead = Line::from(gap(self.indent));
        if let Some(guide) = self.guide {
            lead.spans.push(Span::styled(guide, Tone::Faint));
            lead.spans.push(gap(spacing::WORD_GAP));
        }
        lead.spans.extend(self.icon.into_line().spans);
        let wide = self.icon.width().saturating_sub(1);
        lead.spans.push(gap(self.icon_gap.saturating_sub(wide)));
        if let Some(reference) = self.reference {
            lead.spans
                .push(Span::styled(reference, self.reference_tone));
            lead.spans.push(gap(spacing::WORD_GAP));
        }
        lead
    }

    /// `spare_badges`, then the badges, the link and the project name.
    fn trailing(&self, spare_badges: &[Badge<'a>]) -> Line<'a> {
        let mut trailing = Line::default();
        for badge in spare_badges.iter().chain(self.badges) {
            trailing.spans.push(gap(spacing::WORD_GAP));
            trailing.spans.extend(badge.into_line().spans);
        }
        if let Some(link) = self.link {
            trailing.spans.push(gap(spacing::WORD_GAP));
            trailing.spans.push(link.into_span());
        }
        if let Some((project, hue)) = self.project {
            trailing.spans.push(gap(spacing::WORD_GAP));
            trailing
                .spans
                .push(Span::styled(project, styles::project_name(hue)));
        }
        trailing.right_aligned()
    }
}

impl StatefulWidget for Row<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let lead = self.lead();
        let title_width = u16::try_from(self.title.width()).unwrap_or(u16::MAX);
        let room = area
            .width
            .saturating_sub(width_of(&lead))
            .saturating_sub(title_width);
        let trailing = (0..self.spare_badges.len())
            .map(|cut| self.trailing(&self.spare_badges[cut..]))
            .find(|trailing| width_of(trailing) <= room)
            .unwrap_or_else(|| self.trailing(&[]));
        let [lead_area, title_area, trailing_area] = Layout::horizontal([
            Constraint::Length(width_of(&lead)),
            Constraint::Fill(1),
            Constraint::Length(width_of(&trailing)),
        ])
        .areas(area);
        lead.render(lead_area, buf);
        let mut title = Span::styled(fit(self.title, title_area.width), self.title_tone);
        if self.crossed_out {
            title = title.patch_style(styles::DONE_STEP);
        }
        trailing.render(trailing_area, buf);
        match self.emphasis {
            Emphasis::Plain => title.render(title_area, buf),
            Emphasis::Marked => title
                .patch_style(styles::MARKED_TITLE)
                .render(title_area, buf),
            Emphasis::Muted => {
                title.render(title_area, buf);
                buf.set_style(area, styles::MUTED_ROW);
            }
        }
        if let Some(tint) = self.tint {
            let reference = self.reference.map_or(0, |reference| {
                width_of(&Line::from(reference)) + spacing::WORD_GAP
            });
            let [_, tinted] = Layout::horizontal([
                Constraint::Length(lead_area.width.saturating_sub(reference)),
                Constraint::Fill(1),
            ])
            .areas(area);
            buf.set_style(tinted, Style::new().bg(tint));
        }
        if self.selected {
            buf.set_style(area, styles::SELECTED_ROW);
        }
        if let Some(link) = self.link {
            let [_, link_area] =
                Layout::horizontal([Constraint::Fill(1), Constraint::Length(link.width())])
                    .areas(trailing_area);
            if link_area.width == link.width() {
                links.push(link.placed_at(link_area.as_position()));
            }
        }
    }
}

impl Widget for Row<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        StatefulWidget::render(self, area, buf, &mut Vec::new());
    }
}

/// `text` cut to `width` cells, an ellipsis marking the cut.
fn fit(text: &str, width: u16) -> Cow<'_, str> {
    let width = usize::from(width);
    if text.width() <= width {
        return Cow::Borrowed(text);
    }
    let room = width.saturating_sub(glyphs::ELLIPSIS.width());
    let kept: String = text
        .chars()
        .scan(0, |used, letter| {
            *used += letter.width().unwrap_or(0);
            (*used <= room).then_some(letter)
        })
        .collect();
    Cow::Owned(kept + glyphs::ELLIPSIS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        theme::{ProjectHue, colors},
    };
    use ratatui::style::Modifier;

    const READY: Badge = Badge::new(glyphs::READY, Tone::Dim);
    const BLOCKER: Badge = Badge::new("#6", Tone::Dim).with_symbol(glyphs::BLOCKER);

    #[test]
    fn shows_the_glyph_then_the_title() -> anyhow::Result<()> {
        let backend = draw(
            Row::new(Badge::new(glyphs::QUESTION, Tone::Question), "question"),
            16,
            1,
        )?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 0)].fg, colors::QUESTION);
        Ok(())
    }

    #[test]
    fn shows_the_reference_and_badges() -> anyhow::Result<()> {
        let badges = [BLOCKER];
        let row = Row::new(READY, "Add TUI skeleton")
            .with_reference("#9")
            .with_badges(&badges);
        let backend = draw(row, 34, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(5, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn cuts_a_long_title() -> anyhow::Result<()> {
        let badges = [BLOCKER];
        let row = Row::new(READY, "Add conversation and task collection")
            .with_reference("#10")
            .with_badges(&badges);
        let backend = draw(row, 30, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn drops_spare_badges_before_cutting_the_title() -> anyhow::Result<()> {
        let spare = [
            Badge::new("#46 #47", Tone::Dim).with_symbol(glyphs::BLOCKER),
            Badge::new("#41", Tone::Dim).with_symbol(glyphs::STACKED),
        ];
        let badges = [Badge::new("2/3", Tone::Dim)];
        let row = Row::new(READY, "Add conversation")
            .with_reference("#10")
            .with_spare_badges(&spare)
            .with_badges(&badges);
        let backend = draw(row, 30, 1)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn places_its_link_at_the_right_end() -> anyhow::Result<()> {
        let badges = [Badge::new("PR", Tone::Dim)];
        let link = Link::new("#195", "https://github.com/acme/weathr/pull/195");
        let row = Row::new(READY, "Add visit badges")
            .with_reference("#194")
            .with_badges(&badges)
            .with_link(link);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(36, 1))?;
        let mut links = Vec::new();
        terminal.draw(|frame| frame.render_stateful_widget(row, frame.area(), &mut links))?;
        insta::assert_snapshot!(terminal.backend());
        assert_eq!(
            links,
            vec![link.placed_at(ratatui::layout::Position::new(32, 0))]
        );
        assert_eq!(terminal.backend().buffer()[(32, 0)].fg, colors::LINK);
        Ok(())
    }

    #[test]
    fn dims_the_title_on_demand() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add widget").with_title_tone(Tone::Dim);
        let backend = draw(row, 16, 1)?;
        assert_eq!(backend.buffer()[(5, 0)].fg, colors::DIM);
        Ok(())
    }

    #[test]
    fn ends_on_the_project_in_its_hue() -> anyhow::Result<()> {
        let badges = [Badge::new("2/3", Tone::Dim)];
        let row = Row::new(READY, "autopilot")
            .with_title_tone(Tone::Dim)
            .with_badges(&badges)
            .with_project("weathr", ProjectHue::Cyan.color());
        let backend = draw(row, 24, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(5, 0)].fg, colors::DIM);
        assert_eq!(buffer[(23, 0)].fg, ProjectHue::Cyan.color());
        Ok(())
    }

    #[test]
    fn crosses_out_its_title_alone_on_demand() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add widget").crossed_out();
        let backend = draw(row, 16, 1)?;
        let buffer = backend.buffer();
        assert!(buffer[(5, 0)].modifier.contains(Modifier::CROSSED_OUT));
        assert!(!buffer[(2, 0)].modifier.contains(Modifier::CROSSED_OUT));
        assert!(!buffer[(15, 0)].modifier.contains(Modifier::CROSSED_OUT));
        Ok(())
    }

    #[test]
    fn a_marked_row_bolds_its_title_in_its_colors() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add login").with_emphasis(Emphasis::Marked);
        let backend = draw(row, 16, 1)?;
        let buffer = backend.buffer();
        assert!(styled(&buffer[(5, 0)], Tone::Strong));
        assert!(styled(&buffer[(2, 0)], Tone::Dim));
        Ok(())
    }

    #[test]
    fn a_muted_row_goes_secondary() -> anyhow::Result<()> {
        let row = Row::new(Badge::new(glyphs::QUESTION, Tone::Question), "Add login")
            .with_emphasis(Emphasis::Muted);
        let backend = draw(row, 16, 1)?;
        let buffer = backend.buffer();
        assert!(styled(&buffer[(2, 0)], styles::MUTED_ROW));
        assert!(!styled(&buffer[(2, 0)], styles::MARKED_TITLE));
        assert!(styled(&buffer[(5, 0)], styles::MUTED_ROW));
        Ok(())
    }

    #[test]
    fn a_wide_glyph_keeps_the_title_column() -> anyhow::Result<()> {
        let row = Row::new(Badge::new(glyphs::BLOCKER, Tone::Danger), "Add login");
        let backend = draw(row, 16, 1)?;
        assert_eq!(backend.buffer()[(5, 0)].symbol(), "A");
        Ok(())
    }

    #[test]
    fn a_tight_glyph_sits_one_gap_before_the_title() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add login").tight();
        let backend = draw(row, 16, 1)?;
        assert_eq!(backend.buffer()[(4, 0)].symbol(), "A");
        Ok(())
    }

    #[test]
    fn hangs_under_the_row_above_with_its_guide() -> anyhow::Result<()> {
        let row = Row::new(READY, "Implement #12").with_guide(glyphs::TREE_LAST);
        let backend = draw(row, 24, 1)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 0)].fg, colors::FAINT);
        Ok(())
    }

    #[test]
    fn fills_the_selected_row() -> anyhow::Result<()> {
        let row = Row::new(READY, "Add TUI skeleton")
            .with_reference("#9")
            .selected();
        let backend = draw(row, 24, 1)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, colors::SELECTION);
        assert_eq!(buffer[(23, 0)].bg, colors::SELECTION);
        Ok(())
    }

    #[test]
    fn cuts_a_wide_title_by_cells() {
        let cut = fit("天気予報アプリ", 6);
        assert_eq!(cut, "天気…");
        assert_eq!(cut.width(), 5);
    }
}
