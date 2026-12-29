//! Plain data the screens show: projects, tasks, sessions, tabs, where ↵ on a task leads and
//! what ⇥ runs next, the workspaces folded from their journal, what `u` undoes, the tasks
//! changed ahead of their board and the folders of the user's home. No I/O but the local clock, no style.

mod autopilot_progress;
mod backend;
mod blockers;
mod folders;
mod launched;
mod lock;
mod next_step;
mod pending_task;
mod plan;
mod plugin_versions;
mod project;
mod pull_request;
mod release;
mod selection;
mod session;
mod session_target;
mod sprint_steps;
mod sync_trouble;
mod tabs;
mod task;
mod task_state;
mod undo;
mod version;
mod workspaces;

pub use autopilot_progress::AutopilotProgress;
pub use backend::{Backend, UnknownBackend};
pub use blockers::Blockers;
pub use folders::{Folder, FolderListing, FolderRow, Folders};
pub use launched::Launched;
pub use lock::{Holder, Lock, LockPhase, Machine};
pub use next_step::{Launch, NextStep};
pub use pending_task::{ChangeId, PendingTask};
pub use plan::{Plan, PlanStep};
pub use plugin_versions::{PluginVersions, UpdateOffer};
pub use project::Project;
pub use pull_request::{PrState, PullRequest};
pub use release::newer_release;
pub use selection::Selection;
pub use session::{
    AskedQuestion, JobId, Session, SessionId, SessionKind, SessionStatus, TitleSource, command_name,
};
pub use session_target::{Local, Mark, Resolution, SessionTarget, resolve};
pub use sprint_steps::sprint_steps;
pub use sync_trouble::SyncTrouble;
pub use tabs::Tabs;
pub use task::{Task, TaskId, TaskKey};
pub use task_state::{TaskState, UnknownState};
pub use undo::{ProjectTab, Reversible, TaskMove, UndoId, UndoStack};
pub(crate) use workspaces::JournalEvent;
pub use workspaces::{
    Conversations, EntryId, EntrySource, InboxGroup, InboxQuestion, InboxWorkspace, TimelineEntry, TimelineTask,
    Urgency, ViewEntry, ViewTask, Workspace, WorkspaceId, WorkspaceView, Workspaces,
};
