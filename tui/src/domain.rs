//! Plain data the screens show: projects, tasks, sessions and the hidden ones, where a thread
//! shows in the inbox and what happened to its tasks, tabs, where ↵ on a task leads and what ⇥
//! runs next, the workspaces folded from their journal, what `u` undoes and the tasks changed
//! ahead of their board. No I/O but the local clock, no style.

mod autopilot_batch;
mod autopilot_progress;
mod backend;
mod blockers;
mod hidden_sessions;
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
mod session_link;
mod session_target;
mod session_tree;
mod sprint_steps;
mod sync_trouble;
mod tabs;
mod task;
mod task_state;
mod thread_action;
mod thread_events;
mod thread_history;
mod thread_level;
mod thread_place;
mod undo;
mod version;
mod workspaces;

pub use autopilot_batch::{BatchTask, BatchTaskState};
pub use autopilot_progress::AutopilotProgress;
pub use backend::{Backend, UnknownBackend};
pub use blockers::Blockers;
pub use hidden_sessions::HiddenSessions;
pub use launched::Launched;
pub use lock::{Holder, Lock, LockPhase, Machine};
pub use next_step::{Launch, NextStep};
pub use pending_task::PendingTask;
pub use plan::{Plan, PlanStep};
pub use plugin_versions::{PluginVersions, UpdateOffer};
pub use project::Project;
pub use pull_request::{PrState, PullRequest};
pub use release::newer_release;
pub use selection::Selection;
pub use session::{
    AskedQuestion, JobId, Session, SessionId, SessionKind, SessionStatus, TitleSource, command_name,
};
pub use session_link::{AgentId, LinkEvent, Running, SessionLink, StateChange};
pub use session_target::{Local, Mark, Resolution, SessionTarget, resolve};
pub(crate) use session_tree::SessionTree;
pub use sprint_steps::sprint_steps;
pub use sync_trouble::SyncTrouble;
pub use tabs::Tabs;
pub use task::{Task, TaskId, TaskKey};
pub use task_state::{TaskState, UnknownState};
pub use thread_action::ThreadAction;
pub use thread_events::{CLOSE, HeldPr, StepNote, ThreadEvent, ThreadEvents};
pub use thread_history::{HistoryEntry, HistorySource, TouchedTask};
pub use thread_level::ThreadLevel;
#[cfg(test)]
pub use thread_place::testing;
pub use thread_place::{RECENTS_KEPT, ThreadPlace, day_of, today};
pub use undo::{Reversible, TaskMove, UndoStack};
pub(crate) use workspaces::JournalEvent;
pub use workspaces::{
    EntryId, EntrySource, InboxGroup, InboxQuestion, InboxWorkspace, TimelineEntry, TimelineTask,
    Urgency, ViewEntry, ViewTask, Workspace, WorkspaceId, WorkspaceView, Workspaces,
};
