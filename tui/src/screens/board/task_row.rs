use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget};

use super::super::state_badge;
use crate::{
    components::{Badge, Emphasis, Link, PlacedLink, Row},
    domain::Task,
    theme::{Tone, glyphs},
};

const PR_LABEL: Badge = Badge::new("PR", Tone::Dim);

/// One task: its glyph, number, title, blockers, and its PR as a link. A done task fades out.
pub(super) struct TaskRow<'a> {
    task: &'a Task,
    reference: Option<String>,
    pr_number: Option<String>,
    selected: bool,
    emphasis: Emphasis,
    frame: usize,
}

impl<'a> TaskRow<'a> {
    pub(super) fn new(task: &'a Task, selected: bool, emphasis: Emphasis, frame: usize) -> Self {
        Self {
            task,
            reference: task.id().map(|id| id.to_string()),
            pr_number: task.pr.as_ref().map(|pr| format!("#{}", pr.number)),
            selected,
            emphasis,
            frame,
        }
    }

    fn is_done(&self) -> bool {
        !self.task.state.is_live()
    }

    fn link(&self) -> Option<Link<'_>> {
        let pr = self.task.pr.as_ref().filter(|_| !self.is_done())?;
        Some(Link::new(self.pr_number.as_deref()?, &pr.url))
    }
}

impl StatefulWidget for TaskRow<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let link = self.link();
        let mut badges: Vec<Badge> = self
            .task
            .blockers
            .iter()
            .map(|blocker| Badge::new(blocker, Tone::Dim).with_symbol(glyphs::BLOCKER))
            .collect();
        badges.extend(link.map(|_| PR_LABEL));
        let mut row = Row::new(
            state_badge::of_task(self.task, self.frame),
            &self.task.title,
        )
        .with_badges(&badges);
        if let Some(reference) = &self.reference {
            row = row.with_reference(reference);
        }
        if let Some(link) = link {
            row = row.with_link(link);
        }
        if self.is_done() {
            row = row.with_title_tone(Tone::Dim);
        }
        if self.selected {
            row = row.selected();
        }
        row = row.with_emphasis(self.emphasis);
        StatefulWidget::render(row, area, buf, links);
    }
}
