use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::{
    components::{Emphasis, Row},
    domain::Task,
    domain_components::state_badge,
};

/// One task of the workspace's panel: its state, its number, its title.
pub(super) struct TaskRow<'a> {
    task: &'a Task,
    reference: String,
    frame: usize,
    selected: bool,
    emphasis: Emphasis,
}

impl<'a> TaskRow<'a> {
    pub(super) fn new(task: &'a Task, frame: usize) -> Self {
        Self {
            task,
            reference: task.key.to_string(),
            frame,
            selected: false,
            emphasis: Emphasis::Plain,
        }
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

impl Widget for TaskRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let row = Row::new(state_badge::of_task(self.task, self.frame), &self.task.title)
            .flush()
            .tight()
            .with_reference(&self.reference)
            .with_emphasis(self.emphasis);
        if self.selected {
            row.selected().render(area, buf);
        } else {
            row.render(area, buf);
        }
    }
}
