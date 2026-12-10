use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use crate::{
    components::{Badge, Emphasis, Row},
    domain::{Project, Session, SessionKind, ThreadLevel},
    theme::{Tone, colors, glyphs},
};

/// The title line of a thread: the icon of its kind, its title, its project in its `hue`, or in
/// the gray of its level.
pub(super) struct ThreadRow<'a> {
    session: &'a Session,
    project: &'a Project,
    hue: Color,
    title: Cow<'a, str>,
    icon_tone: Tone,
    title_tone: Tone,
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
            icon_tone: Tone::Normal,
            title_tone: Tone::Normal,
            selected,
            emphasis: Emphasis::Plain,
        }
    }

    /// Steps back, as a thread under `Récents`.
    pub(super) fn archived(self) -> Self {
        Self {
            icon_tone: Tone::Dim,
            title_tone: Tone::Dim,
            ..self
        }
    }

    /// Weighs as much as its `level`: a bold title asking for attention, secondary while it
    /// runs, faintest at rest.
    pub(super) fn at(self, level: ThreadLevel) -> Self {
        match level {
            ThreadLevel::Attention => Self {
                title_tone: Tone::Strong,
                ..self
            },
            ThreadLevel::Running => Self {
                icon_tone: Tone::Dim,
                title_tone: Tone::Dim,
                hue: colors::DIM,
                ..self
            },
            ThreadLevel::Idle => Self {
                icon_tone: Tone::Faint,
                title_tone: Tone::Faint,
                hue: colors::FAINT,
                ..self
            },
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
        let row = Row::new(Badge::new(icon, self.icon_tone), &self.title)
            .flush()
            .with_title_tone(self.title_tone)
            .with_project(self.project.name(), self.hue)
            .with_emphasis(self.emphasis);
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
