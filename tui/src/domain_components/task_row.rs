//! One task as a board row.

use std::time::{Duration, SystemTime};

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};
use unicode_width::UnicodeWidthStr;

use super::state_badge;
use crate::{
    components::{Badge, Emphasis, Link, PlacedLink, Row},
    domain::{Blockers, Holder, Mark, Plan, PlanStep, Task},
    theme::{Tone, glyphs, spacing, styles},
};

const PR_LABEL: &str = "PR";
const ORPHAN_LABEL: &str = "abandonnée";
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const CURRENT_STEP: Badge = Badge::new(glyphs::PLAN_CURRENT, Tone::Normal);
/// Holds the marker's cell on a step not running, so every step title lines up.
const UNMARKED: Badge = Badge::new(" ", Tone::Dim);
/// Cells a state glyph or a step marker takes.
const GLYPH_WIDTH: u16 = 1;

/// Where a step of a plan stands against the running one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Done,
    Current,
    Upcoming,
}

/// Widths of the number, plan and PR number columns, so titles, plans and PR labels line up
/// across rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Columns {
    reference: usize,
    plan: usize,
    pr: usize,
}

impl Columns {
    /// The columns fitting every number and plan of `tasks`, and the PR number of the live ones.
    pub(crate) fn of<'a>(tasks: impl Iterator<Item = &'a Task>) -> Self {
        tasks.fold(Self::default(), |columns, task| Self {
            reference: task
                .reference()
                .map_or(0, |reference| reference.len())
                .max(columns.reference),
            plan: task
                .plan
                .as_ref()
                .map_or(0, |plan| {
                    let (done, left) = plan_label(plan);
                    done.chars().count() + left.chars().count()
                })
                .max(columns.plan),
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
/// its PR as a link. A done or blocked task fades out. Its plan's running and upcoming steps
/// hang under it, the done ones too while unfolded.
pub(crate) struct TaskRow<'a> {
    task: &'a Task,
    step: Option<String>,
    reference: Option<String>,
    blocked: bool,
    pending: Option<String>,
    delivered: Option<String>,
    holder: Option<String>,
    plan_label: Option<(String, String)>,
    pr_number: Option<String>,
    pr_label: String,
    pr_blank: Option<String>,
    selected: bool,
    unfolded: bool,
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
            plan_label: (columns.plan > 0).then(|| {
                let (done, left) = task.plan.as_ref().map_or_else(Default::default, plan_label);
                let width = columns.plan - left.chars().count();
                (format!("{done:>width$}"), left)
            }),
            pr_label: format!(
                "{PR_LABEL:<width$}",
                width = PR_LABEL.len() + columns.pr.saturating_sub(pr_width)
            ),
            pr_blank: (columns.pr > 0)
                .then(|| " ".repeat(PR_LABEL.len() + usize::from(spacing::WORD_GAP) + columns.pr)),
            pr_number,
            selected,
            unfolded: false,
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

    /// The same row showing the done steps of its plan too while `unfolded`.
    pub(crate) fn with_unfolded_plan(self, unfolded: bool) -> Self {
        Self { unfolded, ..self }
    }

    /// Lines the row of `task` takes: one, then one per plan step it shows while `unfolded` or not.
    pub(crate) fn height(task: &Task, unfolded: bool) -> u16 {
        let steps = task
            .plan
            .as_ref()
            .map_or(0, |plan| shown_steps(plan, unfolded).count());
        1 + u16::try_from(steps).unwrap_or(u16::MAX)
    }

    fn is_done(&self) -> bool {
        !self.task.state.is_live()
    }

    fn link(&self) -> Option<Link<'_>> {
        let pr = self.task.pr.as_ref().filter(|_| !self.is_done())?;
        Some(Link::new(self.pr_number.as_deref()?, &pr.url))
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

    /// The steps `plan` shows, each on a faint tree guide: done ones dim and crossed out, the
    /// running one after its marker, upcoming ones dim. Titles start under the task's title.
    fn render_steps(&self, plan: &Plan, area: Rect, buf: &mut Buffer) {
        let reference = self.reference.as_ref().map_or(0, |reference| {
            u16::try_from(reference.width())
                .unwrap_or(u16::MAX)
                .saturating_add(spacing::WORD_GAP)
        });
        let title_column = spacing::ROW_INDENT + GLYPH_WIDTH + spacing::ICON_GAP + reference;
        let guide = u16::try_from(glyphs::TREE_BRANCH.width()).unwrap_or(u16::MAX);
        let step_lead = guide + spacing::WORD_GAP + GLYPH_WIDTH + spacing::WORD_GAP;
        let [_, area] = Layout::horizontal([
            Constraint::Length(title_column.saturating_sub(step_lead)),
            Constraint::Fill(1),
        ])
        .areas(area);
        let steps: Vec<(&PlanStep, Stage)> = shown_steps(plan, self.unfolded).collect();
        let lines = Layout::vertical(steps.iter().map(|_| Constraint::Length(1))).split(area);
        for (place, ((step, stage), line)) in steps.iter().zip(lines.iter()).enumerate() {
            let guide = if place + 1 == steps.len() {
                glyphs::TREE_LAST
            } else {
                glyphs::TREE_BRANCH
            };
            let row = match stage {
                Stage::Done => Row::new(UNMARKED, &step.title)
                    .with_title_tone(Tone::Dim)
                    .crossed_out(),
                Stage::Current => Row::new(self.marker(), &step.title),
                Stage::Upcoming => Row::new(UNMARKED, &step.title).with_title_tone(Tone::Dim),
            };
            Widget::render(
                row.with_guide(guide)
                    .tight()
                    .flush()
                    .with_emphasis(self.emphasis),
                *line,
                buf,
            );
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
            self.plan_label
                .as_ref()
                .map(|(done, left)| Badge::new(done, Tone::Dim).followed_by(left, Tone::Faint)),
        );
        badges.extend(match link {
            Some(_) => Some(Badge::new(&self.pr_label, Tone::Dim)),
            None => self
                .pr_blank
                .as_deref()
                .map(|blank| Badge::new(blank, Tone::Dim)),
        });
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
        if let Some(plan) = &self.task.plan {
            self.render_steps(plan, steps, buf);
        }
    }
}

/// The steps `plan` shows: the running one and the ones after it, the done ones first while
/// `unfolded`. A plan all done shows its steps only unfolded.
fn shown_steps(plan: &Plan, unfolded: bool) -> impl Iterator<Item = (&PlanStep, Stage)> {
    plan.done()
        .filter(move |_| unfolded)
        .map(|step| (step, Stage::Done))
        .chain(plan.current_step().map(|step| (step, Stage::Current)))
        .chain(plan.upcoming().iter().map(|step| (step, Stage::Upcoming)))
}

/// `5/12`: the step `plan` stands on, over its step count.
fn plan_count(plan: &Plan) -> String {
    format!(
        "{}{}{}",
        plan.position(),
        glyphs::FRACTION,
        plan.steps.len()
    )
}

/// `▰▰` and `▱▱`: one cell per step of `plan`, the done ones then the ones left. Past ten
/// steps, its count alone.
fn plan_label(plan: &Plan) -> (String, String) {
    plan.cells().map_or_else(
        || (plan_count(plan), String::new()),
        |cells| {
            let done = cells.iter().filter(|done| **done).count();
            (
                glyphs::PLAN_DONE.repeat(done),
                glyphs::PLAN_LEFT.repeat(cells.len() - done),
            )
        },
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
    use crate::components::snapshot::styled;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey, TaskState};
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
        draw_on(task, false, false)
    }

    fn draw_on(task: &Task, selected: bool, unfolded: bool) -> anyhow::Result<TestBackend> {
        draw_at(task, selected, unfolded, 0)
    }

    fn draw_at(
        task: &Task,
        selected: bool,
        unfolded: bool,
        animation: usize,
    ) -> anyhow::Result<TestBackend> {
        let height = TaskRow::height(task, unfolded);
        let mut terminal = Terminal::new(TestBackend::new(48, height))?;
        terminal.draw(|frame| {
            let row = TaskRow::new(
                task,
                Columns::of(std::iter::once(task)),
                selected,
                Emphasis::Plain,
                animation,
            )
            .with_unfolded_plan(unfolded);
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
        let backend = draw_on(&planned(Mark::Working, 4, 3), false, false)?;
        insta::assert_snapshot!(backend);
        let row = line(&backend, 0);
        assert!(row.contains("▰▰▱▱ PR #31"));
        assert!(!row.contains("3/4"));
        let bar = row
            .find(glyphs::PLAN_DONE)
            .map(|byte| row[..byte].chars().count());
        let bar = u16::try_from(bar.unwrap_or_default())?;
        let buffer = backend.buffer();
        assert!(styled(&buffer[(bar, 0)], Tone::Dim));
        assert!(styled(&buffer[(bar + 2, 0)], Tone::Faint));
        assert!((bar..bar + 4).all(|x| buffer[(x, 0)].fg != crate::theme::colors::RUNNING));
        Ok(())
    }

    #[test]
    fn a_folded_plan_shows_the_running_step_then_the_upcoming_ones() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 4, 2), false, false)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer.area.height, 4);
        assert_eq!(buffer[(7, 1)].symbol(), glyphs::PLAN_CURRENT);
        assert!(styled(&buffer[(7, 1)], Tone::Normal));
        assert!(styled(&buffer[(9, 1)], Tone::Normal));
        assert!(styled(&buffer[(9, 2)], Tone::Dim));
        assert!(styled(&buffer[(9, 3)], Tone::Dim));
        assert!(!line(&backend, 1).contains("Step 1"));
        Ok(())
    }

    #[test]
    fn an_unfolded_plan_shows_its_done_steps_crossed_out_first() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 4, 2), false, true)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer.area.height, 5);
        assert!(line(&backend, 1).contains("Step 1"));
        assert!(buffer[(9, 1)].modifier.contains(Modifier::CROSSED_OUT));
        assert!(styled(&buffer[(9, 1)], Tone::Dim));
        assert_eq!(buffer[(7, 2)].symbol(), glyphs::PLAN_CURRENT);
        Ok(())
    }

    #[test]
    fn steps_hang_on_a_faint_tree_their_titles_under_the_task_title() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 3, 1), false, false)?;
        let buffer = backend.buffer();
        let column = |y: u16, text: &str| {
            let line = line(&backend, y);
            line.find(text).map(|byte| line[..byte].chars().count())
        };
        assert_eq!(column(0, "Add login"), Some(9));
        for y in 1..=3 {
            assert_eq!(column(y, "Step"), Some(9));
        }
        assert_eq!(buffer[(4, 1)].symbol(), "├");
        assert_eq!(buffer[(4, 2)].symbol(), "├");
        assert_eq!(buffer[(4, 3)].symbol(), "└");
        assert!(styled(&buffer[(4, 1)], Tone::Faint));
        assert!(styled(&buffer[(5, 3)], Tone::Faint));
        Ok(())
    }

    #[test]
    fn a_selected_row_fills_its_title_line_only() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 4, 3), true, false)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(0, 0)].bg, crate::theme::colors::SELECTION);
        assert_eq!(buffer[(47, 0)].bg, crate::theme::colors::SELECTION);
        for y in 1..buffer.area.height {
            assert!((0..48).all(|x| buffer[(x, y)].bg != crate::theme::colors::SELECTION));
        }
        Ok(())
    }

    #[test]
    fn a_session_asking_marks_the_running_step_with_a_question() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Asking, 4, 3), false, false)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(7, 1)].symbol(), glyphs::QUESTION);
        assert_eq!(backend.buffer()[(7, 1)].fg, crate::theme::colors::QUESTION);
        Ok(())
    }

    #[test]
    fn a_session_asking_pulses_its_question_marks_together() -> anyhow::Result<()> {
        let backend = draw_at(&planned(Mark::Asking, 4, 3), true, false, 5)?;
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
        let backend = draw_on(&planned(Mark::Interrupted, 4, 3), false, false)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(7, 1)].symbol(), glyphs::INTERRUPTED);
        assert_eq!(backend.buffer()[(7, 1)].fg, crate::theme::colors::WARNING);
        Ok(())
    }

    #[test]
    fn past_ten_steps_the_bar_is_a_count() -> anyhow::Result<()> {
        let backend = draw_on(&planned(Mark::Working, 12, 7), false, false)?;
        insta::assert_snapshot!(backend);
        let row = line(&backend, 0);
        assert!(row.contains("7/12 PR"));
        assert!(!row.contains(glyphs::PLAN_LEFT));
        Ok(())
    }

    #[test]
    fn a_row_takes_one_line_per_step_it_shows() {
        let task = task_with(Mark::Working);
        assert_eq!(TaskRow::height(&task, true), 1);
        assert_eq!(TaskRow::height(&planned(Mark::Working, 4, 3), false), 3);
        assert_eq!(TaskRow::height(&planned(Mark::Working, 4, 3), true), 5);
    }

    #[test]
    fn a_plan_all_done_shows_its_steps_only_unfolded() {
        let mut task = planned(Mark::Working, 3, 3);
        if let Some(plan) = &mut task.plan {
            plan.steps.iter_mut().for_each(|step| step.done = true);
            plan.current = None;
        }
        assert_eq!(TaskRow::height(&task, false), 1);
        assert_eq!(TaskRow::height(&task, true), 4);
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
