use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::{
    components::{Badge, Row},
    domain::{Project, Session, SessionStatus},
    domain_components::state_badge,
    theme::{Tone, glyphs},
};

/// One session: its glyph, its title, its autopilot step, its project in its hue. An agent hangs
/// under its session on a tree guide, its project left to the session's row.
pub(super) struct SessionRow<'a> {
    session: &'a Session,
    project: &'a Project,
    title: Cow<'a, str>,
    step: Option<String>,
    selected: bool,
    frame: usize,
    guide: Option<&'a str>,
}

impl<'a> SessionRow<'a> {
    pub(super) fn new(
        session: &'a Session,
        project: &'a Project,
        selected: bool,
        frame: usize,
    ) -> Self {
        Self {
            session,
            project,
            title: project.session_title(session),
            step: session.autopilot.map(|progress| {
                format!("{}{}{}", progress.step(), glyphs::FRACTION, progress.total)
            }),
            selected,
            frame,
            guide: None,
        }
    }

    pub(super) fn with_guide(self, guide: Option<&'a str>) -> Self {
        Self { guide, ..self }
    }
}

impl Widget for SessionRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (icon, title_tone) = match self.session.status {
            SessionStatus::Question => (state_badge::QUESTION, Tone::Normal),
            SessionStatus::Blocked => (state_badge::BLOCKED, Tone::Normal),
            SessionStatus::Running => (state_badge::running(self.frame), Tone::Dim),
            SessionStatus::Idle => (state_badge::READY, Tone::Dim),
        };
        let badges: Vec<Badge> = self
            .step
            .iter()
            .map(|step| Badge::new(step, Tone::Dim))
            .collect();
        let row = Row::new(icon, &self.title)
            .flush()
            .with_title_tone(title_tone)
            .with_badges(&badges);
        let row = match self.guide {
            Some(guide) => row.with_guide(guide),
            None => row.with_project(self.project.name()),
        };
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
