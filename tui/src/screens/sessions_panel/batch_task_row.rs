use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::{
    components::Row,
    domain::{BatchTaskState, Task},
    domain_components::state_badge,
    theme::Tone,
};

/// One task of an autopilot's batch, hung under the autopilot on its tree guide: its state, its
/// number, its title.
pub(super) struct BatchTaskRow<'a> {
    task: &'a Task,
    state: BatchTaskState,
    reference: String,
    guide: &'a str,
    frame: usize,
}

impl<'a> BatchTaskRow<'a> {
    pub(super) fn new(task: &'a Task, state: BatchTaskState, guide: &'a str, frame: usize) -> Self {
        Self {
            task,
            state,
            reference: task.key.to_string(),
            guide,
            frame,
        }
    }
}

impl Widget for BatchTaskRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (icon, title_tone) = match self.state {
            BatchTaskState::Coding => (state_badge::running(self.frame), Tone::Dim),
            BatchTaskState::Delivered => (state_badge::TO_TEST, Tone::Normal),
            BatchTaskState::Blocked => (state_badge::BLOCKER, Tone::Normal),
        };
        Row::new(icon, &self.task.title)
            .flush()
            .with_reference(&self.reference)
            .with_title_tone(title_tone)
            .with_guide(self.guide)
            .render(area, buf);
    }
}
