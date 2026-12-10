//! A thread's tasks line by line, shared by the inbox and the thread's `Tâches` pane.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

mod thread_task_row;

use thread_task_row::ThreadTaskRow;

use crate::{
    domain::{BatchTaskState, PlanStep, Project, Session, Task, ThreadLevel},
    domain_components::plan_step::{self, PlanStepRow, Stage},
    theme::{glyphs, spacing},
};

/// Where the steps of a task start: under its number, past its state glyph.
const STEP_INDENT: u16 = 1 + spacing::WORD_GAP;

/// One line of a thread's tasks: a task, or a step left in its plan, the last step closing its
/// tree guide.
#[derive(Debug, Clone, Copy)]
pub(super) enum TaskLine<'a> {
    Task(&'a Task, Option<BatchTaskState>),
    Step(&'a Task, &'a PlanStep, Stage, bool),
}

impl<'a> TaskLine<'a> {
    /// The lines of the tasks the thread of `session` works on, each followed by the steps left
    /// in its plan.
    pub(super) fn of(project: &'a Project, session: &Session) -> Vec<Self> {
        let mut lines = Vec::new();
        for (task, batch) in project.thread_tasks(session) {
            lines.push(Self::Task(task, batch));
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

    /// Draws the line in `area` at animation `frame`, as much weight as its thread's `level`, a
    /// step indented under its task's number.
    pub(super) fn render(self, area: Rect, frame: usize, level: ThreadLevel, buf: &mut Buffer) {
        match self {
            Self::Task(task, batch) => {
                ThreadTaskRow::new(task, batch, frame)
                    .at(level)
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
                    .at(level)
                    .render(steps, buf);
            }
        }
    }
}
