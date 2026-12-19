//! Where the data comes from: task files, boards, pull requests, git, Claude sessions, the
//! tasks they are linked to and the workspace journal.
//! I/O only, run on worker threads, never on the UI thread.

mod backlog;
mod board_script;
mod board_stamp;
mod branches;
mod files;
mod git;
mod github;
mod installed_plugin;
mod links;
mod plan_file;
mod plane;
mod plugin_root;
mod processes;
mod project_config;
mod projects;
mod pull_requests;
mod releases;
mod runner;
mod sessions;
mod task_source;
#[cfg(test)]
pub(crate) mod testing;
mod transcript;
mod watch;
mod workspace_journal;

pub use backlog::Backlog;
pub(crate) use backlog::{is_item, link_end, link_target};
pub(crate) use board_script::BoardScript;
pub use board_stamp::github_stamp;
pub use branches::TaskBranches;
pub use files::{Copies, FilesSource};
pub use git::{Checkouts, Git, Ref, Worktree};
pub use github::GithubSource;
pub use installed_plugin::InstalledPlugin;
pub use links::{LinksError, LinksSource};
pub use plan_file::{is_plan_file, is_plan_folder, plan_folder, read_plans};
pub use plane::PlaneSource;
pub use plugin_root::PluginRoots;
pub use processes::{Processes, SystemProcesses};
pub use project_config::{ConfigError, ProjectConfig};
pub use projects::ProjectFinder;
pub use pull_requests::{PrBranches, PullRequests};
pub use releases::{REPO_URL, Releases};
pub use runner::{RunError, Runner, SystemRunner};
pub use sessions::{SessionError, SessionsSource};
pub use task_source::{Listed, SourceError, TaskSource};
pub use watch::{Change, Watch, WatchError};
pub use workspace_journal::{JournalError, WorkspaceJournal};
