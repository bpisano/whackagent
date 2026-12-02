use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// What is left to do on a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskState {
    /// Idea, not grilled.
    Draft,
    /// Locked, being grilled.
    Grilling,
    /// Ready to code.
    Todo,
    /// Code being written.
    Coding,
    /// Coded, the user tests.
    ToTest,
    /// Reviewed, the user retests.
    ToClose,
    /// Closed.
    Done,
    /// Dropped.
    Canceled,
}

/// A state name whackagent doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown task state {0:?}")]
pub struct UnknownState(pub String);

impl TaskState {
    const ALL: [Self; 8] = [
        Self::Draft,
        Self::Grilling,
        Self::Todo,
        Self::Coding,
        Self::ToTest,
        Self::ToClose,
        Self::Done,
        Self::Canceled,
    ];

    /// Its name in task files and on boards: `to-test`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Grilling => "grilling",
            Self::Todo => "todo",
            Self::Coding => "coding",
            Self::ToTest => "to-test",
            Self::ToClose => "to-close",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }

    /// Whether work is still left: not done, not canceled.
    #[must_use]
    pub const fn is_live(self) -> bool {
        !matches!(self, Self::Done | Self::Canceled)
    }
}

impl fmt::Display for TaskState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for TaskState {
    type Err = UnknownState;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|state| state.name() == name)
            .ok_or_else(|| UnknownState(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_own_name() {
        assert!(
            TaskState::ALL
                .into_iter()
                .all(|state| state.name().parse() == Ok(state))
        );
    }

    #[test]
    fn refuses_an_unknown_name() {
        assert_eq!(
            "review".parse::<TaskState>(),
            Err(UnknownState("review".to_owned()))
        );
    }
}
