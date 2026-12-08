//! One task as a board row.

use std::time::{Duration, SystemTime};

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};

use super::state_badge;
use crate::{
    components::{Badge, Emphasis, Link, PlacedLink, Row},
    domain::{Blockers, Holder, Mark, Plan, Task},
    theme::{Tone, glyphs, spacing, styles},
};

const PR_LABEL: &str = "PR";
const ORPHAN_LABEL: &str = "abandonnée";
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const CURRENT_STEP: Badge = Badge::new(glyphs::PLAN_CURRENT, Tone::Running);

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
                .reference()
                .map_or(0, |reference| reference.len())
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

/// One task: its step, glyph, number, title, blockers, who else holds it, its plan's bar, and
/// its PR as a link. A done or blocked task fades out. Selected, its plan's last step done and
/// running one show under it.
pub(crate) struct TaskRow<'a> {
    task: &'a Task,
    step: Option<String>,
    reference: Option<String>,
    blocked: bool,
    pending: Option<String>,
    delivered: Option<String>,
    holder: Option<String>,
    plan_cells: Option<String>,
    plan_count: Option<String>,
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
            step: None,
            reference: task
                .reference()
                .map(|reference| format!("{reference:>width$}", width = columns.reference)),
            blocked: false,
            pending: None,
            delivered: None,
            holder: task
                .state
                .is_live()
                .then(|| holder_label(task.mark.as_ref()?, SystemTime::now()))
                .flatten(),
            plan_cells: task.plan.as_ref().and_then(plan_cells),
            plan_count: task.plan.as_ref().map(|plan| {
                format!(
                    "{}{}{}",
                    plan.position(),
                    glyphs::FRACTION,
                    plan.steps.len()
                )
            }),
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

    /// The same row showing `blockers`: `⛔ #46 #47` for the ones it waits on, `⇡ #41` for
    /// the delivered ones. Its title fades while one holds it back.
    pub(crate) fn with_blockers(self, blockers: &Blockers) -> Self {
        let joined = |labels: &[String]| (!labels.is_empty()).then(|| labels.join(" "));
        Self {
            blocked: blockers.is_blocked(),
            pending: joined(&blockers.pending),
            delivered: joined(&blockers.delivered),
            ..self
        }
    }

    /// The same row with `step`, such as `2`, in the indent before its glyph: a 2-digit one
    /// fills it, so the glyph never moves.
    pub(crate) fn with_step(self, step: Option<String>) -> Self {
        Self { step, ..self }
    }

    /// Lines the row of `task` takes: one, and while `selected` one per plan step it shows.
    pub(crate) fn height(task: &Task, selected: bool) -> u16 {
        let steps = task.plan.as_ref().filter(|_| selected).map_or(0, |plan| {
            u16::from(plan.last_done().is_some()) + u16::from(plan.current_step().is_some())
        });
        1 + steps
    }

    fn is_done(&self) -> bool {
        !self.task.state.is_live()
    }

    fn link(&self) -> Option<Link<'_>> {
        let pr = self.task.pr.as_ref().filter(|_| !self.is_done())?;
        Some(Link::new(self.pr_number.as_deref()?, &pr.url))
    }

    /// The bar's tone: running while work goes on, dim once it stopped.
    fn plan_tone(&self) -> Tone {
        if self.task.mark == Some(Mark::Interrupted) {
            Tone::Dim
        } else {
            Tone::Running
        }
    }

    /// What stands before the running step: the session stopped, asks, is blocked, or works.
    fn marker(&self) -> Badge<'static> {
        match self.task.mark {
            Some(Mark::Interrupted) => state_badge::INTERRUPTED,
            Some(Mark::Asking) => state_badge::question(self.frame),
            Some(Mark::Blocked) => state_badge::BLOCKED,
            _ => CURRENT_STEP,
        }
    }

    /// The last step done of `plan`, dim and crossed out, then its running one after the marker:
    /// titles under the task's title.
    fn render_steps(&self, plan: &Plan, area: Rect, buf: &mut Buffer) {
        let lead = self.reference.as_ref().map_or(0, |reference| {
            u16::try_from(reference.len())
                .unwrap_or(u16::MAX)
                .saturating_add(spacing::WORD_GAP)
        });
        let [_, area] = Layout::horizontal([
            Constraint::Length(spacing::ROW_INDENT.saturating_add(lead)),
            Constraint::Fill(1),
        ])
        .areas(area);
        let done = plan.last_done().map(|step| {
            Row::new(state_badge::DONE, &step.title)
                .with_title_tone(Tone::Dim)
                .crossed_out()
        });
        let current = plan
            .current_step()
            .map(|step| Row::new(self.marker(), &step.title));
        let rows: Vec<Row> = done.into_iter().chain(current).collect();
        let lines = Layout::vertical(rows.iter().map(|_| Constraint::Length(1))).split(area);
        for (row, line) in rows.into_iter().zip(lines.iter()) {
            Widget::render(row.flush().with_emphasis(self.emphasis), *line, buf);
        }
    }
}

impl StatefulWidget for TaskRow<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let link = self.link();
        let blockers: Vec<Badge> = self
            .pending
            .as_deref()
            .map(|pending| Badge::new(pending, Tone::Dim).with_symbol(glyphs::BLOCKER))
            .into_iter()
            .chain(
                self.delivered
                    .as_deref()
                    .map(|delivered| Badge::new(delivered, Tone::Dim).with_symbol(glyphs::STACKED)),
            )
            .collect();
        let mut badges: Vec<Badge> = Vec::new();
        badges.extend(
            self.holder
                .as_deref()
                .map(|holder| Badge::new(holder, Tone::Dim)),
        );
        badges.extend(
            self.plan_cells
                .as_deref()
                .map(|cells| Badge::new(cells, self.plan_tone())),
        );
        badges.extend(
            self.plan_count
                .as_deref()
                .map(|count| Badge::new(count, Tone::Dim)),
        );
        badges.extend(link.map(|_| Badge::new(&self.pr_label, Tone::Dim)));
        let mut row = Row::new(
            state_badge::of_task(self.task, self.frame),
            &self.task.title,
        )
        .with_spare_badges(&blockers)
        .with_badges(&badges)
        .flush();
        if let Some(reference) = &self.reference {
            row = row.with_reference(reference);
        }
        if let Some(link) = link {
            row = row.with_link(link);
        }
        if self.is_done() || self.blocked {
            row = row.with_title_tone(Tone::Dim);
        }
        if self.selected {
            row = row.selected();
        }
        row = row.with_emphasis(self.emphasis);
        let [head, steps] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        let [gutter, body] =
            Layout::horizontal([Constraint::Length(spacing::ROW_INDENT), Constraint::Fill(1)])
                .areas(head);
        if let Some(step) = &self.step {
            Line::from(Span::styled(step.as_str(), Tone::Dim)).render(gutter, buf);
        }
        match self.emphasis {
            Emphasis::Muted => buf.set_style(gutter, styles::MUTED_ROW),
            Emphasis::Plain | Emphasis::Marked => {}
        }
        if self.selected {
            buf.set_style(gutter, styles::SELECTED_ROW);
        }
        StatefulWidget::render(row, body, buf, links);
        if self.selected
            && let Some(plan) = &self.task.plan
        {
            self.render_steps(plan, steps, buf);
            buf.set_style(steps, styles::SELECTED_ROW);
        }
    }
}

/// `▰▰▱▱`: one cell per step of `plan`, filled when done. None past ten steps.
fn plan_cells(plan: &Plan) -> Option<String> {
    let cells = plan.cells()?;
    Some(
        cells
            .into_iter()
            .map(|done| {
                if done {
                    glyphs::PLAN_DONE
                } else {
                    glyphs::PLAN_LEFT
                }
            })
            .collect(),
    )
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
    use crate::domain::{PlanStep, PrState, PullRequest, TaskId, TaskKey, TaskState};
    use ratatui::style::Modifier;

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
        draw_on(task, false, 48)
    }

    fn draw_on(task: &Task, selected: bool, width: u16) -> anyhow::Result<TestBackend> {
        draw_at(task, selected, width, 0)
    }

    fn draw_at(
        task: &Task,
        selected: bool,
        width: u16,
        animation: usize,
    ) -> anyhow::Result<TestBackend> {
        let height = TaskRow::height(task, selected);
        let mut terminal = Terminal::new(TestBackend::new(width, height))?;
        terminal.draw(|frame| {
            let row = TaskRow::new(
                task,
                Columns::of(std::iter::once(task)),
                selected,
                Emphasis::Plain,
                animation,
            );
            frame.render_stateful_widget(row, frame.area(), &mut Vec::new());
        })?;
        Ok(terminal.backend().clone())
    }

    /// `count` steps named after their place, the 1-based `current` running, earlier ones done.
    fn planned(mark: Mark, count: usize, current: usize) -> Task {
        Task {
            plan: Some(Plan {
                steps: (1..=count)
                    .map(|place| PlanStep {
                        title: format!("Step {place}"),
                        done: place < current,
                    })
                    .collect(),
                current: Some(current - 1),
            }),
            ..task_with(mark)
        }
    }

    fn line(backend: &TestBackend, y: u16) -> String {
        (0..backend.buffer().area.width)
            .map(|x| backend.buffer()[(x, y)].symbol())
            .collect()
    }

    #[test]
    fn a_running_plan_shows_its_bar_before_the_pr() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 4, 3), false, 48)?;
        insta::assert_snapshot!(backend);
        assert!(line(&backend, 0).contains("▰▰▱▱ 3/4 PR #31"));
        Ok(())
    }

    #[test]
    fn a_selected_running_plan_shows_the_last_step_done_then_the_running_one() -> anyhow::Result<()>
    {
        let backend = draw_on(&planned(Mark::Working, 4, 3), true, 48)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert!(buffer[(9, 1)].modifier.contains(Modifier::CROSSED_OUT));
        assert_eq!(buffer[(9, 1)].fg, crate::theme::colors::DIM);
        assert_eq!(buffer[(6, 2)].symbol(), glyphs::PLAN_CURRENT);
        assert_eq!(buffer[(6, 2)].fg, crate::theme::colors::RUNNING);
        assert_eq!(buffer[(0, 2)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn a_session_asking_marks_the_running_step_with_a_question() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Asking, 4, 3), true, 48)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(6, 2)].fg, crate::theme::colors::QUESTION);
        Ok(())
    }

    #[test]
    fn a_session_asking_pulses_its_question_marks_together() -> anyhow::Result<()> {
        let backend = draw_at(&planned(Mark::Asking, 4, 3), true, 48, 5)?;
        let marks: Vec<_> = backend
            .buffer()
            .content()
            .iter()
            .filter(|cell| cell.symbol() == glyphs::QUESTION)
            .map(|cell| cell.fg)
            .collect();
        assert_eq!(marks, [crate::theme::colors::QUESTION_DIM; 2]);
        Ok(())
    }

    #[test]
    fn an_interrupted_plan_stays_where_it_stopped() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Interrupted, 4, 3), true, 48)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(6, 2)].symbol(), glyphs::INTERRUPTED);
        Ok(())
    }

    #[test]
    fn past_ten_steps_the_bar_is_a_count() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 12, 7), false, 48)?;
        insta::assert_snapshot!(backend);
        let row = line(&backend, 0);
        assert!(row.contains("7/12 PR"));
        assert!(!row.contains(glyphs::PLAN_LEFT));
        Ok(())
    }

    #[test]
    fn a_row_without_plan_takes_one_line_selected_or_not() {
        let task = task_with(Mark::Working);
        assert_eq!(TaskRow::height(&task, true), 1);
        assert_eq!(TaskRow::height(&planned(Mark::Working, 4, 3), false), 1);
        assert_eq!(TaskRow::height(&planned(Mark::Working, 4, 1), true), 2);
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
