use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use crate::{
    components::{Badge, Emphasis, Row},
    domain::{Project, Session, SessionKind, ThreadAction, ThreadLevel},
    domain_components::state_badge,
    theme::{Tone, colors, glyphs},
};

/// The title line of a thread: the icon of its kind, else of what it waits on the user for, its
/// title, its project in its `hue`, or in the gray of its level.
pub(super) struct ThreadRow<'a> {
    session: &'a Session,
    project: &'a Project,
    hue: Color,
    title: Cow<'a, str>,
    action: Option<Badge<'static>>,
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
            action: None,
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

    /// Shows the badge of `action` at animation `frame` in place of its kind, if it waits on the
    /// user.
    pub(super) fn waiting_on(self, action: Option<ThreadAction>, frame: usize) -> Self {
        Self {
            action: action.map(|action| state_badge::of_action(action, frame)),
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
        let kind = match self.session.kind {
            SessionKind::Request => glyphs::REQUEST,
            SessionKind::Code => glyphs::CODE,
            SessionKind::Grill => glyphs::GRILL,
        };
        let icon = self
            .action
            .unwrap_or_else(|| Badge::new(kind, self.icon_tone));
        let row = Row::new(icon, &self.title)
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
