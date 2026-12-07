//! One task as a board row.

use std::time::{Duration, SystemTime};

use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget};

use super::state_badge;
use crate::{
    components::{Badge, Emphasis, Link, PlacedLink, Row},
    domain::{Holder, Mark, Task},
    theme::{Tone, glyphs},
};

const PR_LABEL: &str = "PR";
const ORPHAN_LABEL: &str = "abandonnée";
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);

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

/// One task: its glyph, number, title, blockers, who else holds it, and its PR as a link. A
/// done task fades out.
pub(crate) struct TaskRow<'a> {
    task: &'a Task,
    reference: Option<String>,
    holder: Option<String>,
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
            holder: task
                .state
                .is_live()
                .then(|| holder_label(task.mark.as_ref()?, SystemTime::now()))
                .flatten(),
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
        badges.extend(
            self.holder
                .as_deref()
                .map(|holder| Badge::new(holder, Tone::Dim)),
        );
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

/// `alice-mbp · 2 h` for a lock held elsewhere, `abandonnée · alice-mbp · 3 j` for an orphan
/// one, at `now`. None for any other mark.
fn holder_label(mark: &Mark, now: SystemTime) -> Option<String> {
    let label = |holder: &Holder| format!("{} · {}", holder.machine(), age(holder.age(now)));
    match mark {
        Mark::Held(holder) => Some(label(holder)),
        Mark::Orphan(holder) => Some(format!("{ORPHAN_LABEL} · {}", label(holder))),
        Mark::Working | Mark::Asking | Mark::Blocked | Mark::Interrupted | Mark::Unpushed => None,
    }
}

/// `12 min`, `2 h`, `3 j`: the largest unit it holds, rounded down.
fn age(age: Duration) -> String {
    let secs = age.as_secs();
    if age < HOUR {
        format!("{} min", secs / MINUTE.as_secs())
    } else if age < DAY {
        format!("{} h", secs / HOUR.as_secs())
    } else {
        format!("{} j", secs / DAY.as_secs())
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey, TaskState};

    fn claimed(ago: Duration) -> Holder {
        Holder {
            agent: "alice-mbp:/Users/alice/Dev/weathr".to_owned(),
            since: SystemTime::now() - ago,
        }
    }

    fn task_with(mark: Mark) -> Task {
        Task {
            mark: Some(mark),
            pr: Some(PullRequest {
                number: 31,
                state: PrState::Draft,
                url: "https://github.com/acme/weathr/pull/31".to_owned(),
                merged_at: None,
            }),
            ..Task::new(TaskKey::Number(TaskId(12)), "Add login", TaskState::ToTest)
        }
    }

    fn draw(task: &Task) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(48, 1))?;
        terminal.draw(|frame| {
            let row = TaskRow::new(
                task,
                Columns::of(std::iter::once(task)),
                false,
                Emphasis::Plain,
                0,
            );
            frame.render_stateful_widget(row, frame.area(), &mut Vec::new());
        })?;
        Ok(terminal.backend().clone())
    }

    #[test]
    fn a_task_held_elsewhere_names_its_machine_and_age_before_its_pr() -> anyhow::Result<()> {
        let backend = draw(&task_with(Mark::Held(claimed(HOUR * 2))))?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 0)].fg, crate::theme::colors::DIM);
        Ok(())
    }

    #[test]
    fn an_orphan_task_says_it_is_abandoned_in_danger() -> anyhow::Result<()> {
        let backend = draw(&task_with(Mark::Orphan(claimed(DAY * 3))))?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 0)].fg, crate::theme::colors::DANGER);
        Ok(())
    }

    #[test]
    fn ages_read_in_their_largest_unit() {
        assert_eq!(age(Duration::from_secs(59)), "0 min");
        assert_eq!(age(MINUTE * 12), "12 min");
        assert_eq!(age(HOUR * 2 + MINUTE * 59), "2 h");
        assert_eq!(age(DAY * 3 + HOUR * 5), "3 j");
    }

    #[test]
    fn only_a_lock_held_elsewhere_names_its_holder() {
        let now = SystemTime::now();
        assert_eq!(holder_label(&Mark::Working, now), None);
        assert_eq!(holder_label(&Mark::Unpushed, now), None);
    }
}
