//! Plain data the screens show: projects, tasks, sessions. No I/O, no style.

mod project;
mod session;
mod task;

pub use project::Project;
pub use session::{Session, SessionId};
pub use task::{Task, TaskId};
