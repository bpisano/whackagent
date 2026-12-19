use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use crate::{
    components::{Badge, Emphasis, Row},
    domain::{InboxGroup, InboxWorkspace, SessionKind, SessionStatus, Urgency, command_name},
    domain_components::state_badge,
    theme::{Tone, colors, glyphs},
};

/// The title line of a workspace: the icon of its kind, else of what it waits on the user for,
/// its title, its project in its `hue`, or in the faintest gray while it waits.
pub(super) struct WorkspaceRow<'a> {
    listed: &'a InboxWorkspace<'a>,
    hue: Color,
    frame: usize,
    selected: bool,
    emphasis: Emphasis,
}

impl<'a> WorkspaceRow<'a> {
    pub(super) const fn new(listed: &'a InboxWorkspace<'a>, hue: Color, frame: usize) -> Self {
        Self {
            listed,
            hue,
            frame,
            selected: false,
            emphasis: Emphasis::Plain,
        }
    }

    pub(super) const fn selected(self, selected: bool) -> Self {
        Self { selected, ..self }
    }

    /// Stands out, or steps back, while some workspaces are picked.
    pub(super) const fn with_emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }

    /// The badge of its most urgent task, else of its session, while it waits on the user.
    fn action(&self) -> Option<Badge<'static>> {
        if self.listed.urgency.group() != InboxGroup::Action {
            return None;
        }
        Some(match self.listed.urgency {
            Urgency::Question => state_badge::question(self.frame),
            Urgency::Blocked => state_badge::BLOCKED,
            urgency => self
                .listed
                .tasks
                .iter()
                .find(|task| Urgency::of_task(task) == Some(urgency))
                .map(|task| state_badge::of_task(task, self.frame))?,
        })
    }

    /// Growing dots while its session works, so a thinking conversation never looks idle.
    fn thinking(&self) -> Option<Badge<'static>> {
        self.listed
            .session
            .filter(|session| session.status == SessionStatus::Running)
            .map(|_| state_badge::thinking(self.frame))
    }

    fn kind_glyph(&self) -> &'static str {
        let workspace = self.listed.workspace;
        let command = workspace.command.split_whitespace().next();
        match command.map(command_name) {
            Some("wa-autopilot") => glyphs::AUTOPILOT,
            Some("wa-close") => glyphs::CLOSE,
            _ => match workspace.kind {
                SessionKind::Request => glyphs::REQUEST,
                SessionKind::Code => glyphs::WORKSPACE_CODE,
                SessionKind::Grill => glyphs::GRILL,
            },
        }
    }
}

impl Widget for WorkspaceRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (icon_tone, title_tone, hue) = match self.listed.urgency.group() {
            InboxGroup::Action => (Tone::Normal, Tone::Strong, self.hue),
            InboxGroup::Running => (Tone::Dim, Tone::Dim, self.hue),
            InboxGroup::Waiting => (Tone::Faint, Tone::Faint, colors::FAINT),
        };
        let icon = self
            .action()
            .or_else(|| self.thinking())
            .unwrap_or_else(|| Badge::new(self.kind_glyph(), icon_tone));
        let row = Row::new(icon, &self.listed.title)
            .flush()
            .with_title_tone(title_tone)
            .with_project(self.listed.project.name(), hue)
            .with_emphasis(self.emphasis);
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
