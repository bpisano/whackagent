use std::{path::PathBuf, sync::Arc, time::Duration};

use super::Cache;
use crate::{
    domain::Machine,
    sources::{PluginRoots, Processes, Runner, WorkspaceJournal},
};

/// How often each source outside this machine is asked. Local files are read when they change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ttls {
    /// Remote boards: `github-board list`; `git fetch` too.
    pub board: Duration,
    /// `gh pr list`. Sessions are also looked at again this often: a killed process writes
    /// no file.
    pub pull_requests: Duration,
    /// whackagent's releases: `git ls-remote --tags`.
    pub release: Duration,
}

impl Default for Ttls {
    fn default() -> Self {
        Self {
            board: Duration::from_secs(30),
            pull_requests: Duration::from_secs(20),
            release: Duration::from_hours(6),
        }
    }
}

/// Where the sync reads and what it runs with.
pub struct SyncConfig {
    /// The main checkouts of the projects the user added: the only ones kept up to date, until
    /// [`super::Worker::track`] changes them.
    pub projects: Vec<PathBuf>,
    /// Claude's folder, `~/.claude`.
    pub claude_home: PathBuf,
    /// The snapshot shown at launch.
    pub cache: Cache,
    /// Where each project finds the plugin's `scripts/`: a project without says so.
    pub plugins: PluginRoots,
    /// Runs `git`, `gh` and the board scripts.
    pub runner: Arc<dyn Runner>,
    /// Tells which Claude processes still run.
    pub processes: Arc<dyn Processes>,
    /// The journal of the workspaces, read when it changes.
    pub journal: WorkspaceJournal,
    /// This machine, as board claims name it.
    pub machine: Machine,
    /// How often each remote source runs.
    pub ttls: Ttls,
}
