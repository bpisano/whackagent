use std::fmt;

use super::LaunchError;
use crate::{
    domain::{HeldPr, StepNote, TaskKey},
    sources::{RunError, SourceError},
};

/// How the notice starts why `/wa-close` didn't start.
const CLOSE_UNLAUNCHED: &str = "/wa-close non lancé : ";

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
    /// Its task, from its branch: none when the branch names none.
    pub(super) task: Option<TaskKey>,
    /// Whether its task goes to `/wa-close` to resolve it.
    pub(super) close: bool,
}

impl SetAside {
    /// Its task, when it goes to `/wa-close`.
    pub(super) fn closed(&self) -> Option<&TaskKey> {
        self.task.as_ref().filter(|_| self.close)
    }

    /// What held it: `PR #66 en conflit`.
    pub(super) fn held(&self) -> String {
        match &self.hold {
            Hold::Refused(why) => format!("PR #{} non mergée : {why}", self.pr),
            Hold::Conflict => format!("PR #{} en conflit", self.pr),
            Hold::Stacked(below) => format!("PR #{} empilée sur #{below}", self.pr),
            Hold::Unreached(at) => format!("PR #{} non tentée après #{at}", self.pr),
        }
    }

    /// What the user hears about it: a refusal with a task as a held pull request a thread may
    /// tell, the rest as a part of the notice. None for one sent to a `/wa-close` that started,
    /// whose session tells it.
    pub(super) fn note(&self, close_started: bool) -> Option<StepNote> {
        match (&self.hold, &self.task) {
            (Hold::Refused(reason), Some(task)) => Some(StepNote::Held(HeldPr {
                pr: self.pr,
                task: task.clone(),
                reason: reason.clone(),
            })),
            _ if close_started && self.closed().is_some() => None,
            _ => Some(StepNote::Notice(self.to_string())),
        }
    }
}

impl fmt::Display for SetAside {
    /// `PR #66 en conflit → /wa-close #64`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.held())?;
        match self.closed() {
            Some(task) => write!(f, " → /wa-close {task}"),
            None => Ok(()),
        }
    }
}

/// `PR #66 en conflit → /wa-close #64 · PR #67 empilée sur #66 → /wa-close #65`, then why
/// `/wa-close` didn't start when it didn't.
pub(super) fn listed(aside: &[SetAside], unlaunched: Option<&LaunchError>) -> String {
    aside
        .iter()
        .map(ToString::to_string)
        .chain(unlaunched.map(|error| format!("{CLOSE_UNLAUNCHED}{error}")))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What held the ones of `aside` sent to `/wa-close`, for it to read: `PR #66 en conflit · PR
/// #67 empilée sur #66`.
pub(super) fn close_reason(aside: &[SetAside]) -> String {
    aside
        .iter()
        .filter(|held| held.closed().is_some())
        .map(SetAside::held)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What the user hears about the pull requests of `aside`, then why `/wa-close` didn't start
/// when it didn't.
pub(super) fn notes(aside: &[SetAside], unlaunched: Option<&LaunchError>) -> Vec<StepNote> {
    aside
        .iter()
        .filter_map(|held| held.note(unlaunched.is_none()))
        .chain(unlaunched.map(|error| StepNote::Notice(format!("{CLOSE_UNLAUNCHED}{error}"))))
        .collect()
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
