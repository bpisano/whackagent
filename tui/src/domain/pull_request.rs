use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// Where a pull request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrState {
    /// Open, still a draft.
    Draft,
    /// Open and ready to review or merge.
    Open,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

/// The pull request of a task's branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    /// Its number, as in `#42`.
    pub number: u32,
    /// Where it stands.
    pub state: PrState,
    /// Its page.
    pub url: String,
    /// When it was merged, when `gh` says.
    #[serde(default)]
    pub merged_at: Option<SystemTime>,
    /// The branch it brings in, `wa/42-add-login`.
    #[serde(default)]
    pub head: String,
    /// The branch it lands on, `main`.
    #[serde(default)]
    pub base: String,
}
