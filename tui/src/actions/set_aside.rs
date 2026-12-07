use std::fmt;

use crate::{
    domain::TaskKey,
    sources::{RunError, SourceError},
};

/// Why the merge pass left a pull request unmerged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Hold {
    /// `gh` refused it, for this reason: red checks, a base it can't reach.
    Refused(String),
    /// It conflicts with its base.
    Conflict,
    /// It builds on this pull request, left unmerged.
    Stacked(u32),
    /// The pass stopped at this pull request, whose branches `gh` didn't give: this one might
    /// build on it.
    Unreached(u32),
}

/// A pull request the merge pass left unmerged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetAside {
    pub(super) pr: u32,
    /// The branch it brings in, when `gh` said it: the ones stacked on it are set aside too.
    pub(super) head: Option<String>,
    pub(super) hold: Hold,
    /// Its task, sent to `/wa-close` to resolve it: none when nothing can.
    pub(super) close: Option<TaskKey>,
}

impl fmt::Display for SetAside {
    /// `PR #66 en conflit → /wa-close #64`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.hold {
            Hold::Refused(why) => write!(f, "PR #{} non mergée : {why}", self.pr)?,
            Hold::Conflict => write!(f, "PR #{} en conflit", self.pr)?,
            Hold::Stacked(below) => write!(f, "PR #{} empilée sur #{below}", self.pr)?,
            Hold::Unreached(at) => write!(f, "PR #{} non tentée après #{at}", self.pr)?,
        }
        match &self.close {
            Some(task) => write!(f, " → /wa-close {task}"),
            None => Ok(()),
        }
    }
}

/// `PR #66 en conflit → /wa-close #64 · PR #67 empilée sur #66 → /wa-close #65`, then why
/// `/wa-close` didn't start when it didn't.
pub(super) fn listed(aside: &[SetAside], unlaunched: Option<&RunError>) -> String {
    aside
        .iter()
        .map(ToString::to_string)
        .chain(unlaunched.map(|error| format!("/wa-close non lancé : {error}")))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Why `gh` failed, as it says it.
pub(super) fn reason(error: SourceError) -> String {
    match error {
        SourceError::Run(RunError::Failed { stderr, .. }) => stderr.trim().to_owned(),
        SourceError::Parse(error) => error.to_string(),
        other => other.to_string(),
    }
}

/// The task the branch `head` names, none for a branch not starting with `prefix`.
pub(super) fn task_of(head: &str, prefix: &str) -> Option<TaskKey> {
    head.strip_prefix(prefix).map(TaskKey::from_stem)
}
