use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// The step a lock is taken for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LockPhase {
    /// `/wa-task` grills the task.
    Grilling,
    /// `/wa-code`, `/wa-feedback` or a review round works on its code.
    Coding,
}

/// Who took a lock and when, as the board says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    /// The claim's agent: `<machine>:<repo>`, or what `WA_AGENT` named.
    pub agent: String,
    /// When it was taken.
    pub since: SystemTime,
}

impl Holder {
    /// The machine it was taken on: `mbp` of `mbp:/Users/me/Dev/weathr`.
    #[must_use]
    pub fn machine(&self) -> &str {
        self.agent.split(':').next().unwrap_or(&self.agent)
    }
}

/// A board lock on a task. Never released by the TUI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    /// The step it is taken for.
    pub phase: LockPhase,
    /// Who holds it.
    pub holder: Holder,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_is_the_agent_before_its_repo() {
        let holder = Holder {
            agent: "alice-mbp:/Users/alice/Dev/weathr".to_owned(),
            since: SystemTime::UNIX_EPOCH,
        };
        assert_eq!(holder.machine(), "alice-mbp");
    }

    #[test]
    fn an_agent_named_by_hand_is_its_own_machine() {
        let holder = Holder {
            agent: "ci".to_owned(),
            since: SystemTime::UNIX_EPOCH,
        };
        assert_eq!(holder.machine(), "ci");
    }
}
