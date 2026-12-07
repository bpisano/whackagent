use std::{iter, time::SystemTime};

use super::{Session, SessionStatus};

/// A session and its agents at work, ranked in the agents panel as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionTree<'a> {
    /// The session.
    pub(crate) root: &'a Session,
    /// Its agents that are not idle.
    pub(crate) agents: Vec<&'a Session>,
}

impl<'a> SessionTree<'a> {
    /// `root` and its agents among `listed` that are not idle.
    pub(crate) fn of(root: &'a Session, listed: impl IntoIterator<Item = &'a Session>) -> Self {
        let agents = listed
            .into_iter()
            .filter(|agent| agent.parent.as_ref() == Some(&root.id))
            .filter(|agent| agent.status != SessionStatus::Idle)
            .collect();
        Self { root, agents }
    }

    /// The most urgent status of the root and its agents.
    pub(crate) fn status(&self) -> SessionStatus {
        self.agents
            .iter()
            .map(|agent| agent.status)
            .fold(self.root.status, Ord::min)
    }

    /// Whether a conversation of the tree moved after `at`, or can't be told.
    pub(crate) fn moved_after(&self, at: SystemTime) -> bool {
        iter::once(self.root)
            .chain(self.agents.iter().copied())
            .any(|session| session.last_active.is_none_or(|active| active > at))
    }
}
