//! Plain data the screens show: projects, tasks, sessions, tabs, and where ↵ on a task leads.
//! No I/O, no style.

mod autopilot_batch;
mod autopilot_progress;
mod backend;
mod lock;
mod plan;
mod plugin_versions;
mod project;
mod pull_request;
mod selection;
mod session;
mod session_link;
mod session_target;
mod tabs;
mod task;
mod task_state;

pub use autopilot_batch::{BatchTask, BatchTaskState};
pub use autopilot_progress::AutopilotProgress;
pub use backend::{Backend, UnknownBackend};
pub use lock::{Holder, Lock, LockPhase, Machine};
pub use plan::{Plan, PlanStep};
pub use plugin_versions::{PluginVersions, UpdateOffer};
pub use project::Project;
pub use pull_request::{PrState, PullRequest};
pub use selection::Selection;
pub use session::{JobId, Session, SessionId, SessionStatus, TitleSource};
pub use session_link::{AgentId, LinkEvent, Running, SessionLink};
pub use session_target::{Local, Mark, Resolution, SessionTarget, resolve};
pub use tabs::Tabs;
pub use task::{Task, TaskId, TaskKey};
pub use task_state::{TaskState, UnknownState};
