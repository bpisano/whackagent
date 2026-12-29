//! Workspaces: one session the TUI launched, with the tasks it works on. The workspace journal
//! is the truth for them, and folding it is deterministic: nothing is read from the sessions.
//! The inbox then reads them beside the projects, and the view reads one beside its project.
//! No I/O.

mod inbox;
mod journal_event;
mod launch;
mod view;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use self::journal_event::TaskEvent;
use super::{JobId, SessionId, SessionKind, TaskKey, TaskState};

pub use self::inbox::{InboxGroup, InboxQuestion, InboxWorkspace, Urgency};
pub(crate) use self::journal_event::JournalEvent;
pub use self::launch::Conversations;
pub use self::view::{EntryId, EntrySource, ViewEntry, ViewTask, WorkspaceView};

/// The command of the timeline entry a reopened conversation gets.
const RESUMED: &str = "reprise";

/// Id of a workspace, `W3`: one per machine, never reused.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkspaceId(pub String);

impl WorkspaceId {
    /// Its number, `3` for `W3`: the higher, the newer the workspace.
    fn number(&self) -> Option<u32> {
        self.0.strip_prefix('W')?.parse().ok()
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The states one task went through during one command run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTask {
    /// The task.
    pub task: TaskKey,
    /// Its states in order; empty when the run listed it without a state change.
    pub path: Vec<TaskState>,
    /// Whether the run created it.
    pub created: bool,
}

/// One command run in a workspace: one launch, or an absorbed conversation reopened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    /// The command, empty for a request in the user's words.
    pub command: String,
    /// What it was run for.
    pub kind: SessionKind,
    /// The Claude session it ran in, when known.
    pub session: Option<SessionId>,
    /// The tasks it worked on.
    pub tasks: Vec<TimelineTask>,
    /// The absorbed workspace whose conversation was reopened, for a `reprise`.
    pub resumed: Option<WorkspaceId>,
    /// The background jobs that ran its conversation.
    pub jobs: Vec<JobId>,
    /// When it started, none for a line the journal doesn't date.
    pub at: Option<SystemTime>,
}

/// One session the TUI launched, with the tasks it works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Its id.
    pub id: WorkspaceId,
    /// What its latest command was run for.
    pub kind: SessionKind,
    /// Its latest command.
    pub command: String,
    /// The main checkout it was first launched in.
    pub project: PathBuf,
    /// The Claude session of its latest command, when known.
    pub session: Option<SessionId>,
    /// The tasks it holds, in the order they joined.
    pub tasks: Vec<TaskKey>,
    /// Whether it is archived.
    pub archived: bool,
    /// The workspace it was absorbed into.
    pub absorbed_into: Option<WorkspaceId>,
    /// Its command runs, oldest first: the view shows them newest first.
    pub timeline: Vec<TimelineEntry>,
}

/// Every workspace, as the journal tells it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspaces {
    by_id: BTreeMap<WorkspaceId, Workspace>,
    jobs: BTreeMap<JobId, WorkspaceId>,
    /// The tasks last put in canceled, each with its project: no board lists them.
    canceled: BTreeSet<(PathBuf, TaskKey)>,
    /// The canceled tasks asked to be put back, until they are.
    restoring: BTreeSet<(PathBuf, TaskKey)>,
}

impl Workspaces {
    /// Applies the lines of `journal` in file order: the same text gives the same workspaces.
    #[must_use]
    pub fn fold(journal: &str) -> Self {
        let mut folded = Self::default();
        for line in journal.lines() {
            if let Some(event) = journal_event::parse(line) {
                folded.apply(event, journal_event::stamp(line));
            }
        }
        folded
    }

    /// The workspace `id` itself, archived or absorbed ones included.
    #[must_use]
    pub fn get(&self, id: &WorkspaceId) -> Option<&Workspace> {
        self.by_id.get(id)
    }

    /// Every workspace, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Workspace> {
        self.by_id.values()
    }

    /// The one workspace holding the task `task` of `project`: two projects can number a task
    /// alike.
    #[must_use]
    pub fn holder(&self, project: &Path, task: &TaskKey) -> Option<&WorkspaceId> {
        self.iter()
            .find(|workspace| workspace.project == project && workspace.tasks.contains(task))
            .map(|workspace| &workspace.id)
    }

    /// The workspace whose session the background `job` runs, absorbed or not.
    #[must_use]
    pub fn workspace_of_job(&self, job: &JobId) -> Option<&WorkspaceId> {
        self.jobs.get(job)
    }

    /// The workspace `id` stands for: itself, else the one it was absorbed into, to the end.
    #[must_use]
    pub fn resolve<'a>(&'a self, id: &'a WorkspaceId) -> &'a WorkspaceId {
        let mut current = id;
        let mut seen = BTreeSet::from([id]);
        while let Some(next) = self
            .get(current)
            .and_then(|workspace| workspace.absorbed_into.as_ref())
            && seen.insert(next)
        {
            current = next;
        }
        current
    }

    /// Applies `events` here, ahead of the journal lines telling them.
    pub(crate) fn ahead(&mut self, events: Vec<JournalEvent>) {
        for event in events {
            self.apply(event, None);
        }
    }

    fn apply(&mut self, event: JournalEvent, at: Option<SystemTime>) {
        match event {
            JournalEvent::Launch {
                ws,
                kind,
                command,
                session,
                project,
            } => {
                let run = TimelineEntry {
                    command,
                    kind,
                    session,
                    tasks: Vec::new(),
                    resumed: None,
                    jobs: Vec::new(),
                    at,
                };
                self.launch(ws, project, run);
            }
            JournalEvent::Create(event) => {
                self.note_state(&event);
                self.advance(event, true);
            }
            JournalEvent::Claim(event)
            | JournalEvent::Release(event)
            | JournalEvent::State(event) => {
                self.note_state(&event);
                self.advance(event, false);
            }
            JournalEvent::LaunchFailed { ws } => self.take_back_launch(&ws),
            JournalEvent::Job { ws, job } => self.run_by(ws, job),
            JournalEvent::Resume { ws, from } => self.resume(&ws, from, at),
            JournalEvent::Move { task, from, to } => {
                self.move_task(task.key(), from.as_ref(), to.as_ref());
            }
            JournalEvent::Archive { ws } => self.set_archived(&ws, true),
            JournalEvent::Unarchive { ws } => self.set_archived(&ws, false),
            JournalEvent::Absorb { ws, into } => self.absorb(&ws, &into),
            JournalEvent::Restoring { task, project } => {
                let task = task.key();
                if let Some(holder) = self.holder(&project, &task).cloned() {
                    self.set_archived(&holder, false);
                }
                self.restoring.insert((project, task));
            }
            JournalEvent::RestoreRefused { task, project } => {
                self.restoring.remove(&(project, task.key()));
            }
        }
    }

    /// Keeps whether the task of `event` is canceled, in a workspace or not. A cancel landing
    /// after the task was asked back is the one being undone: only another state ends that.
    fn note_state(&mut self, event: &TaskEvent) {
        let Some(to) = event.to else {
            return;
        };
        let launched_in = || {
            let id = self.resolve(event.ws.as_ref()?);
            self.get(id).map(|workspace| workspace.project.clone())
        };
        let Some(project) = event.project.clone().or_else(launched_in) else {
            return;
        };
        let task = (project, event.task.clone().key());
        if to == TaskState::Canceled {
            self.canceled.insert(task);
        } else {
            self.canceled.remove(&task);
            self.restoring.remove(&task);
        }
    }

    fn launch(&mut self, id: WorkspaceId, project: PathBuf, run: TimelineEntry) {
        let workspace = self
            .by_id
            .entry(id.clone())
            .or_insert_with(|| Workspace {
                id,
                kind: run.kind,
                command: String::new(),
                project,
                session: None,
                tasks: Vec::new(),
                archived: false,
                absorbed_into: None,
                timeline: Vec::new(),
            });
        workspace.kind = run.kind;
        workspace.command.clone_from(&run.command);
        workspace.session.clone_from(&run.session);
        workspace.timeline.push(run);
    }

    /// Drops the latest run of the workspace `id`, which never started: one before it stands
    /// again. A run that did something, or the only one, stays.
    fn take_back_launch(&mut self, id: &WorkspaceId) {
        let Some(workspace) = self.by_id.get_mut(id) else {
            return;
        };
        let [.., before, last] = workspace.timeline.as_slice() else {
            return;
        };
        if !last.jobs.is_empty() || !last.tasks.is_empty() {
            return;
        }
        workspace.kind = before.kind;
        workspace.command.clone_from(&before.command);
        workspace.session.clone_from(&before.session);
        workspace.timeline.pop();
    }

    /// The job `job` runs the conversation of the latest run of the workspace `id`.
    fn run_by(&mut self, id: WorkspaceId, job: JobId) {
        if let Some(run) = self
            .by_id
            .get_mut(&id)
            .and_then(|workspace| workspace.timeline.last_mut())
        {
            run.jobs.push(job.clone());
        }
        self.jobs.insert(job, id);
    }

    /// A task event: the task joins the workspace it happened in and extends its latest run,
    /// which `creates` it or not.
    fn advance(&mut self, event: TaskEvent, creates: bool) {
        let Some(ws) = event.ws else {
            return;
        };
        // An absorbed conversation still carries its old id.
        let ws = self.resolve(&ws).clone();
        if self.is_elsewhere(&ws, event.project.as_deref()) {
            return;
        }
        let task = event.task.key();
        self.join(&ws, &task);
        let Some(listed) = self.task_in_latest_run(&ws, task) else {
            return;
        };
        listed.created |= creates;
        let Some(to) = event.to else {
            return;
        };
        if listed.path.is_empty() {
            listed.path.extend(event.from);
        }
        if listed.path.last() != Some(&to) {
            listed.path.push(to);
        }
    }

    /// The task `task` in the latest run of the workspace `id`, listed there if not yet.
    fn task_in_latest_run(
        &mut self,
        id: &WorkspaceId,
        task: TaskKey,
    ) -> Option<&mut TimelineTask> {
        let run = self.by_id.get_mut(id)?.timeline.last_mut()?;
        let index = run
            .tasks
            .iter()
            .position(|listed| listed.task == task)
            .unwrap_or_else(|| {
                run.tasks.push(TimelineTask {
                    task,
                    path: Vec::new(),
                    created: false,
                });
                run.tasks.len() - 1
            });
        Some(&mut run.tasks[index])
    }

    /// Whether a task of `project` is of another project than the workspace `id`: their numbers
    /// can be the same, the workspace must not take the wrong task.
    fn is_elsewhere(&self, id: &WorkspaceId, project: Option<&Path>) -> bool {
        project.is_some_and(|project| {
            self.get(id)
                .is_some_and(|workspace| workspace.project != project)
        })
    }

    /// Gives `task` from the workspace `from` to `to`, or to none.
    fn move_task(&mut self, task: TaskKey, from: Option<&WorkspaceId>, to: Option<&WorkspaceId>) {
        if to.is_some_and(|to| !self.by_id.contains_key(to)) {
            return;
        }
        if let Some(workspace) = from.and_then(|from| self.by_id.get_mut(from)) {
            workspace.tasks.retain(|held| *held != task);
        }
        if let Some(to) = to {
            self.join(to, &task);
            self.task_in_latest_run(to, task);
        }
    }

    /// Opens a `reprise` entry in the workspace `id`, once while nothing happens in it.
    fn resume(&mut self, id: &WorkspaceId, from: WorkspaceId, at: Option<SystemTime>) {
        let Some(kind) = self.get(&from).map(|workspace| workspace.kind) else {
            return;
        };
        let Some(workspace) = self.by_id.get_mut(id) else {
            return;
        };
        let already = workspace
            .timeline
            .last()
            .is_some_and(|run| run.resumed.as_ref() == Some(&from) && run.tasks.is_empty());
        if !already {
            workspace.timeline.push(TimelineEntry {
                command: RESUMED.to_owned(),
                kind,
                session: None,
                tasks: Vec::new(),
                resumed: Some(from),
                jobs: Vec::new(),
                at,
            });
        }
    }

    /// Gives `task` to the workspace `id`, when launched, taking it from any other of its
    /// project. Their timelines keep it.
    fn join(&mut self, id: &WorkspaceId, task: &TaskKey) {
        let Some(project) = self.get(id).map(|workspace| workspace.project.clone()) else {
            return;
        };
        for workspace in self.by_id.values_mut() {
            if workspace.id == *id {
                if !workspace.tasks.contains(task) {
                    workspace.tasks.push(task.clone());
                }
            } else if workspace.project == project {
                workspace.tasks.retain(|held| held != task);
            }
        }
    }

    fn set_archived(&mut self, id: &WorkspaceId, archived: bool) {
        if let Some(workspace) = self.by_id.get_mut(id) {
            workspace.archived = archived;
        }
    }

    /// Only an `absorb` line does this: whether a workspace is idle is not in the journal.
    fn absorb(&mut self, id: &WorkspaceId, into: &WorkspaceId) {
        if id == into || !self.by_id.contains_key(into) {
            return;
        }
        let Some(workspace) = self.by_id.get_mut(id) else {
            return;
        };
        workspace.archived = true;
        workspace.absorbed_into = Some(into.clone());
        for task in std::mem::take(&mut workspace.tasks) {
            self.join(into, &task);
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;
    use crate::domain::TaskId;

    const RUN: &[&str] = &[
        r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-code #42","session":"s1","project":"/p"}"#,
        r#"{"event":"claim","ws":"W1","task":42,"from":"todo","to":"coding"}"#,
        r#"{"event":"state","ws":"W1","task":42,"from":"coding","to":"to-test"}"#,
    ];
    const LAUNCH_W2: &str =
        r#"{"event":"launch","ws":"W2","kind":"Request","command":"","project":"/p"}"#;
    const MOVE: &str = r#"{"event":"move","task":42,"from":"W1","to":"W2"}"#;
    const ABSORB: &str = r#"{"event":"absorb","ws":"W1","into":"W2"}"#;

    fn fold(lines: &[&str]) -> Workspaces {
        Workspaces::fold(&lines.join("\n"))
    }

    fn id(ws: &str) -> WorkspaceId {
        WorkspaceId(ws.to_owned())
    }

    fn key(number: u32) -> TaskKey {
        TaskKey::Number(TaskId(number))
    }

    fn workspace<'a>(folded: &'a Workspaces, ws: &str) -> anyhow::Result<&'a Workspace> {
        folded.get(&id(ws)).with_context(|| format!("no {ws}"))
    }

    fn holder(folded: &Workspaces) -> Option<&WorkspaceId> {
        folded.holder(Path::new("/p"), &key(42))
    }

    #[test]
    fn one_command_run_extends_one_entry() -> anyhow::Result<()> {
        let folded = fold(RUN);
        let w1 = workspace(&folded, "W1")?;
        assert_eq!(w1.tasks, [key(42)]);
        assert_eq!(w1.timeline.len(), 1);
        assert_eq!(
            w1.timeline[0].tasks,
            [TimelineTask {
                task: key(42),
                path: vec![TaskState::Todo, TaskState::Coding, TaskState::ToTest],
                created: false,
            }]
        );
        Ok(())
    }

    #[test]
    fn a_task_of_another_project_never_joins() -> anyhow::Result<()> {
        let claim = r#"{"event":"claim","ws":"W2","task":42,"project":"/other","to":"coding"}"#;
        let folded = fold(&[RUN, &[LAUNCH_W2, claim]].concat());
        assert_eq!(holder(&folded), Some(&id("W1")));
        assert_eq!(workspace(&folded, "W2")?.tasks, []);
        Ok(())
    }

    #[test]
    fn a_moved_task_leaves_its_workspace_and_the_empty_one_is_absorbed() -> anyhow::Result<()> {
        let folded = fold(&[RUN, &[LAUNCH_W2, MOVE, ABSORB]].concat());
        let w1 = workspace(&folded, "W1")?;
        assert_eq!(holder(&folded), Some(&id("W2")));
        assert_eq!(w1.tasks, []);
        assert!(w1.archived);
        assert_eq!(w1.absorbed_into, Some(id("W2")));
        assert_eq!(folded.resolve(&id("W1")), &id("W2"));
        assert_eq!(w1.timeline.len(), 1);

        let folded = fold(&[RUN, &[LAUNCH_W2, MOVE]].concat());
        let w1 = workspace(&folded, "W1")?;
        assert!(!w1.archived);
        assert_eq!(w1.absorbed_into, None);
        Ok(())
    }

    #[test]
    fn a_task_moved_out_of_any_workspace_leaves_its_own() -> anyhow::Result<()> {
        let out = r#"{"event":"move","task":42,"from":"W1"}"#;
        let folded = fold(&[RUN, &[out]].concat());
        assert_eq!(workspace(&folded, "W1")?.tasks, []);
        assert_eq!(holder(&folded), None);
        Ok(())
    }

    #[test]
    fn folding_twice_gives_the_same_workspaces() {
        let journal = [RUN, &[LAUNCH_W2, MOVE, ABSORB]].concat();
        assert_eq!(fold(&journal), fold(&journal));
    }

    #[test]
    fn a_task_joining_another_workspace_leaves_the_old_one() -> anyhow::Result<()> {
        let claim = r#"{"event":"claim","ws":"W2","task":42,"from":"to-test","to":"coding"}"#;
        let folded = fold(&[RUN, &[LAUNCH_W2, claim]].concat());
        let w1 = workspace(&folded, "W1")?;
        assert_eq!(w1.tasks, []);
        assert_eq!(workspace(&folded, "W2")?.tasks, [key(42)]);
        assert_eq!(w1.timeline[0].tasks[0].task, key(42));
        Ok(())
    }

    #[test]
    fn a_task_of_another_project_numbered_alike_stays() -> anyhow::Result<()> {
        let other = r#"{"event":"launch","ws":"W2","command":"/wa-code","project":"/other"}"#;
        let claim = r#"{"event":"claim","ws":"W2","task":42}"#;
        let folded = fold(&[RUN, &[other, claim]].concat());
        assert_eq!(workspace(&folded, "W1")?.tasks, [key(42)]);
        assert_eq!(workspace(&folded, "W2")?.tasks, [key(42)]);
        assert_eq!(holder(&folded), Some(&id("W1")));
        Ok(())
    }

    #[test]
    fn each_launch_opens_an_entry() -> anyhow::Result<()> {
        let close = r#"{"event":"launch","ws":"W1","command":"/wa-close","project":"/p"}"#;
        let state = r#"{"event":"state","ws":"W1","task":42,"to":"to-close"}"#;
        let folded = fold(&[RUN, &[close, state]].concat());
        let w1 = workspace(&folded, "W1")?;
        assert_eq!(w1.timeline.len(), 2);
        assert_eq!(w1.timeline[1].tasks[0].path, [TaskState::ToClose]);
        Ok(())
    }

    #[test]
    fn a_failed_launch_leaves_the_workspace_as_it_was() {
        let close = r#"{"event":"launch","ws":"W1","command":"/wa-close","project":"/p"}"#;
        let failed = r#"{"event":"launch-failed","ws":"W1"}"#;
        assert_eq!(fold(&[RUN, &[close, failed]].concat()), fold(RUN));
        assert_eq!(fold(&[RUN, &[failed]].concat()), fold(RUN));
    }

    #[test]
    fn events_outside_workspaces_change_nothing() {
        let outside = [
            RUN[0],
            r#"{"event":"claim","task":42,"from":"todo","to":"coding"}"#,
            r#"{"event":"claim","ws":"W9","task":42,"from":"todo","to":"coding"}"#,
            r#"{"event":"cla"#,
            "",
        ];
        assert_eq!(fold(&outside), fold(&RUN[..1]));
    }
}
