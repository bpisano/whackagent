use std::{path::PathBuf, sync::Arc, time::Duration};

use super::Cache;
use crate::{
    domain::Machine,
    sources::{LinksSource, Processes, Runner},
};

/// How often each source runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ttls {
    /// Remote boards: `github-board list`, `plane-board list`; `git fetch` too.
    pub board: Duration,
    /// `gh pr list`.
    pub pull_requests: Duration,
    /// Worktrees and the projects found from transcripts.
    pub git: Duration,
    /// Claude sessions and their transcripts.
    pub sessions: Duration,
}

impl Default for Ttls {
    fn default() -> Self {
        Self {
            board: Duration::from_secs(30),
            pull_requests: Duration::from_secs(20),
            git: Duration::from_secs(10),
            sessions: Duration::from_secs(2),
        }
    }
}

/// Where the sync reads and what it runs with.
pub struct SyncConfig {
    /// Claude's folder, `~/.claude`.
    pub claude_home: PathBuf,
    /// The snapshot shown at launch.
    pub cache: Cache,
    /// The plugin folder holding `scripts/`, none when it can't be found: boards go stale.
    pub plugin_root: Option<PathBuf>,
    /// Runs `git`, `gh` and the board scripts.
    pub runner: Arc<dyn Runner>,
    /// Tells which Claude processes still run.
    pub processes: Arc<dyn Processes>,
    /// The sessions of this machine linked to tasks.
    pub links: LinksSource,
    /// This machine, as board claims name it.
    pub machine: Machine,
    /// How often each source runs.
    pub ttls: Ttls,
}
