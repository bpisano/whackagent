//! One step of a task's plan on its tree guide, shared by the board's task rows and the inbox.

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use super::state_badge;
use crate::{
    components::{Badge, Emphasis, Row},
    domain::{InboxGroup, Mark, Plan, PlanStep, Task},
    theme::{Tone, glyphs},
};

const CURRENT_STEP: Badge = Badge::new(glyphs::PLAN_CURRENT, Tone::Normal);
/// Holds the marker's cell on a step not running, so every step title lines up.
const UNMARKED: Badge = Badge::new(" ", Tone::Dim);

/// Where a step of a plan stands against the running one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Done,
    Current,
    Upcoming,
}

/// The steps `plan` shows: the running one and the ones after it, the done ones first while
/// `unfolded`. A plan all done shows its steps only unfolded.
pub(crate) fn shown_steps(plan: &Plan, unfolded: bool) -> impl Iterator<Item = (&PlanStep, Stage)> {
    plan.done()
        .filter(move |_| unfolded)
        .map(|step| (step, Stage::Done))
        .chain(plan.current_step().map(|step| (step, Stage::Current)))
        .chain(plan.upcoming().iter().map(|step| (step, Stage::Upcoming)))
}

/// What stands before the running step of `task` at animation `frame`: its session stopped,
/// asks, is blocked, or works.
pub(crate) fn marker(task: &Task, frame: usize) -> Badge<'static> {
    match task.mark {
        Some(Mark::Interrupted) => state_badge::INTERRUPTED,
        Some(Mark::Asking) => state_badge::question(frame),
        Some(Mark::Blocked) => state_badge::BLOCKED,
        _ => CURRENT_STEP,
    }
}

/// One step on its faint tree `guide`: done dim and crossed out, running after its `marker`,
/// upcoming dim.
pub(crate) struct PlanStepRow<'a> {
    step: &'a PlanStep,
    stage: Stage,
    marker: Badge<'a>,
    guide: &'a str,
    emphasis: Emphasis,
    group: InboxGroup,
}

impl<'a> PlanStepRow<'a> {
    pub(crate) const fn new(
        step: &'a PlanStep,
        stage: Stage,
        marker: Badge<'a>,
        guide: &'a str,
    ) -> Self {
        Self {
            step,
            stage,
            marker,
            guide,
            emphasis: Emphasis::Plain,
            group: InboxGroup::Action,
        }
    }

    /// Weighs as much as the inbox `group` its workspace ranks in: past the action group, the
    /// running step's title secondary too, its marker in its colors.
    pub(crate) const fn at(self, group: InboxGroup) -> Self {
        Self { group, ..self }
    }

    /// Stands out, or steps back, with its task's row.
    pub(crate) const fn with_emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }
}

impl Widget for PlanStepRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let row = match self.stage {
            Stage::Done => Row::new(UNMARKED, &self.step.title)
                .with_title_tone(Tone::Dim)
                .crossed_out(),
            Stage::Current if !matches!(self.group, InboxGroup::Action) => {
                Row::new(self.marker, &self.step.title).with_title_tone(Tone::Dim)
            }
            Stage::Current => Row::new(self.marker, &self.step.title),
            Stage::Upcoming => Row::new(UNMARKED, &self.step.title).with_title_tone(Tone::Dim),
        };
        Widget::render(
            row.with_guide(self.guide)
                .tight()
                .flush()
                .with_emphasis(self.emphasis),
            area,
            buf,
        );
    }
}
