use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use crate::{
    components::{Badge, Emphasis, Row},
    domain::{Project, Session, SessionStatus},
    domain_components::state_badge,
    theme::{Tone, glyphs},
};

/// One session: its glyph, its title, its autopilot count, its project in its `hue`. An agent hangs
/// under its session on a tree guide, its project left to the session's row.
pub(super) struct SessionRow<'a> {
    session: &'a Session,
    project: &'a Project,
    hue: Color,
    title: Cow<'a, str>,
    delivered: Option<usize>,
    selected: bool,
    frame: usize,
    guide: Option<&'a str>,
    emphasis: Emphasis,
}

impl<'a> SessionRow<'a> {
    pub(super) fn new(
        session: &'a Session,
        project: &'a Project,
        hue: Color,
        selected: bool,
        frame: usize,
    ) -> Self {
        Self {
            session,
            project,
            hue,
            title: project.session_title(session),
            delivered: None,
            selected,
            frame,
            guide: None,
            emphasis: Emphasis::Plain,
        }
    }

    pub(super) fn with_guide(self, guide: &'a str) -> Self {
        Self {
            guide: Some(guide),
            ..self
        }
    }

    /// Stands out, or steps back, while some sessions are picked.
    pub(super) fn with_emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }

    /// Counts the tasks of its batch `delivered` so far, else the task in flight.
    pub(super) fn with_delivered(self, delivered: Option<usize>) -> Self {
        Self { delivered, ..self }
    }
}

impl Widget for SessionRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (icon, title_tone) = match self.session.status {
            SessionStatus::Question => (state_badge::question(self.frame), Tone::Normal),
            SessionStatus::Blocked => (state_badge::BLOCKED, Tone::Normal),
            SessionStatus::Running => (state_badge::running(self.frame), Tone::Dim),
            SessionStatus::Idle => (state_badge::READY, Tone::Dim),
        };
        let step = self.session.autopilot.map(|progress| {
            format!(
                "{}{}{}",
                self.delivered.unwrap_or_else(|| progress.step()),
                glyphs::FRACTION,
                progress.total
            )
        });
        let badges: Vec<Badge> = step
            .iter()
            .map(|step| Badge::new(step, Tone::Dim))
            .collect();
        let row = Row::new(icon, &self.title)
            .flush()
            .with_title_tone(title_tone)
            .with_badges(&badges)
            .with_emphasis(self.emphasis);
        let row = match self.guide {
            Some(guide) => row.with_guide(guide),
            None => row.with_project(self.project.name(), self.hue),
        };
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
