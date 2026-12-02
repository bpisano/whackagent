use crate::{
    actions::Action,
    components::{Edit, TextInput},
    domain::TaskId,
};

/// What a text field asks the user for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    /// The sprint to put these tasks in.
    Sprint(Vec<TaskId>),
    /// Why these tasks are canceled.
    Cancel(Vec<TaskId>),
    /// A new idea.
    Idea,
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

    /// The action the typed text asks for, none while it is blank.
    pub(super) fn action(&self) -> Option<Action> {
        let text = self.input.value().trim().to_owned();
        if text.is_empty() {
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
            Purpose::Idea => Action::Draft(text),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_field_asks_for_nothing() {
        let mut field = Field::new(Purpose::Cancel(vec![TaskId(12)]));
        field.fill("  ");
        assert_eq!(field.action(), None);
    }

    #[test]
    fn a_sprint_field_moves_its_tasks() {
        let mut field = Field::new(Purpose::Sprint(vec![TaskId(12), TaskId(13)]));
        field.fill(" Login ");
        assert_eq!(
            field.action(),
            Some(Action::SetSprint {
                tasks: vec![TaskId(12), TaskId(13)],
                sprint: "Login".to_owned(),
            })
        );
    }
}
