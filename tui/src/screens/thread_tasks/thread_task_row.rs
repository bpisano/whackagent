use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::{
    components::{Emphasis, Row},
    domain::{BatchTaskState, Task, ThreadLevel},
    domain_components::state_badge,
    theme::Tone,
};

/// One task under its thread: its state, its number, its title. A task of an autopilot's batch
/// shows where the batch stands on it, any other its board state.
pub(super) struct ThreadTaskRow<'a> {
    task: &'a Task,
    batch: Option<BatchTaskState>,
    reference: String,
    frame: usize,
    level: ThreadLevel,
    selected: bool,
    emphasis: Emphasis,
}

impl<'a> ThreadTaskRow<'a> {
    pub(super) fn new(task: &'a Task, batch: Option<BatchTaskState>, frame: usize) -> Self {
        Self {
            task,
            batch,
            reference: task.key.to_string(),
            frame,
            level: ThreadLevel::Attention,
            selected: false,
            emphasis: Emphasis::Plain,
        }
    }

    /// Weighs as much as its thread's `level`: below attention, its title secondary, its state
    /// glyph in its colors.
    pub(super) fn at(self, level: ThreadLevel) -> Self {
        Self { level, ..self }
    }

    /// The same row under the cursor while `selected`, standing out as `emphasis` among the
    /// picked tasks.
    pub(super) fn marked(self, selected: bool, emphasis: Emphasis) -> Self {
        Self {
            selected,
            emphasis,
            ..self
        }
    }
}

impl Widget for ThreadTaskRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (icon, title_tone) = match self.batch {
            Some(BatchTaskState::Coding) => (state_badge::running(self.frame), Tone::Dim),
            Some(BatchTaskState::Delivered) => (state_badge::TO_TEST, Tone::Normal),
            Some(BatchTaskState::Blocked) => (state_badge::BLOCKED, Tone::Normal),
            None => (state_badge::of_task(self.task, self.frame), Tone::Normal),
        };
        let row = Row::new(icon, &self.task.title)
            .flush()
            .tight()
            .with_reference(&self.reference)
            .with_title_tone(match self.level {
                ThreadLevel::Attention => title_tone,
                ThreadLevel::Running | ThreadLevel::Idle => Tone::Dim,
            })
            .with_emphasis(self.emphasis);
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
