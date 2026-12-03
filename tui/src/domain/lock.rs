use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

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

impl LockPhase {
    /// Its name on the board: `grilling`, `coding`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grilling => "grilling",
            Self::Coding => "coding",
        }
    }
}

/// A machine as claims name it: `MacBookPro` for `MacBookPro.lan`, case aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine(String);

impl Machine {
    /// The machine called `name`, its domain left out: `MacBookPro.local` → `macbookpro`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        let host = name.split('.').next().unwrap_or(name);
        Self(host.to_lowercase())
    }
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

    /// How long ago it was taken, at `now`: zero for a claim dated in the future.
    #[must_use]
    pub fn age(&self, now: SystemTime) -> Duration {
        now.duration_since(self.since).unwrap_or_default()
    }

    /// Whether it was taken on `machine`, in one of `checkouts` when it names a folder. An
    /// agent named by `WA_AGENT` names no machine: never this one.
    #[must_use]
    pub fn is_on(&self, machine: &Machine, checkouts: &[PathBuf]) -> bool {
        let Some((host, _)) = self.agent.split_once(':') else {
            return false;
        };
        Machine::new(host) == *machine
            && self
                .folder()
                .is_none_or(|folder| checkouts.iter().any(|checkout| checkout == folder))
    }

    /// The checkout it was taken in: `/Users/me/Dev/weathr` of `mbp:/Users/me/Dev/weathr`.
    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        self.agent
            .split_once(':')
            .map(|(_, folder)| Path::new(folder))
            .filter(|folder| !folder.as_os_str().is_empty())
    }
}

/// A board lock on a task. The TUI releases it only once orphan, when the user asks.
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

    fn holder(agent: &str) -> Holder {
        Holder {
            agent: agent.to_owned(),
            since: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn the_machine_is_the_agent_before_its_repo() {
        assert_eq!(
            holder("alice-mbp:/Users/alice/Dev/weathr").machine(),
            "alice-mbp"
        );
    }

    #[test]
    fn a_claim_is_as_old_as_the_time_since_it_was_taken() {
        let claim = holder("alice-mbp:/repo");
        let now = SystemTime::UNIX_EPOCH + Duration::from_hours(2);
        assert_eq!(claim.age(now), Duration::from_hours(2));
        assert_eq!(claim.age(SystemTime::UNIX_EPOCH), Duration::ZERO);
    }

    #[test]
    fn an_agent_named_by_hand_is_its_own_machine() {
        assert_eq!(holder("ci").machine(), "ci");
    }

    fn here() -> (Machine, Vec<PathBuf>) {
        (
            Machine::new("MacBookPro.lan"),
            vec![
                PathBuf::from("/Users/bpisano/Dev/Claude/Plugins/whackagent"),
                PathBuf::from("/Users/bpisano/Dev/Claude/Plugins/.wa-worktrees/14-link"),
            ],
        )
    }

    #[test]
    fn a_machine_is_named_without_its_domain_nor_case() {
        assert_eq!(Machine::new("MacBookPro.local"), Machine::new("macbookpro"));
    }

    #[test]
    fn a_claim_from_this_machine_in_this_project_is_on_it() {
        let (machine, checkouts) = here();
        let claim = holder("MacBookPro:/Users/bpisano/Dev/Claude/Plugins/whackagent");
        assert!(claim.is_on(&machine, &checkouts));
    }

    #[test]
    fn a_claim_from_a_worktree_of_this_project_is_on_it() {
        let (machine, checkouts) = here();
        let claim = holder("MacBookPro:/Users/bpisano/Dev/Claude/Plugins/.wa-worktrees/14-link");
        assert!(claim.is_on(&machine, &checkouts));
    }

    #[test]
    fn a_claim_from_another_machine_is_not() {
        let (machine, checkouts) = here();
        let claim = holder("alice-mbp:/Users/bpisano/Dev/Claude/Plugins/whackagent");
        assert!(!claim.is_on(&machine, &checkouts));
    }

    #[test]
    fn a_claim_from_another_clone_on_this_machine_is_not() {
        let (machine, checkouts) = here();
        assert!(!holder("MacBookPro:/tmp/other-clone").is_on(&machine, &checkouts));
    }

    #[test]
    fn an_agent_named_by_hand_is_on_no_machine() {
        let (machine, checkouts) = here();
        assert!(!holder("ci").is_on(&machine, &checkouts));
    }
}
