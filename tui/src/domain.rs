//! Plain data the screens show: projects, tasks, sessions, tabs. No I/O, no style.

mod backend;
mod project;
mod pull_request;
mod session;
mod tabs;
mod task;
mod task_state;

pub use backend::{Backend, UnknownBackend};
pub use project::Project;
pub use pull_request::{PrState, PullRequest};
pub use session::{Session, SessionId, SessionStatus};
pub use tabs::Tabs;
pub use task::{Task, TaskId, TaskKey};
pub use task_state::{TaskState, UnknownState};
