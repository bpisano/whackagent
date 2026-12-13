//! A thread's tasks line by line, shared by the inbox and the thread's `Tâches` pane.

use ratatui::{
    buffer::Buffer,
    crossterm::event::KeyCode,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

mod thread_task_row;

use thread_task_row::ThreadTaskRow;

use super::board;
use crate::{
    app::{App, Msg},
    domain::{
        BatchTaskState, NextStep, PlanStep, Project, Selection, Session, Task, TaskKey, ThreadLevel,
    },
    domain_components::{
        picked_emphasis,
        plan_step::{self, PlanStepRow, Stage},
    },
    theme::{glyphs, spacing},
};

/// Where the steps of a task start: under its number, past its state glyph.
const STEP_INDENT: u16 = 1 + spacing::WORD_GAP;

/// What ⇥ on `cursor`, a task of a thread in `project`, runs in that thread's conversation: the
/// board's step for the picked tasks of `project`, else for `cursor`, without its merges (their
/// confirm shows on the board only), when one command runs it.
pub(super) fn thread_step(app: &App, project: &Project, cursor: &Task) -> Option<NextStep> {
    board::next_step(project, app.selection_of(project.root()), Some(cursor))
        .and_then(NextStep::without_merges)
        .filter(|step| step.command().is_some())
}

/// The message `key` asks for on `cursor`, a task of the thread of `session` in `project`, from
/// the thread's panel or the inbox: `espace` picks it, ⇥ sends its step to the thread, ↵ opens
/// its conversation.
pub(super) fn on_task_key(
    app: &App,
    project: &Project,
    session: &Session,
    cursor: &Task,
    key: KeyCode,
) -> Option<Msg> {
    let root = || project.root().to_path_buf();
    match key {
        KeyCode::Char(' ') => cursor
            .state
            .is_live()
            .then(|| Msg::ToggleSelection(root(), cursor.key.clone())),
        KeyCode::Tab => thread_step(app, project, cursor)
            .map(|step| Msg::RunInThread(session.id.clone(), step)),
        KeyCode::Enter => Some(Msg::OpenTask(root(), cursor.key.clone())),
        _ => None,
    }
}

/// What marks a thread's task rows: the one under the cursor, the picked ones.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Marks<'a> {
    /// The task under the cursor.
    pub(super) cursor: Option<&'a TaskKey>,
    /// The tasks picked.
    pub(super) selection: Option<&'a Selection>,
}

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
    /// task as `marks` say, a step indented under its task's number.
    pub(super) fn render(
        self,
        area: Rect,
        frame: usize,
        level: ThreadLevel,
        marks: Marks,
        buf: &mut Buffer,
    ) {
        match self {
            Self::Task(task, batch) => {
                ThreadTaskRow::new(task, batch, frame)
                    .at(level)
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
                    .at(level)
                    .render(steps, buf);
            }
        }
    }
}
