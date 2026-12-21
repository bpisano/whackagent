//! A workspace's tasks line by line, in the conversation's panel.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

mod task_row;

use task_row::TaskRow;

use crate::{
    domain::{PlanStep, Selection, Task, TaskKey},
    domain_components::{
        picked_emphasis,
        plan_step::{self, PlanStepRow, Stage},
    },
    theme::{glyphs, spacing},
};

/// Where the steps of a task start: under its number, past its state glyph.
const STEP_INDENT: u16 = 1 + spacing::WORD_GAP;

/// What marks the task rows: the one under the cursor, the picked ones.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Marks<'a> {
    /// The task under the cursor.
    pub(super) cursor: Option<&'a TaskKey>,
    /// The tasks picked.
    pub(super) selection: Option<&'a Selection>,
}

/// One line of the tasks: a task, or a step left in its plan, the last step closing its tree
/// guide.
#[derive(Debug, Clone, Copy)]
pub(super) enum TaskLine<'a> {
    Task(&'a Task),
    Step(&'a Task, &'a PlanStep, Stage, bool),
}

impl<'a> TaskLine<'a> {
    /// The lines of `tasks`, each followed by the steps left in its plan.
    pub(super) fn listing(tasks: &[&'a Task]) -> Vec<Self> {
        let mut lines = Vec::new();
        for &task in tasks {
            lines.push(Self::Task(task));
            let Some(plan) = &task.plan else {
                continue;
            };
            let steps: Vec<_> = plan_step::shown_steps(plan, false).collect();
            let last = steps.len().saturating_sub(1);
            lines.extend(
                steps
                    .into_iter()
                    .enumerate()
                    .map(|(index, (step, stage))| Self::Step(task, step, stage, index == last)),
            );
        }
        lines
    }

    /// Draws the line in `area` at animation `frame`, a task as `marks` say, a step indented
    /// under its task's number.
    pub(super) fn render(self, area: Rect, frame: usize, marks: Marks, buf: &mut Buffer) {
        match self {
            Self::Task(task) => {
                TaskRow::new(task, frame)
                    .marked(
                        marks.cursor == Some(&task.key),
                        picked_emphasis(marks.selection, &task.key),
                    )
                    .render(area, buf);
            }
            Self::Step(task, step, stage, last) => {
                let [_, steps] =
                    Layout::horizontal([Constraint::Length(STEP_INDENT), Constraint::Fill(1)])
                        .areas(area);
                let guide = if last {
                    glyphs::TREE_LAST
                } else {
                    glyphs::TREE_BRANCH
                };
                PlanStepRow::new(step, stage, plan_step::marker(task, frame), guide)
                    .render(steps, buf);
            }
        }
    }
}
