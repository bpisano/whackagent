use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use crate::{
    components::{Badge, Emphasis, Row},
    domain::{Project, Session, SessionKind},
    theme::{Tone, glyphs},
};

/// The title line of a thread: the icon of its kind, its title, its project in its `hue`.
pub(super) struct ThreadRow<'a> {
    session: &'a Session,
    project: &'a Project,
    hue: Color,
    title: Cow<'a, str>,
    tone: Tone,
    selected: bool,
    emphasis: Emphasis,
}

impl<'a> ThreadRow<'a> {
    pub(super) fn new(
        session: &'a Session,
        project: &'a Project,
        hue: Color,
        selected: bool,
    ) -> Self {
        Self {
            session,
            project,
            hue,
            title: project.session_title(session),
            tone: Tone::Normal,
            selected,
            emphasis: Emphasis::Plain,
        }
    }

    /// Steps back, as a thread under `Récents`.
    pub(super) fn archived(self) -> Self {
        Self {
            tone: Tone::Dim,
            ..self
        }
    }

    /// Stands out, or steps back, while some threads are picked.
    pub(super) fn with_emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }
}

impl Widget for ThreadRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let icon = match self.session.kind {
            SessionKind::Request => glyphs::REQUEST,
            SessionKind::Code => glyphs::CODE,
            SessionKind::Grill => glyphs::GRILL,
        };
        let row = Row::new(Badge::new(icon, self.tone), &self.title)
            .flush()
            .with_title_tone(self.tone)
            .with_project(self.project.name(), self.hue)
            .with_emphasis(self.emphasis);
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
