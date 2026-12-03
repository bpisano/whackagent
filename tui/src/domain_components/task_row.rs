//! One task as a board row.

use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget};

use super::state_badge;
use crate::{
    components::{Badge, Emphasis, Link, PlacedLink, Row},
    domain::Task,
    theme::{Tone, glyphs},
};

const PR_LABEL: &str = "PR";

/// Widths of the number and PR number columns, so titles and PR labels line up across rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Columns {
    reference: usize,
    pr: usize,
}

impl Columns {
    /// The columns fitting every number of `tasks`, and the PR number of the live ones.
    pub(crate) fn of<'a>(tasks: impl Iterator<Item = &'a Task>) -> Self {
        tasks.fold(Self::default(), |columns, task| Self {
            reference: task
                .id()
                .map_or(0, |id| id.to_string().len())
                .max(columns.reference),
            pr: task
                .pr
                .as_ref()
                .filter(|_| task.state.is_live())
                .map_or(0, |pr| pr_number(pr.number).len())
                .max(columns.pr),
        })
    }
}

/// One task: its glyph, number, title, blockers, and its PR as a link. A done task fades out.
pub(crate) struct TaskRow<'a> {
    task: &'a Task,
    reference: Option<String>,
    pr_number: Option<String>,
    pr_label: String,
    selected: bool,
    emphasis: Emphasis,
    frame: usize,
}

impl<'a> TaskRow<'a> {
    pub(crate) fn new(
        task: &'a Task,
        columns: Columns,
        selected: bool,
        emphasis: Emphasis,
        frame: usize,
    ) -> Self {
        let pr_number = task.pr.as_ref().map(|pr| pr_number(pr.number));
        let pr_width = pr_number.as_ref().map_or(0, String::len);
        Self {
            task,
            reference: task
                .id()
                .map(|id| format!("{:>width$}", id.to_string(), width = columns.reference)),
            pr_label: format!(
                "{PR_LABEL:<width$}",
                width = PR_LABEL.len() + columns.pr.saturating_sub(pr_width)
            ),
            pr_number,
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
        badges.extend(link.map(|_| Badge::new(&self.pr_label, Tone::Dim)));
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

fn pr_number(number: u32) -> String {
    format!("#{number}")
}
