use crate::{
    actions::Action,
    components::{Edit, TextInput},
    domain::{LockPhase, NextStep, TaskId, TaskKey},
};

/// What a text field asks the user for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    /// The sprint to put these tasks in.
    Sprint(Vec<TaskKey>),
    /// Why these tasks are canceled.
    Cancel(Vec<TaskKey>),
    /// Whether to release the orphan lock of this task: a yes, nothing typed.
    Release {
        /// The task.
        task: TaskId,
        /// The step its lock was taken for.
        phase: LockPhase,
    },
    /// Whether to merge the pull requests of this next step, its merges only: a yes, nothing
    /// typed. Shown in the toolbar.
    Next(NextStep),
}

impl Purpose {
    /// Whether it only asks for a yes, ↵, no text.
    #[must_use]
    pub const fn is_confirm(&self) -> bool {
        matches!(self, Self::Release { .. } | Self::Next(_))
    }
}

/// A text field open above the toolbar, and the text typed in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    purpose: Purpose,
    input: TextInput,
}

impl Field {
    /// An empty field asking for `purpose`.
    #[must_use]
    pub fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            input: TextInput::default(),
        }
    }

    /// What it asks for.
    #[must_use]
    pub const fn purpose(&self) -> &Purpose {
        &self.purpose
    }

    /// The text typed so far.
    #[must_use]
    pub const fn input(&self) -> &TextInput {
        &self.input
    }

    pub(super) fn edit(&mut self, edit: Edit) {
        self.input.apply(edit);
    }

    pub(super) fn fill(&mut self, value: &str) {
        self.input = TextInput::from(value);
    }

    /// The action the typed text asks for, none while it is blank. A confirm asks for its
    /// action whatever is typed.
    pub(super) fn action(&self) -> Option<Action> {
        let text = self.input.value().trim().to_owned();
        if text.is_empty() && !self.purpose.is_confirm() {
            return None;
        }
        Some(match &self.purpose {
            Purpose::Sprint(tasks) => Action::SetSprint {
                tasks: tasks.clone(),
                sprint: text,
            },
            Purpose::Cancel(tasks) => Action::Cancel {
                tasks: tasks.clone(),
                reason: text,
            },
            &Purpose::Release { task, phase } => Action::Release { task, phase },
            Purpose::Next(step) => Action::Next(step.clone()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_field_asks_for_nothing() {
        let mut field = Field::new(Purpose::Cancel(vec![TaskKey::Number(TaskId(12))]));
        field.fill("  ");
        assert_eq!(field.action(), None);
    }

    #[test]
    fn a_confirm_asks_for_its_action_with_nothing_typed() {
        let field = Field::new(Purpose::Release {
            task: TaskId(12),
            phase: LockPhase::Coding,
        });
        assert_eq!(
            field.action(),
            Some(Action::Release {
                task: TaskId(12),
                phase: LockPhase::Coding,
            })
        );
    }

    #[test]
    fn a_sprint_field_moves_its_tasks() {
        let mut field = Field::new(Purpose::Sprint(vec![
            TaskKey::Number(TaskId(12)),
            TaskKey::Slug("add-login".to_owned()),
        ]));
        field.fill(" Login ");
        assert_eq!(
            field.action(),
            Some(Action::SetSprint {
                tasks: vec![
                    TaskKey::Number(TaskId(12)),
                    TaskKey::Slug("add-login".to_owned()),
                ],
                sprint: "Login".to_owned(),
            })
        );
    }
}
