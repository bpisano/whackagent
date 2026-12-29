//! App state, the messages that change it, and the one `update` applying them.

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseEvent};

mod field;
mod import;
mod release;
mod search;

pub use field::{Field, Purpose};
pub use import::{Import, ImportMsg, ImportRow};
pub use release::ReleaseMsg;
pub use search::{Search, SearchHit, SearchMsg};

use crate::{
    actions::{self, Action, Change, Request},
    components::Edit,
    domain::{
        Backend, ChangeId, Conversations, EntryId, InboxWorkspace, JobId, Launch as SkillLaunch, Launched, Mark, NextStep,
        PendingTask, Project, ProjectTab, Reversible, Selection, Session, SessionId, SessionStatus,
        SessionTarget, Tabs, Task, TaskKey, TaskMove, TaskState, UndoId, UndoStack, Urgency, WorkspaceId,
        WorkspaceView, Workspaces,
    },
    theme::{ProjectHue, spacing},
};

/// Said when `↵` leads to no session the sync lists.
pub(crate) const NO_SESSION_KNOWN: &str = "Aucune session connue";
/// Said when `espace` would pick a workspace beside tasks.
const TASKS_ONLY: &str = "sélection : tâches seulement";
/// Said when `espace` would pick a task beside workspaces.
const WORKSPACES_ONLY: &str = "sélection : workspaces seulement";
/// Said when a key acts on one project's tasks and those picked are in several.
pub(crate) const ONE_PROJECT_ONLY: &str = "sélection : un seul projet à la fois";
/// Said when `u` finds nothing to undo.
const NOTHING_TO_UNDO: &str = "rien à annuler";
/// Said when `r` finds nothing to redo.
const NOTHING_TO_REDO: &str = "rien à refaire";

/// What fills the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The open project's board.
    Board,
    /// The legend, over the board.
    Help,
    /// The open project's details and hue, over the board.
    ProjectDetails,
    /// Where to move tasks, over the board.
    MoveTasks,
    /// The view adding a project.
    Import,
    /// A task's conversation, attached under the nav bar.
    Conversation,
}

/// Slow work in flight: board and pull request fetches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncProgress {
    /// Fetches finished.
    pub done: usize,
    /// Fetches started.
    pub total: usize,
}

/// Where the keys go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    /// The open project's board.
    #[default]
    Board,
    /// The inbox.
    Sessions,
    /// The project tabs.
    Projects,
}

/// Where the keys go in a conversation: Claude, or its `Tâches` beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConversationFocus {
    /// The conversation: every key but `shift+tab` and `ctrl+z` is Claude's.
    #[default]
    Conversation,
    /// Its workspace's tasks and timeline.
    Tasks,
}

/// A way along the tab bar, or along the hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Toward the first tab, the previous hue.
    Left,
    /// Toward the last tab, the next hue.
    Right,
}

/// What a step that only grills one draft does with its grill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoneGrill {
    /// Its conversation fills the screen.
    Opens,
    /// It starts in the background, like several at once.
    Background,
}

/// What tells one screen from another: a search ends when it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Screen {
    open: Option<PathBuf>,
    conversation: Option<SubjectKey>,
    importing: bool,
}

/// A row the cursor of a board can stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardRow {
    /// A task.
    Task(TaskKey),
    /// The header of the done tasks.
    DoneSection,
    /// The offer to set whackagent up, alone on the board of a project without a config.
    Setup,
    /// The offer to update whackagent, above the sprints.
    Update,
}

/// A row the cursor of the inbox can stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelRow {
    /// A workspace.
    Workspace(WorkspaceId),
    /// A task under its workspace, of the project at this root.
    Task(PathBuf, TaskKey),
}

/// Where the setup or the update of the open project stands, once asked here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobProgress<'a> {
    /// Its job runs, or isn't seen yet.
    Running,
    /// Its session asks the user something, or stopped on a blocker.
    Asking(&'a SessionId),
}

/// A row the cursor of a conversation's `Tâches` panel can stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TasksCursor {
    /// One of its tasks.
    Task(TaskKey),
    /// An entry of its workspace's timeline.
    Entry(EntryId),
}

/// What the conversation on screen is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject<'a> {
    /// A task of the open project, opened from the board.
    Task(&'a Task),
    /// A live session, opened from the inbox.
    Session(&'a Session),
    /// A new conversation in the open project, on no task.
    New,
    /// The setup of a project without a config, its session not known yet.
    Setup,
}

/// What a conversation was opened on, by key.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SubjectKey {
    Task(TaskKey),
    Session(SessionId),
    New,
    /// The setup of the project at this root.
    Setup(PathBuf),
}

/// The session the conversation on screen shows, or how to find it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SessionLookup {
    /// Known: opened from the inbox, resumed, or found since.
    Known(SessionId),
    /// The session running this background job, once the sync lists it.
    Job(JobId),
    /// The newest session the sync lists in `cwd` started after it was asked for at `since`:
    /// none of those `listed` then, none quiet since before.
    Started {
        cwd: PathBuf,
        since: SystemTime,
        listed: BTreeSet<SessionId>,
    },
}

/// A conversation the back stack returns to: what it showed, and where its keys were.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ConversationView {
    /// What it was opened on.
    subject: SubjectKey,
    /// Its session, or how it was being found.
    lookup: Option<SessionLookup>,
    /// Where its keys were.
    focus: ConversationFocus,
    /// The row of its panel under the cursor.
    cursor: Option<TasksCursor>,
    /// The project open while it showed: its panel acts on that one's tasks.
    open: Option<PathBuf>,
}

/// A new conversation on no task the user opened: its job is stopped once they leave it
/// without sending anything.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NewRequest {
    /// The project it runs in.
    root: PathBuf,
    /// Where that project's task states live.
    backend: Backend,
    /// Its background job, once started.
    job: Option<JobId>,
    /// Whether the user pressed Enter in it: they may have sent a message.
    sent: bool,
}

/// A background job this TUI started for a task or a setup, until the sync shows it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StartedJob {
    /// Not yet among the sync's sessions.
    Starting(JobId),
    /// Seen among the sync's sessions.
    Live(JobId),
}

impl StartedJob {
    fn id(&self) -> &JobId {
        match self {
            Self::Starting(id) | Self::Live(id) => id,
        }
    }

    /// The job after a sync running the `live` jobs: none once it was seen and is gone.
    fn after_sync(self, live: &BTreeSet<&JobId>) -> Option<Self> {
        let is_live = live.contains(self.id());
        match self {
            Self::Starting(id) if is_live => Some(Self::Live(id)),
            Self::Starting(id) => Some(Self::Starting(id)),
            Self::Live(id) => is_live.then_some(Self::Live(id)),
        }
    }
}

/// A step of the project at `root` that stops the conversation of `job` to send it a command.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Interrupting {
    root: PathBuf,
    step: NextStep,
    job: JobId,
}

/// An update this TUI asked for a project, until the sync shows it ended or idled.
#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateJob {
    /// Asked, its job not named yet.
    Asked,
    /// Named, not yet among the sync's sessions.
    Starting(JobId),
    /// Among the sync's sessions, not yet seen working.
    Live(JobId),
    /// Seen working: its session idling ends it.
    Busy(JobId),
}

impl UpdateJob {
    fn id(&self) -> Option<&JobId> {
        match self {
            Self::Asked => None,
            Self::Starting(id) | Self::Live(id) | Self::Busy(id) => Some(id),
        }
    }

    /// The update after a sync running the `live` jobs, `idle` among them: none once it was
    /// seen and is gone, or idles after working.
    fn after_sync(self, live: &BTreeSet<&JobId>, idle: &BTreeSet<&JobId>) -> Option<Self> {
        let is_live = self.id().is_some_and(|id| live.contains(id));
        let is_idle = self.id().is_some_and(|id| idle.contains(id));
        match self {
            Self::Asked => Some(Self::Asked),
            Self::Starting(id) if !is_live => Some(Self::Starting(id)),
            Self::Live(_) | Self::Busy(_) if !is_live => None,
            Self::Busy(_) if is_idle => None,
            Self::Starting(id) | Self::Live(id) if is_idle => Some(Self::Live(id)),
            Self::Starting(id) | Self::Live(id) | Self::Busy(id) => Some(Self::Busy(id)),
        }
    }
}

/// Where `m` moves tasks: the workspaces of their project the inbox lists, then none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveDialog {
    tasks: Vec<(PathBuf, TaskKey)>,
    choices: Vec<Option<WorkspaceId>>,
    at: usize,
}

impl MoveDialog {
    /// The tasks it moves, each with its project's main checkout.
    #[must_use]
    pub fn tasks(&self) -> &[(PathBuf, TaskKey)] {
        &self.tasks
    }

    /// Where they can go, none last: out of any workspace.
    #[must_use]
    pub fn choices(&self) -> &[Option<WorkspaceId>] {
        &self.choices
    }

    /// The choice under the cursor.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

/// A change asked by the user or brought by the sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Show the legend.
    ShowHelp,
    /// Back to the board.
    HideHelp,
    /// Show the open project's details and hue.
    ShowProjectDetails,
    /// Back to the board from the project's details.
    HideProjectDetails,
    /// Give the open project the next hue on that side, wrapping around.
    ShiftHue(Side),
    /// Fetch every source now.
    Refresh,
    /// The sync took the refresh and started its fetches: the progress after it is the refresh's.
    RefreshStarted,
    /// Leave the TUI.
    Quit,
    /// The projects as the sync sees them now: the cached snapshot first, then live data.
    Projects(Vec<Project>),
    /// Time passed on what the projects show: the ages are drawn again.
    Aged,
    /// Slow work in flight, none once it all landed.
    Progress(Option<SyncProgress>),
    /// News of the whackagent release newer than this TUI, or of its install.
    Release(ReleaseMsg),
    /// Open the next project on that side, wrapping around.
    SwitchTab(Side),
    /// Move the open project's tab one slot to that side.
    MoveTab(Side),
    /// Open the project at this tab index, counted from 0. None past the last tab.
    OpenTab(usize),
    /// Changes the view adding a project.
    Import(ImportMsg),
    /// Take the open project out of the tabs, its files and sessions left as they are.
    RemoveProject,
    /// Put the cursor of the open project on this row.
    Select(BoardRow),
    /// Fold or unfold the done tasks of the open project.
    ToggleDone,
    /// Show the done steps of this task's plan in the open project, or hide them.
    TogglePlan(TaskKey),
    /// Time for the next frame of the animations.
    Tick,
    /// The terminal is now this many columns wide.
    Resize(u16),
    /// Give the keys to this area. Going to the project tabs remembers the area left, for
    /// [`App::focus_below`].
    Focus(Focus),
    /// Put the panel cursor on this row.
    SelectPanel(PanelRow),
    /// The workspaces as the journal tells them now.
    Workspaces(Workspaces),
    /// Archive these workspaces, and empty the inbox's selection.
    ArchiveWorkspaces(Vec<WorkspaceId>),
    /// Add this workspace to the inbox's selection, or take it out. None while tasks are
    /// picked: a notice says so.
    ToggleWorkspaceSelection(WorkspaceId),
    /// Pick this task of the project at this root, or take it out. None while workspaces are
    /// picked: a notice says so.
    ToggleTaskSelection(PathBuf, TaskKey),
    /// Empty every pick: workspaces, and tasks of every project.
    ClearPicks,
    /// Empty the inbox's selection.
    ClearWorkspaceSelection,
    /// Give the keys to the inbox, its cursor on this workspace.
    FocusWorkspace(WorkspaceId),
    /// Go to this session: its tab, or its background job.
    OpenSession(SessionId),
    /// Go to this session, the keys on the task `key` of its panel.
    OpenSessionOn(SessionId, TaskKey),
    /// Give the keys of the conversation on screen to its tasks, or back to Claude.
    ToggleConversationFocus,
    /// Put the cursor of the conversation's tasks on this row.
    SelectTasksCursor(TasksCursor),
    /// Go to the session of a task of the open project: its tab, its resumed session, or a new
    /// one.
    Open(TaskKey),
    /// Start a new conversation in the open project, on no task, and show it.
    NewConversation,
    /// Show the conversation setting the open project up, started when none runs.
    SetUp,
    /// Opening a session failed: why, in the user's words.
    OpenFailed(String),
    /// The background job running `target` is known: `claude attach <job>` next.
    Attached {
        /// What was opened.
        target: SessionTarget,
        /// The job `claude --bg` named, or the one already running.
        job: JobId,
    },
    /// A key for the conversation.
    Input(KeyEvent),
    /// Text pasted in one go, for the conversation.
    Paste(String),
    /// The mouse, for the conversation.
    Mouse(MouseEvent),
    /// Back to the board: the user left the conversation. Its job keeps running. Forgets the
    /// views it was opened from.
    Detach,
    /// The conversation's `claude attach` ended: back to the board, unless a step stopped it to
    /// send it a command.
    AttachClosed,
    /// Back one view: the picks emptied first, else the conversation this one was opened
    /// from, else the board.
    Back,
    /// The conversation's `claude attach` failed with this exit code: its screen stays, to say
    /// why, until `ctrl+z`.
    AttachFailed(u32),
    /// Add this task of the open project to its selection, or take it out.
    ToggleSelection(TaskKey),
    /// Empty the open project's selection.
    ClearSelection,
    /// Run this action on the project at this root, open or not.
    ActIn(PathBuf, Action),
    /// Go to the session of this task of the project at this root, as [`Msg::Open`] does: its
    /// project opens with it.
    OpenIn(PathBuf, TaskKey),
    /// Open a text field above the toolbar, for the open project.
    OpenField(Purpose),
    /// Open a text field above the toolbar, for the project at this root, open or not.
    OpenFieldIn(PathBuf, Purpose),
    /// Edit the open field's text.
    EditField(Edit),
    /// Fill the open field with the sprint its text starts.
    CompleteField,
    /// Close the open field, nothing done.
    CloseField,
    /// Run what the open field asks for, unless its text is blank.
    SubmitField,
    /// Cancel these tasks, each of the project at its root: on screen at once, their board told
    /// next.
    Cancel(Vec<(PathBuf, TaskKey)>),
    /// Give these tasks, each of the project at its root, to this workspace, or to none.
    MoveTasks(Vec<(PathBuf, TaskKey)>, Option<WorkspaceId>),
    /// Ask where to move these tasks, each of the project at its root.
    ShowMoveDialog(Vec<(PathBuf, TaskKey)>),
    /// Put the cursor of the move dialog on this choice.
    PickMoveChoice(usize),
    /// Move the dialog's tasks to the choice under its cursor.
    ConfirmMove,
    /// Close the move dialog, nothing moved.
    HideMoveDialog,
    /// The journal refused the lines telling this action, shown done: why, in the user's words.
    JournalFailed(Reversible, String),
    /// Take back the last reversible action.
    Undo,
    /// Run again the last action undone.
    Redo,
    /// The board answered the change `change` for these tasks of the project at `root`, changed
    /// on screen ahead of it: why it refused, none when it agreed.
    Settled {
        /// The change it answers, no other one of the same tasks.
        change: ChangeId,
        /// The project's main checkout.
        root: PathBuf,
        /// The tasks changed.
        tasks: Vec<TaskKey>,
        /// Why the change didn't go through, in the user's words.
        failure: Option<String>,
    },
    /// Run this action on the open project.
    Act(Action),
    /// Changes the search.
    Search(SearchMsg),
    /// An action failed: why, in the user's words.
    ActionFailed(String),
    /// The next `step` of the project at `root` failed: why, part by part.
    StepFailed {
        /// The project it ran on.
        root: PathBuf,
        /// What ⇥ ran.
        step: NextStep,
        /// Why, part by part, in the user's words.
        why: Vec<String>,
    },
    /// The next `step` of the project at `root` ended, failed or not.
    StepEnded {
        /// The project it ran on.
        root: PathBuf,
        /// What ⇥ ran.
        step: NextStep,
        /// The job it started, when it started a single one.
        job: Option<JobId>,
    },
    /// The update of the project at `root` runs as `job`. None when it didn't start, or Claude
    /// didn't name its job.
    UpdateStarted {
        /// The project updated.
        root: PathBuf,
        /// The job `claude --bg` named.
        job: Option<JobId>,
    },
}

/// The sync's progress as shown: only the first sync after launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launch {
    /// Every project not yet answered once.
    Syncing(Option<SyncProgress>),
    /// Every project answered once: automatic rounds are silent.
    Synced,
}

/// The progress of a refresh the user asked for, shown until every fetch answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Refresh {
    /// Whether the sync took it: a progress end before that is an earlier round's.
    started: bool,
    progress: Option<SyncProgress>,
}

/// What the event loop does after an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flow {
    /// Draw the next frame.
    Continue,
    /// Ask the sync to fetch every source now, then draw.
    Refresh,
    /// Save [`App::tabs`], keep their projects alone up to date, then draw.
    SaveTabs,
    /// Write these workspaces as archived in the journal, then draw.
    Archive(Vec<WorkspaceId>),
    /// Write in the journal the lines telling this action, already shown, then draw.
    Journal(Reversible),
    /// Restore the terminal and exit.
    Quit,
    /// Take the user to a session away from the UI thread, then draw.
    Open(SessionTarget),
    /// Run `claude attach <job>` in the conversation, then draw.
    Attach(JobId),
    /// Fit the conversation's terminal to the window, then draw.
    Resize,
    /// Send a key to the conversation.
    Input(KeyEvent),
    /// Paste text in the conversation.
    Paste(String),
    /// Send the mouse to the conversation.
    Mouse(MouseEvent),
    /// Close the conversation's `claude attach`, never its job, then draw.
    Detach,
    /// Close the conversation's `claude attach`, then run this action away from the UI thread,
    /// then draw.
    DetachThen(Request),
    /// Run these changes away from the UI thread, those of one project in order, then draw. The
    /// journal is told first of the tasks asked back.
    Acts(Vec<Change>),
    /// Run this action away from the UI thread, then draw.
    Act(Request),
    /// Read the folders of the home away from the UI thread, told as [`ImportMsg::Listed`] then
    /// [`ImportMsg::Scanned`], then draw.
    ScanFolders,
    /// Install the release with this tag away from the UI thread, then draw.
    Install(String),
    /// Restore the terminal and start the TUI again, on the release just installed.
    Relaunch,
}

/// A reversible action sent to the boards, until they answered for each of its tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InFlight {
    action: Reversible,
    /// The action of the undo stack it runs, or takes back when `undoing`.
    entry: UndoId,
    undoing: bool,
    waiting: BTreeSet<(PathBuf, TaskKey)>,
    /// The tasks refused so far, by why.
    refused: Vec<(String, Vec<TaskKey>)>,
}

impl InFlight {
    /// The state it puts the task `key` of the project at `root` in.
    fn state_of(&self, root: &Path, key: &TaskKey) -> Option<TaskState> {
        let (tasks, canceled) = self.action.changed_tasks()?;
        tasks
            .iter()
            .find(|(changed_in, task)| changed_in == root && task.key == *key)
            .map(|(_, task)| if canceled { TaskState::Canceled } else { task.state })
    }

    /// Adds the task `key`, refused for `why`.
    fn refuse(&mut self, key: &TaskKey, why: String) {
        match self.refused.iter_mut().find(|(said, _)| *said == why) {
            Some((_, tasks)) => tasks.push(key.clone()),
            None => self.refused.push((why, vec![key.clone()])),
        }
    }

    /// The tasks refused so far, each with why: `#12 #13 : gh injoignable`.
    fn refusals(&self) -> String {
        let said = self.refused.iter().map(|(why, tasks)| {
            let refs: Vec<String> = tasks.iter().map(ToString::to_string).collect();
            format!("{} : {why}", refs.join(" "))
        });
        said.collect::<Vec<_>>().join(" · ")
    }
}

/// Everything the TUI shows, owned in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    projects: Option<Vec<Project>>,
    open: Option<PathBuf>,
    tab_order: Vec<PathBuf>,
    hues: BTreeMap<PathBuf, ProjectHue>,
    cursors: BTreeMap<PathBuf, BoardRow>,
    unfolded_done: BTreeSet<PathBuf>,
    unfolded_plans: BTreeMap<PathBuf, BTreeSet<TaskKey>>,
    selections: BTreeMap<PathBuf, Selection>,
    field: Option<Field>,
    /// The project the open field acts on, none for the open one.
    field_root: Option<PathBuf>,
    mode: Mode,
    launch: Launch,
    refresh: Option<Refresh>,
    frame: usize,
    width: u16,
    focus: Focus,
    focus_below: Focus,
    panel_cursor: Option<PanelRow>,
    picked_workspaces: BTreeSet<WorkspaceId>,
    workspaces: Workspaces,
    notice: Option<String>,
    conversation: Option<SubjectKey>,
    lookup: Option<SessionLookup>,
    conversation_focus: ConversationFocus,
    tasks_cursor: Option<TasksCursor>,
    back: Vec<ConversationView>,
    starting: Option<(SessionTarget, SubjectKey)>,
    attach_failed: Option<u32>,
    /// The step sending a command to the conversation on screen, which stops first.
    interrupting: Option<Interrupting>,
    jobs: BTreeMap<TaskKey, StartedJob>,
    new_request: Option<NewRequest>,
    left_unstarted: Vec<NewRequest>,
    dropped_jobs: BTreeSet<JobId>,
    updates: BTreeMap<PathBuf, UpdateJob>,
    /// The setups asked here by project, until its config is written: none while their job isn't
    /// named yet.
    setups: BTreeMap<PathBuf, Option<StartedJob>>,
    launched: BTreeMap<(PathBuf, TaskKey), Launched>,
    pending: BTreeMap<(PathBuf, TaskKey), PendingTask>,
    move_dialog: Option<MoveDialog>,
    /// The reversible actions sent to the boards, waiting for their answer.
    in_flight: BTreeMap<ChangeId, InFlight>,
    /// How many changes were sent to the boards.
    changes: u64,
    undo: UndoStack,
    new_release: Option<String>,
    installing: Option<usize>,
    install_failure: Option<String>,
    import: Import,
    search: Option<Search>,
    /// The queries searched since launch, oldest first, each once.
    searches: Vec<String>,
}

impl App {
    /// The board of `projects`, the first one open.
    #[must_use]
    pub fn new(projects: Vec<Project>) -> Self {
        let mut app = Self::loading();
        app.tab_order = projects
            .iter()
            .map(|project| project.root().to_path_buf())
            .collect();
        app.set_projects(projects, Instant::now());
        app
    }

    /// The board before the sync sent anything.
    #[must_use]
    pub fn loading() -> Self {
        Self {
            projects: None,
            open: None,
            tab_order: Vec::new(),
            hues: BTreeMap::new(),
            cursors: BTreeMap::new(),
            unfolded_done: BTreeSet::new(),
            unfolded_plans: BTreeMap::new(),
            selections: BTreeMap::new(),
            field: None,
            field_root: None,
            mode: Mode::Board,
            launch: Launch::Syncing(None),
            refresh: None,
            frame: 0,
            width: 0,
            focus: Focus::Board,
            focus_below: Focus::Board,
            panel_cursor: None,
            picked_workspaces: BTreeSet::new(),
            workspaces: Workspaces::default(),
            notice: None,
            conversation: None,
            lookup: None,
            conversation_focus: ConversationFocus::Conversation,
            tasks_cursor: None,
            back: Vec::new(),
            starting: None,
            attach_failed: None,
            interrupting: None,
            jobs: BTreeMap::new(),
            new_request: None,
            left_unstarted: Vec::new(),
            dropped_jobs: BTreeSet::new(),
            updates: BTreeMap::new(),
            setups: BTreeMap::new(),
            launched: BTreeMap::new(),
            pending: BTreeMap::new(),
            move_dialog: None,
            in_flight: BTreeMap::new(),
            changes: 0,
            undo: UndoStack::default(),
            new_release: None,
            installing: None,
            install_failure: None,
            import: Import::default(),
            search: None,
            searches: Vec::new(),
        }
    }

    /// The same app with the tabs as the user left them: the projects they added, the one open,
    /// and the hues picked. A hue name no hue has any more is dropped.
    #[must_use]
    pub fn with_tabs(self, tabs: Tabs) -> Self {
        let hues = tabs
            .hues
            .into_iter()
            .filter_map(|(root, name)| Some((root, ProjectHue::named(&name)?)))
            .collect();
        Self {
            tab_order: tabs.order,
            open: tabs.open,
            hues,
            ..self
        }
    }

    /// Projects, in tab order.
    #[must_use]
    pub fn projects(&self) -> &[Project] {
        self.projects.as_deref().unwrap_or_default()
    }

    /// Whether the sync has sent no project yet.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        self.projects.is_none()
    }

    /// Index of the open project, none when there is no project.
    #[must_use]
    pub fn open(&self) -> Option<usize> {
        let open = self.open.as_deref()?;
        self.projects()
            .iter()
            .position(|project| project.root() == open)
    }

    /// The task the open conversation was opened on, none for a session or no conversation.
    #[must_use]
    pub const fn conversation_task(&self) -> Option<&TaskKey> {
        match &self.conversation {
            Some(SubjectKey::Task(key)) => Some(key),
            Some(SubjectKey::Session(_) | SubjectKey::New | SubjectKey::Setup(_)) | None => None,
        }
    }

    /// The open project.
    #[must_use]
    pub fn open_project(&self) -> Option<&Project> {
        self.projects().get(self.open()?)
    }

    /// The hue of `project`: the one the user picked, else the one of its name.
    #[must_use]
    pub fn hue(&self, project: &Project) -> ProjectHue {
        self.hues
            .get(project.root())
            .copied()
            .unwrap_or_else(|| ProjectHue::for_name(project.name()))
    }

    /// The row under the cursor of the open project, none before the user moves it there.
    #[must_use]
    pub fn cursor(&self) -> Option<&BoardRow> {
        self.cursors.get(self.open.as_ref()?)
    }

    /// Whether the done tasks of the open project show, folded by default.
    #[must_use]
    pub fn is_done_unfolded(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| self.unfolded_done.contains(open))
    }

    /// The tasks of the open project showing the done steps of their plan, none when no plan
    /// is unfolded.
    #[must_use]
    pub fn unfolded_plans(&self) -> Option<&BTreeSet<TaskKey>> {
        self.unfolded_plans.get(self.open.as_ref()?)
    }

    /// Frame of the animations, one more each tick.
    #[must_use]
    pub const fn frame(&self) -> usize {
        self.frame
    }

    /// Whether something on screen moves: the first sync after launch or a refresh, a task in
    /// progress on the open board, its lock held here included, or the `?` of a session waiting.
    /// Under a conversation, only its workspace's tasks in progress or asking move; nothing does
    /// in the view adding a project.
    #[must_use]
    pub fn is_animating(&self) -> bool {
        if self.mode == Mode::Import {
            return false;
        }
        if self.mode == Mode::Conversation {
            return self.workspace_tasks().iter().any(|task| {
                task.is_in_progress() || task.pending.is_some() || task.mark == Some(Mark::Asking)
            });
        }
        matches!(self.launch, Launch::Syncing(_))
            || self.refresh.is_some()
            || self.offer_progress() == Some(JobProgress::Running)
            || self.installing.is_some()
            || self
                .open_project()
                .is_some_and(|project| project.tasks.iter().any(Task::is_in_progress))
            || self.panel_shows(Urgency::Running)
            || self.panel_thinks()
            || self.shows_a_question()
            || self.is_waiting_for_a_board()
            || self.asks_to_merge()
    }

    /// Whether the merge confirm shows: its `?` pulses.
    fn asks_to_merge(&self) -> bool {
        matches!(
            self.field.as_ref().map(Field::purpose),
            Some(Purpose::Next(_))
        )
    }

    /// Whether a task changed here waits for its board to answer: it spins.
    fn is_waiting_for_a_board(&self) -> bool {
        self.pending.values().any(|pending| !pending.settled)
    }

    /// Whether the inbox shows a workspace whose own conversation works: its dots grow.
    fn panel_thinks(&self) -> bool {
        self.shows_sessions_panel() && self.inbox().iter().any(InboxWorkspace::is_thinking)
    }

    /// Whether the inbox shows a workspace or one of its tasks in `urgency`.
    fn panel_shows(&self, urgency: Urgency) -> bool {
        self.shows_sessions_panel()
            && self.inbox().iter().any(|listed| {
                listed.urgency == urgency
                    || listed
                        .tasks
                        .iter()
                        .any(|task| Urgency::of_task(task) == Some(urgency))
            })
    }

    /// Whether a pulsing `?` shows: a workspace asking in the inbox, a task of the open
    /// board, or the setup or update row.
    fn shows_a_question(&self) -> bool {
        self.panel_shows(Urgency::Question)
            || matches!(self.offer_progress(), Some(JobProgress::Asking(_)))
            || self.open_project().is_some_and(|project| {
                project
                    .tasks
                    .iter()
                    .any(|task| task.mark == Some(Mark::Asking))
            })
    }

    /// Where the open project's update stands when it was asked here and is still offered: its
    /// row follows its session until its task shows, or its session ends or idles without one.
    #[must_use]
    pub fn update_progress(&self) -> Option<JobProgress<'_>> {
        let project = self.open_project()?;
        project.update_offer()?;
        let job = self.updates.get(project.root())?.id();
        Some(match job.and_then(|job| self.session_of(job)) {
            Some(session)
                if matches!(
                    session.status,
                    SessionStatus::Question | SessionStatus::Blocked
                ) =>
            {
                JobProgress::Asking(&session.id)
            }
            _ => JobProgress::Running,
        })
    }

    /// Where the open project's setup stands when it was asked here and its config isn't written
    /// yet. A session whose turn ended before that waits on the user, whatever it said last.
    #[must_use]
    pub fn setup_progress(&self) -> Option<JobProgress<'_>> {
        let project = self.open_project().filter(|project| project.needs_setup)?;
        let job = self.setups.get(project.root())?.as_ref();
        Some(match job.and_then(|job| self.session_of(job.id())) {
            Some(session) if session.status != SessionStatus::Running => {
                JobProgress::Asking(&session.id)
            }
            _ => JobProgress::Running,
        })
    }

    /// Where the setup or the update the open project's board offers stands, once asked here.
    #[must_use]
    pub fn offer_progress(&self) -> Option<JobProgress<'_>> {
        self.setup_progress().or_else(|| self.update_progress())
    }

    /// The session running the background job `job`, none before the sync lists it.
    fn session_of(&self, job: &JobId) -> Option<&Session> {
        self.projects()
            .iter()
            .flat_map(|project| &project.sessions)
            .find(|session| session.parent.is_none() && session.job.as_ref() == Some(job))
    }

    /// Whether the terminal is wide enough for the inbox beside the board.
    #[must_use]
    pub const fn shows_sessions_panel(&self) -> bool {
        self.width >= spacing::PANEL_MIN_SCREEN_WIDTH
    }

    /// Where the keys go: never the inbox while it is hidden.
    #[must_use]
    pub const fn focus(&self) -> Focus {
        self.shown(self.focus)
    }

    /// The area under the project tabs the keys go back to: the one they came from.
    #[must_use]
    pub const fn focus_below(&self) -> Focus {
        self.shown(self.focus_below)
    }

    const fn shown(&self, focus: Focus) -> Focus {
        match focus {
            Focus::Sessions if !self.shows_sessions_panel() => Focus::Board,
            Focus::Board | Focus::Sessions | Focus::Projects => focus,
        }
    }

    /// The row under the panel cursor, as last picked: its session may have ended since.
    #[must_use]
    pub const fn panel_cursor(&self) -> Option<&PanelRow> {
        self.panel_cursor.as_ref()
    }

    /// The workspaces picked in the inbox, empty when none is.
    #[must_use]
    pub const fn picked_workspaces(&self) -> &BTreeSet<WorkspaceId> {
        &self.picked_workspaces
    }

    /// The workspaces the inbox lists, in order. While a search has a query, the archived ones
    /// it finds follow.
    #[must_use]
    pub fn inbox(&self) -> Vec<InboxWorkspace<'_>> {
        let is_dropped = |session: &Session| self.is_dropped(session);
        let mut inbox = self.workspaces.inbox(self.projects(), is_dropped);
        if let Some(search) = self.search.as_ref().filter(|search| !search.query().is_empty()) {
            inbox.extend(
                self.workspaces
                    .archived(self.projects(), is_dropped)
                    .into_iter()
                    .filter(|listed| {
                        search.finds(&listed.title)
                            || listed.tasks.iter().any(|task| search.finds_task(task))
                    }),
            );
        }
        inbox
    }

    /// The tabs to restore at the next launch: only the user adds one or takes one out.
    #[must_use]
    pub fn tabs(&self) -> Tabs {
        Tabs {
            order: self.tab_order.clone(),
            open: self.open.clone(),
            hues: self
                .hues
                .iter()
                .map(|(root, hue)| (root.clone(), hue.name().to_owned()))
                .collect(),
            chosen: true,
        }
    }

    /// What fills the screen.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Slow work in flight during the first sync after launch or a refresh the user asked for,
    /// none during automatic ones.
    #[must_use]
    pub fn progress(&self) -> Option<SyncProgress> {
        match self.launch {
            Launch::Syncing(progress) => progress,
            Launch::Synced => self.refresh.and_then(|refresh| refresh.progress),
        }
    }

    /// Why the last session failed to open or the last action failed, until the next one is
    /// asked for.
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The tag of the whackagent release newer than this TUI, `v1.1.0`, none when it is the
    /// newest or the repo couldn't be reached.
    #[must_use]
    pub fn new_release(&self) -> Option<&str> {
        self.new_release.as_deref()
    }

    /// The step the install of the newer release runs, counted from 1, none when it doesn't.
    #[must_use]
    pub const fn install_step(&self) -> Option<usize> {
        self.installing
    }

    /// How many tasks are picked, every project counted.
    #[must_use]
    pub fn picked_tasks(&self) -> usize {
        self.selections.values().map(Selection::len).sum()
    }

    /// The picked tasks of every project, each with its project's main checkout.
    #[must_use]
    pub fn picked_task_keys(&self) -> Vec<(PathBuf, TaskKey)> {
        self.selections
            .iter()
            .flat_map(|(root, selection)| selection.tasks().map(|key| (root.clone(), key.clone())))
            .collect()
    }

    /// Whether the task `key` of the project at `root` is picked.
    #[must_use]
    pub fn is_picked(&self, root: &Path, key: &TaskKey) -> bool {
        self.selections
            .get(root)
            .is_some_and(|selection| selection.contains(key))
    }

    /// The tasks picked in the open project, none when nothing is.
    #[must_use]
    pub fn selection(&self) -> Option<&Selection> {
        self.selections.get(self.open.as_ref()?)
    }

    /// The text field open above the toolbar.
    #[must_use]
    pub const fn field(&self) -> Option<&Field> {
        self.field.as_ref()
    }

    /// The project the text field acts on: the open one, unless the inbox asked for another.
    #[must_use]
    pub fn field_project(&self) -> Option<&Project> {
        match &self.field_root {
            Some(root) => self.project_at(root),
            None => self.open_project(),
        }
    }

    /// The project at `root`, none once the sync lists it no more.
    #[must_use]
    pub fn project_at(&self, root: &Path) -> Option<&Project> {
        self.projects()
            .iter()
            .find(|project| project.root() == root)
    }

    /// The sprint the open sprint field's text starts, to complete it.
    #[must_use]
    pub fn completion(&self) -> Option<&str> {
        let field = self.field.as_ref()?;
        match field.purpose() {
            Purpose::Sprint(_) => self
                .field_project()?
                .sprint_completing(field.input().value()),
            Purpose::Release { .. } | Purpose::Next(_) => None,
        }
    }

    /// Whether the conversation on screen still waits for its job to start.
    #[must_use]
    pub fn is_starting(&self) -> bool {
        self.mode == Mode::Conversation
            && self
                .starting
                .as_ref()
                .is_some_and(|(_, subject)| Some(subject) == self.conversation.as_ref())
    }

    /// The exit code of the conversation's `claude attach`, once it failed.
    #[must_use]
    pub const fn attach_failed(&self) -> Option<u32> {
        self.attach_failed
    }

    /// The project and subject of the conversation on screen: its session once known,
    /// whatever it was opened on.
    #[must_use]
    pub fn conversation(&self) -> Option<(&Project, Subject<'_>)> {
        if let Some((project, session)) = self.conversation_session() {
            return Some((project, Subject::Session(session)));
        }
        match self.conversation.as_ref()? {
            SubjectKey::Task(key) => Some((self.open_project()?, Subject::Task(self.task(key)?))),
            SubjectKey::Session(_) => None,
            SubjectKey::New => Some((self.open_project()?, Subject::New)),
            SubjectKey::Setup(root) => Some((self.project_at(root)?, Subject::Setup)),
        }
    }

    /// The project and session of the conversation on screen, none before it is known.
    #[must_use]
    pub fn conversation_session(&self) -> Option<(&Project, &Session)> {
        let Some(SessionLookup::Known(id)) = &self.lookup else {
            return None;
        };
        self.projects().iter().find_map(|project| {
            project
                .sessions
                .iter()
                .find(|session| session.id == *id)
                .map(|session| (project, session))
        })
    }

    /// The workspace of the conversation on screen: the one its session runs in, else the one
    /// holding the task it was opened on. None for a conversation of no workspace.
    #[must_use]
    pub fn workspace_view(&self) -> Option<WorkspaceView<'_>> {
        if self.mode != Mode::Conversation {
            return None;
        }
        let of_session = match &self.lookup {
            Some(SessionLookup::Job(job)) => self
                .workspaces
                .workspace_of_job(job)
                .map(|id| self.workspaces.resolve(id)),
            _ => self
                .conversation_session()
                .and_then(|(_, session)| self.workspaces.of_session(session)),
        };
        let id = of_session.or_else(|| match &self.conversation {
            Some(SubjectKey::Task(key)) => {
                self.workspaces.holder(self.open_project()?.root(), key)
            }
            _ => None,
        })?;
        self.workspaces.view(id, self.projects())
    }

    /// The tasks of the panel on screen: its workspace's, none outside a workspace.
    #[must_use]
    pub fn workspace_tasks(&self) -> Vec<&Task> {
        self.workspace_view().map_or_default(|view| view.tasks)
    }

    /// Whether the panel of the conversation on screen lists something: its workspace's tasks
    /// and timeline.
    #[must_use]
    pub fn shows_tasks_panel(&self) -> bool {
        self.workspace_view()
            .is_some_and(|view| !view.tasks.is_empty() || !view.entries.is_empty())
    }

    /// Where the keys go in the conversation on screen: never its panel while it is empty.
    #[must_use]
    pub fn conversation_focus(&self) -> ConversationFocus {
        if self.shows_tasks_panel() {
            self.conversation_focus
        } else {
            ConversationFocus::Conversation
        }
    }

    /// The row of the panel under the cursor, none before it took the keys: a task gone from
    /// the workspace, or past the last entry when the timeline shrank.
    #[must_use]
    pub const fn tasks_cursor(&self) -> Option<&TasksCursor> {
        self.tasks_cursor.as_ref()
    }

    /// Where ↵ on the task `key` of the open project leads, as the last sync resolved it. A job
    /// this TUI attached for it wins over resuming or starting one: the sync may not know it yet.
    #[must_use]
    pub fn target(&self, key: &TaskKey) -> Option<SessionTarget> {
        let resolved = self.task(key)?.target.clone();
        match (resolved, self.jobs.get(key)) {
            (Some(live @ (SessionTarget::Focus { .. } | SessionTarget::Attach { .. })), _) => {
                Some(live)
            }
            (_, Some(job)) => Some(SessionTarget::Attach {
                job: job.id().clone(),
            }),
            (resolved, None) => resolved,
        }
    }

    /// The live session `id`, or for an agent the session running it: where going to it leads.
    fn owning_session(&self, id: &SessionId) -> Option<&Session> {
        let find = |id: &SessionId| {
            self.projects()
                .iter()
                .flat_map(|project| &project.sessions)
                .find(|session| session.id == *id)
        };
        let session = find(id)?;
        Some(session.parent.as_ref().and_then(find).unwrap_or(session))
    }

    fn task(&self, key: &TaskKey) -> Option<&Task> {
        self.open_project()?
            .tasks
            .iter()
            .find(|task| task.key == *key)
    }

    /// Takes the sync's `projects` at `now`, those with a tab: a task still waiting for its launch to show keeps
    /// showing in progress. [`Flow::Archive`] when a dropped request's workspace leaves.
    fn set_projects(&mut self, mut projects: Vec<Project>, now: Instant) -> Flow {
        // A project taken out, or not read again yet, says nothing of the jobs started in it.
        let told: BTreeSet<PathBuf> = projects
            .iter()
            .map(|project| project.root().to_path_buf())
            .filter(|root| self.is_added(root))
            .collect();
        projects.extend(self.projects.take().unwrap_or_default());
        projects = self.in_tabs(projects);
        self.selections.retain(|root, selection| {
            let Some(project) = projects.iter().find(|project| project.root() == root) else {
                return false;
            };
            selection.retain(|key| {
                project
                    .tasks
                    .iter()
                    .any(|task| &task.key == key && task.state.is_live())
            });
            !selection.is_empty()
        });
        self.forget_refusal_without_picks();
        let live: BTreeSet<&JobId> = projects
            .iter()
            .flat_map(|project| &project.sessions)
            .filter_map(|session| session.job.as_ref())
            .collect();
        self.jobs = std::mem::take(&mut self.jobs)
            .into_iter()
            .filter_map(|(key, job)| job.after_sync(&live).map(|job| (key, job)))
            .collect();
        let idle: BTreeSet<&JobId> = projects
            .iter()
            .flat_map(|project| &project.sessions)
            .filter(|session| session.status == SessionStatus::Idle)
            .filter_map(|session| session.job.as_ref())
            .collect();
        self.updates = std::mem::take(&mut self.updates)
            .into_iter()
            .filter_map(|(root, job)| {
                if !told.contains(&root) {
                    return Some((root, job));
                }
                job.after_sync(&live, &idle).map(|job| (root, job))
            })
            .collect();
        let waits_for_its_config = |root: &Path| {
            let project = projects.iter().find(|project| project.root() == root);
            project.is_some_and(|project| project.needs_setup)
        };
        self.setups = std::mem::take(&mut self.setups)
            .into_iter()
            .filter(|(root, _)| !told.contains(root) || waits_for_its_config(root))
            .filter_map(|(root, job)| match job {
                Some(job) if told.contains(&root) => job.after_sync(&live).map(|job| (root, Some(job))),
                job => Some((root, job)),
            })
            .collect();
        self.launched.retain(|(root, key), launched| {
            let Some(task) = projects
                .iter_mut()
                .filter(|project| project.root() == root)
                .flat_map(|project| project.tasks.iter_mut())
                .find(|task| task.key == *key)
            else {
                return false;
            };
            if launched.is_confirmed_by(task) || launched.has_expired(now) {
                return false;
            }
            launched.real = task.clone();
            *task = launched.shown();
            true
        });
        self.keep_pending(&mut projects, now);
        self.projects = Some(projects);
        self.bind_session();
        if self.open_project().is_none() {
            self.open = self
                .projects()
                .first()
                .map(|project| project.root().to_path_buf());
        }
        self.archive_dropped()
    }

    /// One project for each tab, in their order: the first of `known` with its root, else an
    /// empty one until the sync reads it.
    fn in_tabs(&self, mut known: Vec<Project>) -> Vec<Project> {
        let project_of = |root: &PathBuf| {
            known
                .iter()
                .position(|project| project.root() == root)
                .map_or_else(|| Project::new(root), |index| known.remove(index))
        };
        self.tab_order.iter().map(project_of).collect()
    }

    /// Takes the open project out of the tabs, kept for `u`.
    fn remove_project(&mut self) -> Flow {
        let (Some(at), Some(root)) = (self.open(), self.open.clone()) else {
            return Flow::Continue;
        };
        self.notice = None;
        self.run(Reversible::RemoveProject(ProjectTab { root, at }))
    }

    /// Takes the tab of the project at `root` out. The next one opens in its place, the last
    /// one when it was the last; without any left, the keys go to the board.
    fn take_out_tab(&mut self, root: &Path) {
        let at = self.open().unwrap_or_default();
        self.tab_order.retain(|tab| tab != root);
        self.selections.remove(root);
        if let Some(projects) = &mut self.projects {
            projects.retain(|project| project.root() != root);
        }
        if self.open_project().is_none() {
            let next = self.projects().get(at).or_else(|| self.projects().last());
            self.open = next.map(|project| project.root().to_path_buf());
        }
        if self.open.is_none() {
            self.move_focus(Focus::Board);
        }
    }

    /// Gives the project of `tab` its tab, unless it has one, and opens it. A conversation on
    /// screen keeps its project.
    fn put_in_tab(&mut self, tab: &ProjectTab) {
        if !self.tab_order.contains(&tab.root) {
            let at = tab.at.min(self.tab_order.len());
            self.tab_order.insert(at, tab.root.clone());
            let known = self.projects.take().unwrap_or_default();
            self.projects = Some(self.in_tabs(known));
        }
        if self.mode != Mode::Conversation {
            self.open = Some(tab.root.clone());
        }
    }

    /// Archives the workspaces of the new requests left without a message once the journal
    /// names their job: they leave the inbox for good, restarts included. [`Flow::Archive`]
    /// when one left.
    fn archive_dropped(&mut self) -> Flow {
        let ids: Vec<WorkspaceId> = self
            .dropped_jobs
            .iter()
            .filter_map(|job| self.workspaces.workspace_of_job(job))
            .filter(|id| self.workspaces.get(id).is_some_and(|found| !found.archived))
            .cloned()
            .collect();
        if ids.is_empty() {
            return Flow::Continue;
        }
        self.workspaces
            .ahead(Reversible::Archive(ids.clone()).journal());
        Flow::Archive(ids)
    }

    /// Shows in `projects`, fresh from the sync at `now`, the tasks changed here its boards
    /// haven't confirmed yet: a task put back that a board lists no more included.
    fn keep_pending(&mut self, projects: &mut [Project], now: Instant) {
        self.pending.retain(|(root, key), pending| {
            let Some(project) = projects.iter_mut().find(|project| project.root() == root) else {
                return false;
            };
            let synced = project.tasks.iter().position(|task| task.key == *key);
            if pending.is_confirmed_by(synced.map(|index| &project.tasks[index]))
                || pending.has_expired(now)
            {
                return false;
            }
            pending.listed = synced.is_some();
            match synced {
                Some(index) => {
                    pending.real = project.tasks[index].clone();
                    project.tasks[index] = pending.shown();
                }
                None if pending.state.is_live() => project.tasks.push(pending.shown()),
                None => {}
            }
            true
        });
    }

    /// Gives the open project the next hue on `side`, saved with the tabs.
    fn shift_hue(&mut self, side: Side) -> Flow {
        let Some(project) = self.open_project() else {
            return Flow::Continue;
        };
        let steps = match side {
            Side::Left => -1,
            Side::Right => 1,
        };
        let (root, hue) = (
            project.root().to_path_buf(),
            self.hue(project).shifted(steps),
        );
        self.hues.insert(root, hue);
        Flow::SaveTabs
    }

    fn switch_tab(&mut self, side: Side) {
        let Some(open) = self.open() else { return };
        let count = self.projects().len();
        let next = match side {
            Side::Left => (open + count - 1) % count,
            Side::Right => (open + 1) % count,
        };
        self.open = self
            .projects()
            .get(next)
            .map(|project| project.root().to_path_buf());
    }

    fn move_tab(&mut self, side: Side) {
        let Some(open) = self.open() else { return };
        let target = match side {
            Side::Left => open.checked_sub(1),
            Side::Right => Some(open + 1),
        };
        let Some(projects) = self.projects.as_mut() else {
            return;
        };
        let Some(target) = target.filter(|&target| target < projects.len()) else {
            return;
        };
        projects.swap(open, target);
        self.tab_order.swap(open, target);
    }

    fn select(&mut self, row: BoardRow) {
        if let Some(open) = self.open.clone() {
            self.cursors.insert(open, row);
        }
    }

    /// Gives the keys to the inbox, its cursor on `id`.
    fn focus_workspace(&mut self, id: WorkspaceId) {
        self.move_focus(Focus::Sessions);
        self.panel_cursor = Some(PanelRow::Workspace(id));
    }

    fn move_focus(&mut self, focus: Focus) {
        let left = self.focus();
        if focus == Focus::Projects && left != Focus::Projects {
            self.focus_below = left;
        }
        self.focus = self.shown(focus);
        self.leave_panel();
    }

    /// Empties the inbox's selection once the keys left it.
    fn leave_panel(&mut self) {
        if self.focus() != Focus::Sessions && !self.picked_workspaces.is_empty() {
            self.clear_workspaces();
        }
    }

    /// Takes out every workspace picked.
    fn clear_workspaces(&mut self) {
        self.picked_workspaces.clear();
        self.forget_pick_refusal();
    }

    /// [`Self::forget_pick_refusal`] once the sync took the last pick out.
    fn forget_refusal_without_picks(&mut self) {
        if self.selections.is_empty() && self.picked_workspaces.is_empty() {
            self.forget_pick_refusal();
        }
    }

    /// Drops the notice refusing a pick, once another one went through or none is left: it hides
    /// how many are picked. Any other notice stays.
    fn forget_pick_refusal(&mut self) {
        let refusals = [TASKS_ONLY, WORKSPACES_ONLY, ONE_PROJECT_ONLY];
        self.notice
            .take_if(|notice| refusals.contains(&notice.as_str()));
    }

    /// Takes the journal's `workspaces`: one archived since leaves the inbox's selection, a
    /// dropped request's leaves the inbox.
    fn set_workspaces(&mut self, workspaces: Workspaces) -> Flow {
        self.picked_workspaces
            .retain(|id| workspaces.get(id).is_some_and(|found| !found.archived));
        self.forget_refusal_without_picks();
        self.workspaces = workspaces;
        self.archive_dropped()
    }

    /// Archives the workspaces `ids` not archived yet on screen at once, the journal written
    /// next, kept for `u`, and empties the inbox's selection.
    fn archive_workspaces(&mut self, ids: Vec<WorkspaceId>) -> Flow {
        self.clear_workspaces();
        let ids: Vec<WorkspaceId> = ids
            .into_iter()
            .filter(|id| self.workspaces.get(id).is_some_and(|found| !found.archived))
            .collect();
        if ids.is_empty() {
            return Flow::Continue;
        }
        self.run(Reversible::Archive(ids))
    }

    /// Gives `tasks`, each of the project at its root, to the workspace `to`, or to none, on
    /// screen at once, the journal written next, kept for `u`, and empties the picks.
    fn move_tasks(&mut self, tasks: &[(PathBuf, TaskKey)], to: Option<&WorkspaceId>) -> Flow {
        self.selections.clear();
        self.forget_pick_refusal();
        let moves: Vec<TaskMove> = tasks
            .iter()
            .map(|(root, task)| TaskMove {
                task: task.clone(),
                from: self.workspaces.holder(root, task).cloned(),
                to: to.cloned(),
            })
            .filter(|moved| moved.from != moved.to)
            .collect();
        if moves.is_empty() {
            return Flow::Continue;
        }
        self.run(Reversible::Move(moves))
    }

    /// Opens the dialog asking where to move `tasks`: the workspaces of their project not
    /// archived, then none. Tasks of several projects share no workspace: a notice says so.
    fn show_move_dialog(&mut self, tasks: Vec<(PathBuf, TaskKey)>) {
        let Some((root, _)) = tasks.first() else {
            return;
        };
        if tasks.iter().any(|(other, _)| other != root) {
            self.notice = Some(ONE_PROJECT_ONLY.to_owned());
            return;
        }
        let choices = self
            .inbox()
            .into_iter()
            .filter(|listed| listed.project.root() == root && !listed.workspace.archived)
            .map(|listed| Some(listed.workspace.id.clone()))
            .chain([None])
            .collect();
        self.move_dialog = Some(MoveDialog {
            tasks,
            choices,
            at: 0,
        });
        self.mode = Mode::MoveTasks;
    }

    /// Moves the dialog's tasks to the choice under its cursor, and closes it.
    fn confirm_move(&mut self) -> Flow {
        self.mode = Mode::Board;
        let Some(dialog) = self.move_dialog.take() else {
            return Flow::Continue;
        };
        let Some(to) = dialog.choices.get(dialog.at).cloned() else {
            return Flow::Continue;
        };
        self.move_tasks(&dialog.tasks, to.as_ref())
    }

    /// The dialog `m` opened, while it shows.
    #[must_use]
    pub const fn move_dialog(&self) -> Option<&MoveDialog> {
        self.move_dialog.as_ref()
    }

    /// The workspaces as the journal tells them, with what the TUI did ahead of it.
    #[must_use]
    pub const fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    /// The journal refused `action`, shown done: back as it was, off the undo stack, why said.
    fn journal_failed(&mut self, action: &Reversible, why: String) {
        self.workspaces.ahead(action.inverse().journal());
        self.undo.failed(action);
        self.notice = Some(why);
    }

    /// Picks the workspace `id` or takes it out, unless tasks are picked: the first pick sets
    /// what the others can be.
    fn toggle_workspace_selection(&mut self, id: WorkspaceId) {
        if !self.selections.is_empty() {
            self.notice = Some(TASKS_ONLY.to_owned());
            return;
        }
        if !self.picked_workspaces.remove(&id) {
            self.picked_workspaces.insert(id);
        }
        self.forget_pick_refusal();
    }

    fn toggle_done(&mut self) {
        let Some(open) = self.open.clone() else {
            return;
        };
        if !self.unfolded_done.remove(&open) {
            self.unfolded_done.insert(open);
        }
    }

    fn toggle_plan(&mut self, task: TaskKey) {
        let Some(open) = self.open.clone() else {
            return;
        };
        let unfolded = self.unfolded_plans.entry(open.clone()).or_default();
        if !unfolded.remove(&task) {
            unfolded.insert(task);
        }
        if unfolded.is_empty() {
            self.unfolded_plans.remove(&open);
        }
    }

    /// Shows the conversation of `subject` when `target` opens inside the TUI, bound to the
    /// session it opens. One opened from a conversation goes back to it.
    fn enter_conversation(&mut self, target: &SessionTarget, subject: SubjectKey) {
        if !target.takes_terminal() {
            return;
        }
        match self.conversation.clone() {
            Some(shown) if self.mode == Mode::Conversation => {
                self.back.push(ConversationView {
                    subject: shown,
                    lookup: self.lookup.clone(),
                    focus: self.conversation_focus(),
                    cursor: self.tasks_cursor.clone(),
                    open: self.open.clone(),
                });
            }
            _ => self.back.clear(),
        }
        self.show_conversation(target, subject);
    }

    /// [`Self::enter_conversation`] on a task of the project at `root`, which opens with it: the
    /// conversation of a task reads the open project.
    fn enter_conversation_in(
        &mut self,
        root: PathBuf,
        target: &SessionTarget,
        subject: SubjectKey,
    ) {
        self.enter_conversation(target, subject);
        self.open = Some(root);
    }

    /// Opens the conversation of the task `key` of the project at `root`, as ↵ on its board
    /// does. The open project stays when nothing opens.
    fn open_task_in(&mut self, root: PathBuf, key: TaskKey) -> Flow {
        let open = self.open.replace(root);
        let flow = self.open_task(key);
        if self.mode != Mode::Conversation {
            self.open = open;
        }
        flow
    }

    /// Whether the conversation on screen is the one `target` leads to, still running.
    #[must_use]
    pub fn shows(&self, target: &SessionTarget) -> bool {
        if self.mode != Mode::Conversation || self.attach_failed.is_some() {
            return false;
        }
        let shown = self.conversation_session().map(|(_, session)| session);
        match (target, &self.lookup) {
            (SessionTarget::Attach { job }, Some(SessionLookup::Job(shown))) => job == shown,
            (SessionTarget::Attach { job }, _) => {
                shown.is_some_and(|session| session.job_id() == *job)
            }
            (SessionTarget::Resume { session, .. }, Some(SessionLookup::Known(shown))) => {
                session == shown
            }
            _ => false,
        }
    }

    /// Shows the conversation of `subject` `target` opens inside the TUI.
    fn show_conversation(&mut self, target: &SessionTarget, subject: SubjectKey) {
        if let Some(request) = self.new_request.take_if(|request| request.job.is_none()) {
            self.left_unstarted.push(request);
        }
        self.mode = Mode::Conversation;
        self.lookup = self.session_lookup(target, &subject);
        self.bind_session();
        self.starting = Some((target.clone(), subject.clone()));
        self.conversation = Some(subject);
        self.conversation_focus = ConversationFocus::Conversation;
        self.tasks_cursor = None;
        self.attach_failed = None;
    }

    /// How to find the session `target` opens for `subject`: a new one is the newest in its
    /// folder from now on.
    fn session_lookup(
        &self,
        target: &SessionTarget,
        subject: &SubjectKey,
    ) -> Option<SessionLookup> {
        if let SubjectKey::Session(id) = subject {
            return Some(SessionLookup::Known(id.clone()));
        }
        match target {
            SessionTarget::Resume { session, .. } => Some(SessionLookup::Known(session.clone())),
            SessionTarget::Attach { job } => Some(SessionLookup::Job(job.clone())),
            SessionTarget::Start { cwd, .. } => Some(SessionLookup::Started {
                cwd: cwd.clone(),
                since: SystemTime::now(),
                listed: self
                    .projects()
                    .iter()
                    .flat_map(|project| &project.sessions)
                    .map(|session| session.id.clone())
                    .collect(),
            }),
            SessionTarget::Focus { .. } | SessionTarget::Unknown => None,
        }
    }

    /// Binds the conversation on screen to its session once the sync lists it.
    fn bind_session(&mut self) {
        let sessions = || {
            self.projects()
                .iter()
                .flat_map(|project| &project.sessions)
                .filter(|session| session.parent.is_none())
        };
        let found = match &self.lookup {
            None | Some(SessionLookup::Known(_)) => return,
            Some(SessionLookup::Job(job)) => {
                sessions().find(|session| session.job.as_ref() == Some(job))
            }
            Some(SessionLookup::Started { cwd, since, listed }) => sessions()
                .filter(|session| {
                    session.cwd == *cwd
                        && !listed.contains(&session.id)
                        && session.last_active.is_none_or(|at| at >= *since)
                })
                .max_by_key(|session| session.last_active),
        };
        if let Some(session) = found {
            self.lookup = Some(SessionLookup::Known(session.id.clone()));
        }
    }

    /// Opens the conversation of the session `id`, or of the session running it for an agent.
    fn open_session(&mut self, id: &SessionId) -> Flow {
        self.notice = None;
        let Some(owner) = self.owning_session(id) else {
            return Flow::Continue;
        };
        let (target, owner) = (owner.target(), owner.id.clone());
        self.enter_conversation(&target, SubjectKey::Session(owner));
        Flow::Open(target)
    }

    /// Opens the conversation of the session `id`, the keys on the task `key` of its panel once
    /// it lists it.
    fn open_session_on(&mut self, id: &SessionId, key: TaskKey) -> Flow {
        let flow = self.open_session(id);
        let listed = self.workspace_tasks().iter().any(|task| task.key == key);
        if self.mode == Mode::Conversation && listed {
            self.toggle_conversation_focus();
            self.tasks_cursor = Some(TasksCursor::Task(key));
        }
        flow
    }

    /// Goes back one view: the open project's picks emptied first, else the conversation on
    /// screen left for the one it was opened from, its keys and cursor as they were, else for
    /// the board. A new request left unsent goes to the board, its job stopped.
    fn go_back(&mut self) -> Flow {
        if self.selection().is_some() {
            self.clear_selection();
            return Flow::Continue;
        }
        let unsent = self.conversation == Some(SubjectKey::New)
            && self
                .new_request
                .as_ref()
                .is_some_and(|request| request.job.is_some() && !request.sent);
        let previous = self.back.pop().filter(|_| !unsent);
        let Some((target, view)) = previous.and_then(|view| Some((self.reopened(&view)?, view)))
        else {
            return self.detach();
        };
        let subject = match &view.lookup {
            Some(SessionLookup::Known(id)) => SubjectKey::Session(id.clone()),
            _ => view.subject.clone(),
        };
        self.show_conversation(&target, subject);
        self.conversation_focus = view.focus;
        self.tasks_cursor = view.cursor;
        if view.focus == ConversationFocus::Tasks {
            self.open = view.open;
        }
        Flow::Open(target)
    }

    /// Where reopening `view` leads: its session once known, else the task it was
    /// opened on. None when neither opens inside the TUI.
    fn reopened(&self, view: &ConversationView) -> Option<SessionTarget> {
        let target = match (&view.lookup, &view.subject) {
            (Some(SessionLookup::Known(id)), _) | (_, SubjectKey::Session(id)) => {
                self.owning_session(id)?.target()
            }
            (_, SubjectKey::Task(key)) => self.target(key)?,
            (_, SubjectKey::Setup(root)) => SessionTarget::Attach {
                job: self.setups.get(root)?.as_ref()?.id().clone(),
            },
            (_, SubjectKey::New) => return None,
        };
        target.takes_terminal().then_some(target)
    }

    /// Opens the conversation of task `key`. No session known → a notice with the way out.
    fn open_task(&mut self, key: TaskKey) -> Flow {
        self.notice = None;
        match self.target(&key) {
            Some(SessionTarget::Unknown) => self.notice = Some(no_session_known(&key)),
            Some(target) => {
                self.enter_conversation(&target, SubjectKey::Task(key));
                return Flow::Open(target);
            }
            None => {}
        }
        Flow::Continue
    }

    /// Starts a conversation on no task in the open project's main checkout, and shows it.
    fn new_conversation(&mut self) -> Flow {
        self.notice = None;
        let Some(project) = self.open_project() else {
            return Flow::Continue;
        };
        let (root, backend) = (project.root().to_path_buf(), project.backend);
        let target = SessionTarget::Start {
            cwd: root.clone(),
            prompt: None,
        };
        self.enter_conversation(&target, SubjectKey::New);
        self.new_request = Some(NewRequest {
            root,
            backend,
            job: None,
            sent: false,
        });
        Flow::Open(target)
    }

    /// Shows the conversation setting the open project up: the one running when there is one,
    /// else a new one. Leaving it never stops it.
    fn set_up(&mut self) -> Flow {
        let Some(root) = self
            .open_project()
            .filter(|project| project.needs_setup)
            .map(|project| project.root().to_path_buf())
        else {
            return Flow::Continue;
        };
        self.notice = None;
        let asked = self.setups.entry(root.clone());
        let (target, is_starting) = match asked {
            Entry::Occupied(asked) => match asked.get() {
                Some(job) => (SessionTarget::Attach { job: job.id().clone() }, false),
                None => (setup_target(&root), true),
            },
            Entry::Vacant(asked) => {
                asked.insert(None);
                (setup_target(&root), false)
            }
        };
        self.enter_conversation(&target, SubjectKey::Setup(root));
        if is_starting {
            // Its job was asked for already: it attaches once named.
            return Flow::Continue;
        }
        Flow::Open(target)
    }

    /// Whether `session` is a new request the user left without sending anything: its job was
    /// stopped, its workspace isn't listed.
    #[must_use]
    pub fn is_dropped(&self, session: &Session) -> bool {
        self.dropped_jobs.contains(&session.job_id())
    }

    /// The jobs whose session, or one of its agents, works or waits on the user: the workspaces
    /// tell a session opened in a terminal tab by its job too.
    #[must_use]
    pub fn busy_jobs(&self) -> BTreeSet<JobId> {
        let sessions = || self.projects().iter().flat_map(|project| &project.sessions);
        let busy: BTreeSet<&SessionId> = sessions()
            .filter(|session| session.status != SessionStatus::Idle)
            .map(|session| session.parent.as_ref().unwrap_or(&session.id))
            .collect();
        sessions()
            .filter(|session| busy.contains(&session.id))
            .map(Session::job_id)
            .collect()
    }

    /// The conversations as the last sync saw them.
    #[must_use]
    pub fn conversations(&self) -> Conversations {
        Conversations {
            sessions: self
                .projects()
                .iter()
                .flat_map(|project| &project.sessions)
                .cloned()
                .collect(),
            busy: self.busy_jobs(),
        }
    }

    /// Notes that the user pressed `key` in the conversation on screen.
    fn pressed(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Enter
            && self.conversation == Some(SubjectKey::New)
            && let Some(request) = &mut self.new_request
        {
            request.sent = true;
        }
    }

    /// The `claude attach` on screen ended: its conversation leaves the screen, unless a step
    /// stopped it to send it a command. It then shows as starting until the step ended.
    fn attach_closed(&mut self) -> Flow {
        let target = self.interrupting.as_ref().map(|by| SessionTarget::Attach {
            job: by.job.clone(),
        });
        match (target, &self.conversation) {
            (Some(target), Some(subject)) if self.shows(&target) => {
                self.starting = Some((target, subject.clone()));
                Flow::Detach
            }
            _ => self.detach(),
        }
    }

    /// Shows again the conversation `step` stopped in the project at `root`, running as `job`
    /// from now on, else as before.
    fn step_ended(&mut self, root: &Path, step: &NextStep, job: Option<JobId>) -> Flow {
        let Some(by) = self
            .interrupting
            .take_if(|by| by.root == root && by.step == *step)
        else {
            return Flow::Continue;
        };
        let target = SessionTarget::Attach {
            job: by.job.clone(),
        };
        self.attached(&target, job.unwrap_or(by.job))
    }

    /// The conversation on screen, when `step` of the project at `root` sends it a command.
    fn interrupted_by(&self, root: &Path, step: &NextStep) -> Option<Interrupting> {
        let seen = self.conversations();
        step.launches()
            .iter()
            .filter_map(|launch| {
                self.workspaces
                    .idle_conversation(root, launch.tasks(), &seen)
            })
            .map(|(_, session)| session.job_id())
            .find(|job| self.shows(&SessionTarget::Attach { job: job.clone() }))
            .map(|job| Interrupting {
                root: root.to_path_buf(),
                step: step.clone(),
                job,
            })
    }

    /// Leaves the conversation on screen: a new request whose job runs and the user sent nothing
    /// in also has its job stopped. One left before its job started is stopped once it does.
    fn detach(&mut self) -> Flow {
        let new = self.conversation == Some(SubjectKey::New);
        self.leave_conversation();
        let request = self
            .new_request
            .take_if(|request| new && request.job.is_some());
        request
            .and_then(|request| self.drop_unsent(request))
            .map_or(Flow::Detach, Flow::DetachThen)
    }

    /// The action stopping the job of `request` when the user sent nothing in it, its workspace
    /// dropped from the inbox.
    fn drop_unsent(&mut self, request: NewRequest) -> Option<Request> {
        let job = request.job.filter(|_| !request.sent)?;
        self.dropped_jobs.insert(job.clone());
        Some(Request {
            root: request.root,
            backend: request.backend,
            action: Action::Stop(job),
        })
    }

    /// Remembers `job` for the task or new request `target` was opened on, and attaches it
    /// while its conversation is still on screen: it then binds to `job`'s session, not
    /// the newest in its folder. A new request already left has `job` stopped.
    fn attached(&mut self, target: &SessionTarget, job: JobId) -> Flow {
        if let SessionTarget::Start { cwd, .. } = target
            && *target == setup_target(cwd)
        {
            let started = StartedJob::Starting(job.clone());
            self.setups.insert(cwd.clone(), Some(started));
        }
        let shown = self.is_starting();
        let Some((_, subject)) = self.starting.take_if(|(started, _)| started == target) else {
            return self.stop_left_unstarted(target, job);
        };
        match subject {
            SubjectKey::Task(key) => {
                self.jobs.insert(key, StartedJob::Starting(job.clone()));
            }
            SubjectKey::New => {
                let request = self.new_request.take().map(|request| NewRequest {
                    job: Some(job.clone()),
                    ..request
                });
                if !shown {
                    return request
                        .and_then(|request| self.drop_unsent(request))
                        .map_or(Flow::Continue, Flow::Act);
                }
                self.new_request = request;
            }
            SubjectKey::Session(_) | SubjectKey::Setup(_) => {}
        }
        if shown {
            if matches!(self.lookup, Some(SessionLookup::Started { .. })) {
                self.lookup = Some(SessionLookup::Job(job.clone()));
                self.bind_session();
            }
            Flow::Attach(job)
        } else {
            Flow::Continue
        }
    }

    /// Stops `job` when it belongs to a new request in `target`'s folder left before its job
    /// started, another one opened since.
    fn stop_left_unstarted(&mut self, target: &SessionTarget, job: JobId) -> Flow {
        let SessionTarget::Start { cwd, prompt: None } = target else {
            return Flow::Continue;
        };
        let Some(index) = self
            .left_unstarted
            .iter()
            .position(|request| request.root == *cwd)
        else {
            return Flow::Continue;
        };
        let request = NewRequest {
            job: Some(job),
            ..self.left_unstarted.remove(index)
        };
        self.drop_unsent(request).map_or(Flow::Continue, Flow::Act)
    }

    /// Gives the keys of the conversation on screen to its panel while it shows something, the
    /// cursor on its first row and its project open for the board's keys, else to Claude. Picks
    /// left on the board outside the panel are dropped: the panel neither shows nor runs them.
    fn toggle_conversation_focus(&mut self) {
        if self.conversation_focus() == ConversationFocus::Conversation
            && self.shows_tasks_panel()
        {
            let Some(project) = self.workspace_view().map(|view| view.project) else {
                return;
            };
            let root = project.root().to_path_buf();
            let tasks: Vec<TaskKey> = self
                .workspace_tasks()
                .into_iter()
                .map(|task| task.key.clone())
                .collect();
            if let Some(selection) = self.selections.get_mut(&root) {
                selection.retain(|key| tasks.contains(key));
                if selection.is_empty() {
                    self.selections.remove(&root);
                }
            }
            self.tasks_cursor = tasks.first().map(|key| TasksCursor::Task(key.clone()));
            self.open = Some(root);
            self.conversation_focus = ConversationFocus::Tasks;
        } else {
            self.conversation_focus = ConversationFocus::Conversation;
        }
    }

    fn leave_conversation(&mut self) {
        if self.mode == Mode::Conversation {
            self.mode = Mode::Board;
        }
        self.back.clear();
        self.conversation = None;
        self.lookup = None;
        self.attach_failed = None;
    }

    fn toggle_selection(&mut self, task: TaskKey) {
        if !self.task(&task).is_some_and(|task| task.state.is_live()) {
            return;
        }
        let Some(open) = self.open.clone() else {
            return;
        };
        let selection = self.selections.entry(open).or_default();
        selection.toggle(task);
        if selection.is_empty() {
            self.clear_selection();
        }
        self.forget_pick_refusal();
    }

    /// Picks the live task `key` of the project at `root` or takes it out, unless workspaces
    /// are picked.
    fn toggle_task_selection(&mut self, root: &Path, key: TaskKey) {
        if !self.picked_workspaces.is_empty() {
            self.notice = Some(WORKSPACES_ONLY.to_owned());
            return;
        }
        let live = self
            .projects()
            .iter()
            .filter(|project| project.root() == root)
            .flat_map(|project| &project.tasks)
            .any(|task| task.key == key && task.state.is_live());
        if !live {
            return;
        }
        let selection = self.selections.entry(root.to_path_buf()).or_default();
        selection.toggle(key);
        if selection.is_empty() {
            self.selections.remove(root);
        }
        self.forget_pick_refusal();
    }

    fn clear_selection(&mut self) {
        if let Some(open) = &self.open {
            self.selections.remove(open);
        }
        self.forget_pick_refusal();
    }

    fn edit_field(&mut self, edit: Edit) {
        if let Some(field) = &mut self.field {
            field.edit(edit);
        }
    }

    fn complete_field(&mut self) {
        let Some(completion) = self.completion().map(str::to_owned) else {
            return;
        };
        if let Some(field) = &mut self.field {
            field.fill(&completion);
        }
    }

    fn submit_field(&mut self) -> Flow {
        let Some(action) = self.field.as_ref().and_then(Field::action) else {
            return Flow::Continue;
        };
        self.field = None;
        match self.field_root.take() {
            Some(root) => self.act_in(&root, action, LoneGrill::Opens),
            None => self.act(action),
        }
    }

    /// Closes the text field, dropping its text.
    fn close_field(&mut self) {
        self.field = None;
        self.field_root = None;
    }

    /// Opens the project of the tab `index`, the first being 0; nothing when there is none.
    fn open_tab(&mut self, index: usize) -> Flow {
        let Some(project) = self.projects().get(index) else {
            return Flow::Continue;
        };
        self.open = Some(project.root().to_path_buf());
        Flow::SaveTabs
    }

    /// Opens a field asking for `purpose` on the project at `root`, the open one when none. The
    /// next step starts its sessions at once and asks for its merges only.
    fn open_field(&mut self, root: Option<PathBuf>, purpose: Purpose) -> Flow {
        if let Purpose::Next(step) = purpose {
            return self.ask_merge(root, step);
        }
        self.field = Some(Field::new(purpose));
        self.field_root = root;
        Flow::Continue
    }

    /// Cancels the live tasks among `tasks`, each of the project at its root, on screen at once,
    /// kept for `u`, and empties the picks. One just launched is kept as it was before its
    /// launch, which no longer shows.
    fn cancel(&mut self, tasks: &[(PathBuf, TaskKey)]) -> Flow {
        let live: Vec<(PathBuf, Task)> = tasks
            .iter()
            .filter_map(|(root, key)| {
                let shown = self
                    .projects()
                    .iter()
                    .find(|project| project.root() == root)?
                    .tasks
                    .iter()
                    .find(|task| task.key == *key && task.state.is_live())?;
                let launched = self.launched.get(&(root.clone(), key.clone()));
                let task = launched.map_or(shown, |launched| &launched.real);
                Some((root.clone(), task.clone()))
            })
            .collect();
        self.selections.clear();
        self.notice = None;
        if live.is_empty() {
            return Flow::Continue;
        }
        self.run(Reversible::Cancel(live))
    }

    /// Does `action` now, kept for `u`.
    fn run(&mut self, action: Reversible) -> Flow {
        let entry = self.undo.record(action.clone());
        self.apply(action, entry, false, Instant::now())
    }

    /// Takes back the last reversible action, or runs again the last one undone when `redo`:
    /// said when there is none.
    fn undo(&mut self, redo: bool) -> Flow {
        let (action, nothing) = if redo {
            (self.undo.redo(), NOTHING_TO_REDO)
        } else {
            (self.undo.undo(), NOTHING_TO_UNDO)
        };
        let Some((entry, action)) = action else {
            self.notice = Some(nothing.to_owned());
            return Flow::Continue;
        };
        self.notice = None;
        self.apply(action, entry, !redo, Instant::now())
    }

    /// Shows `action` done from `now` on, and hands what tells it to the boards to the event
    /// loop, task by task. It runs the action `entry` of the undo stack, or takes it back when
    /// `undoing`.
    fn apply(&mut self, action: Reversible, entry: UndoId, undoing: bool, now: Instant) -> Flow {
        match &action {
            Reversible::RemoveProject(tab) => {
                self.take_out_tab(&tab.root);
                return Flow::SaveTabs;
            }
            Reversible::AddProject(tab) => {
                self.put_in_tab(tab);
                return Flow::SaveTabs;
            }
            _ => {}
        }
        self.workspaces.ahead(action.journal());
        let Some((tasks, canceled)) = action.changed_tasks() else {
            self.picked_workspaces
                .retain(|id| self.workspaces.get(id).is_some_and(|found| !found.archived));
            return Flow::Journal(action);
        };
        let id = ChangeId(self.changes);
        self.changes += 1;
        let mut changes: Vec<Change> = Vec::new();
        for (root, task) in tasks {
            let state = if canceled {
                TaskState::Canceled
            } else {
                task.state
            };
            let key = (root.clone(), task.key.clone());
            let earlier = self.pending.remove(&key);
            let launched = self.launched.remove(&key);
            let Some(project) = self
                .projects
                .iter_mut()
                .flatten()
                .find(|project| project.root() == root)
            else {
                continue;
            };
            let listed = project.tasks.iter().position(|shown| shown.key == task.key);
            let (real, was_listed) = match (earlier, launched, listed) {
                // The board holds the earlier change.
                (Some(earlier), _, _) if earlier.settled => (earlier.shown(), earlier.listed),
                // It may refuse it: its answer tells.
                (Some(earlier), _, _) => (earlier.real, earlier.listed),
                (None, Some(launched), Some(_)) => (launched.real, true),
                (None, _, Some(index)) => (project.tasks[index].clone(), true),
                (None, _, None) => (task.clone(), false),
            };
            let pending = PendingTask::new(id, real, was_listed, state, now);
            match listed {
                Some(index) => project.tasks[index] = pending.shown(),
                None => project.tasks.push(pending.shown()),
            }
            self.pending.insert(key, pending);
            let action = if canceled {
                Action::Cancel {
                    tasks: vec![task.key.clone()],
                }
            } else {
                Action::Restore {
                    tasks: vec![(task.key.clone(), state)],
                }
            };
            changes.push(Change {
                id,
                request: Request {
                    root: root.clone(),
                    backend: project.backend,
                    action,
                },
            });
        }
        let waiting = tasks
            .iter()
            .map(|(root, task)| (root.clone(), task.key.clone()))
            .filter(|task| self.pending.contains_key(task))
            .collect();
        let in_flight = InFlight {
            entry,
            undoing,
            waiting,
            refused: Vec::new(),
            action,
        };
        self.in_flight.insert(id, in_flight);
        Flow::Acts(changes)
    }

    /// Takes the board's answer to `change` for `tasks` of the project at `root`: they spin no
    /// more; a refusal puts them back as the sync last showed them, takes them alone off the
    /// undo stack, and says why. A task changed again since keeps showing that newer change.
    fn settled(
        &mut self,
        change: ChangeId,
        root: &Path,
        tasks: &[TaskKey],
        failure: Option<&str>,
    ) {
        for key in tasks {
            let task = (root.to_path_buf(), key.clone());
            let pending = self.pending.get_mut(&task);
            let is_last = pending.as_ref().is_some_and(|pending| pending.change == change);
            let Some(in_flight) = self.in_flight.get_mut(&change) else {
                continue;
            };
            in_flight.waiting.remove(&task);
            let Some(why) = failure else {
                let Some(pending) = pending else {
                    continue;
                };
                if is_last {
                    pending.settled = true;
                    let shown = pending.shown();
                    self.show(root, shown);
                } else if let Some(state) = in_flight.state_of(root, key) {
                    // Where a refusal of the newer change puts it back.
                    pending.real.state = state;
                }
                continue;
            };
            in_flight.refuse(key, why.to_owned());
            self.notice = Some(in_flight.refusals());
            self.undo
                .refused(in_flight.entry, in_flight.undoing, root, key);
            if is_last {
                self.put_back(root, key);
            }
        }
        self.in_flight
            .retain(|_, in_flight| !in_flight.waiting.is_empty());
    }

    /// Puts the task `key` of the project at `root`, changed ahead of its board, back as the
    /// sync last showed it: gone when the sync didn't list it.
    fn put_back(&mut self, root: &Path, key: &TaskKey) {
        let Some(pending) = self.pending.remove(&(root.to_path_buf(), key.clone())) else {
            return;
        };
        if pending.listed {
            self.show(root, pending.real);
        } else if let Some(project) = self
            .projects
            .iter_mut()
            .flatten()
            .find(|project| project.root() == root)
        {
            project.tasks.retain(|task| task.key != *key);
        }
    }

    /// Shows `task` in place of the one of its key in the project at `root`.
    fn show(&mut self, root: &Path, task: Task) {
        let shown = self
            .projects
            .iter_mut()
            .flatten()
            .filter(|project| project.root() == root)
            .flat_map(|project| project.tasks.iter_mut())
            .find(|shown| shown.key == task.key);
        if let Some(shown) = shown {
            *shown = task;
        }
    }

    /// What tells the screen shown from another.
    fn screen(&self) -> Screen {
        Screen {
            open: self.open.clone(),
            conversation: self.conversation.clone(),
            importing: self.mode == Mode::Import,
        }
    }

    /// Starts the sessions of `step` at once, on the project at `root`, the open one when none,
    /// and asks before its merges, which have no undo. Nothing it starts hides the question: a
    /// lone grill goes to the background too.
    fn ask_merge(&mut self, root: Option<PathBuf>, step: NextStep) -> Flow {
        let merges = step.clone().only_merges();
        let grill = if merges.is_some() {
            LoneGrill::Background
        } else {
            LoneGrill::Opens
        };
        let on = root.clone().or_else(|| self.open.clone());
        let flow = step
            .without_merges()
            .zip(on)
            .map_or(Flow::Continue, |(launches, root)| {
                self.act_in(&root, Action::Next(launches), grill)
            });
        self.field = merges.map(|merges| Field::new(Purpose::Next(merges)));
        self.field_root = root;
        flow
    }

    /// Hands `action` to the event loop for the open project.
    fn act(&mut self, action: Action) -> Flow {
        let Some(root) = self.open.clone() else {
            return Flow::Continue;
        };
        self.act_in(&root, action, LoneGrill::Opens)
    }

    /// Hands `action` to the event loop for the project at `root`, and empties its selection. An
    /// update asked while one is pending does nothing; a step that only grills one draft opens
    /// its grill instead when `grill` says so.
    fn act_in(&mut self, root: &Path, action: Action, grill: LoneGrill) -> Flow {
        let Some(project) = self.project_at(root) else {
            return Flow::Continue;
        };
        let request = Request {
            root: project.root().to_path_buf(),
            backend: project.backend,
            action,
        };
        if request.action == Action::Update {
            if self.updates.contains_key(&request.root) {
                return Flow::Continue;
            }
            self.updates.insert(request.root.clone(), UpdateJob::Asked);
        }
        let mut opened = None;
        if let Action::Next(step) = &request.action {
            self.interrupting = self
                .interrupted_by(&request.root, step)
                .or_else(|| self.interrupting.take());
            self.launch(&request.root, step, Instant::now());
            opened = step
                .lone_grill()
                .filter(|_| grill == LoneGrill::Opens)
                .cloned();
        }
        self.selections.remove(root);
        self.notice = None;
        match opened {
            Some(task) => self.open_grill(request.root, task),
            None => Flow::Act(request),
        }
    }

    /// Starts a new session grilling the draft `task` of the project at `root`, and shows it,
    /// its project open.
    fn open_grill(&mut self, root: PathBuf, task: TaskKey) -> Flow {
        let target = SessionTarget::Start {
            cwd: root.clone(),
            prompt: Some(SkillLaunch::Grill(task.clone()).to_string()),
        };
        self.enter_conversation_in(root, &target, SubjectKey::Task(task));
        Flow::Open(target)
    }

    /// Keeps the exit `code` of a failed `claude attach` on screen, the job of the task or the
    /// setup it was opened on forgotten.
    fn attach_ended(&mut self, code: u32) {
        match &self.conversation {
            Some(SubjectKey::Task(key)) => {
                self.jobs.remove(key);
            }
            Some(SubjectKey::Setup(root)) => {
                self.setups.remove(root);
            }
            Some(SubjectKey::Session(_) | SubjectKey::New) | None => {}
        }
        self.attach_failed = Some(code);
    }

    /// Says `why` the session being opened failed, back on the board. A grill ⇥ opened puts
    /// its draft back, a new request or a setup that never started is forgotten.
    fn open_failed(&mut self, why: String) {
        self.notice = Some(why);
        self.setups.retain(|_, job| job.is_some());
        self.leave_conversation();
        if self
            .starting
            .as_ref()
            .is_some_and(|(_, subject)| *subject == SubjectKey::New)
        {
            self.new_request.take_if(|request| request.job.is_none());
        }
        let grill = self.starting.take_if(|(target, _)| {
            matches!(
                target,
                SessionTarget::Start {
                    prompt: Some(_),
                    ..
                }
            )
        });
        if let Some((SessionTarget::Start { cwd, .. }, SubjectKey::Task(key))) = grill {
            self.end_launches(|root, launched| root == cwd && launched.real.key == key);
        }
    }

    /// Shows the tasks `step` moves in the project at `root` in progress from `now` on, before
    /// their agents claim them.
    fn launch(&mut self, root: &Path, step: &NextStep, now: Instant) {
        let Some(project) = self
            .projects
            .iter_mut()
            .flatten()
            .find(|project| project.root() == root)
        else {
            return;
        };
        for task in project.tasks.iter_mut().filter(|task| step.moves(task)) {
            let launched = Launched::new(task.clone(), now);
            *task = launched.shown();
            self.launched
                .insert((root.to_path_buf(), task.key.clone()), launched);
        }
    }

    /// The next animation frame at `now`: a launch unconfirmed too long ends.
    fn tick(&mut self, now: Instant) {
        self.frame = self.frame.wrapping_add(1);
        self.end_launches(|_, launched| launched.has_expired(now));
        let expired: Vec<(PathBuf, TaskKey)> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.has_expired(now))
            .map(|(task, _)| task.clone())
            .collect();
        for (root, key) in expired {
            self.put_back(&root, &key);
        }
    }

    /// Says `why` the next `step` of the project at `root` failed, its tasks back as they were,
    /// in the notice.
    fn step_failed(&mut self, root: &Path, step: &NextStep, why: &[String]) {
        self.notice = (!why.is_empty()).then(|| why.join(" · "));
        self.end_launches(|launched_in, launched| {
            launched_in == root && step.moves(&launched.real)
        });
    }

    /// Puts back as the sync last showed them the launched tasks `ended` picks.
    fn end_launches(&mut self, ended: impl Fn(&Path, &Launched) -> bool) {
        let (ended, kept) = std::mem::take(&mut self.launched)
            .into_iter()
            .partition(|((root, _), launched)| ended(root, launched));
        self.launched = kept;
        for ((root, key), launched) in ended {
            let task = self
                .projects
                .iter_mut()
                .flatten()
                .filter(|project| project.root() == root)
                .flat_map(|project| project.tasks.iter_mut())
                .find(|task| task.key == key);
            if let Some(task) = task {
                *task = launched.real;
            }
        }
    }

    /// Takes news of the newer release or its install.
    fn release_changed(&mut self, msg: ReleaseMsg) -> Flow {
        match msg {
            ReleaseMsg::Found(tag) => self.new_release = Some(tag),
            ReleaseMsg::Install => return self.install_release(),
            ReleaseMsg::Step(step) => self.installing = Some(step),
            ReleaseMsg::Failed(why) => {
                self.installing = None;
                self.install_failure = Some(why.clone());
                self.notice = Some(why);
            }
            ReleaseMsg::Installed => return Flow::Relaunch,
        }
        Flow::Continue
    }

    /// Installs the newer release, unless an install already runs.
    fn install_release(&mut self) -> Flow {
        let Some(tag) = self
            .new_release
            .clone()
            .filter(|_| self.installing.is_none())
        else {
            return Flow::Continue;
        };
        let failure = self.install_failure.take();
        if failure.is_some() && self.notice == failure {
            self.notice = None;
        }
        self.installing = Some(1);
        Flow::Install(tag)
    }

    /// Shows the progress of the refresh the user asked for, once the first sync landed.
    fn refresh_asked(&mut self) {
        if self.launch == Launch::Synced {
            self.refresh = Some(Refresh::default());
        }
    }

    fn refresh_started(&mut self) {
        if let Some(refresh) = &mut self.refresh {
            refresh.started = true;
        }
    }

    /// Takes the sync's `progress`: shown during the first sync and a refresh once the sync
    /// took it, none ending them.
    fn progress_changed(&mut self, progress: Option<SyncProgress>) {
        match (self.launch, &mut self.refresh) {
            (Launch::Syncing(_), _) => {
                self.launch =
                    progress.map_or(Launch::Synced, |progress| Launch::Syncing(Some(progress)));
            }
            (Launch::Synced, Some(refresh)) => match progress {
                Some(progress) => refresh.progress = Some(progress),
                None if refresh.started => self.refresh = None,
                None => {}
            },
            (Launch::Synced, None) => {}
        }
    }
}

/// What starts the setup of the project at `root`.
fn setup_target(root: &Path) -> SessionTarget {
    SessionTarget::Start {
        cwd: root.to_path_buf(),
        prompt: Some(actions::SETUP.to_owned()),
    }
}

/// What ↵ says on a lock held here that no known session holds: the way out.
fn no_session_known(key: &TaskKey) -> String {
    let task = match key {
        TaskKey::Number(id) => id.0.to_string(),
        TaskKey::Slug(slug) => slug.clone(),
    };
    format!("{NO_SESSION_KNOWN} · /wa-task release {task}")
}

impl App {
    /// Follows the update of the project at `root` as `job`, or forgets it when it didn't
    /// start.
    fn update_started(&mut self, root: PathBuf, job: Option<JobId>) {
        match job {
            Some(job) => {
                self.updates.insert(root, UpdateJob::Starting(job));
            }
            None => {
                self.updates.remove(&root);
            }
        }
    }

    /// Applies `msg`, about an action `u` can take back.
    fn reversibly(&mut self, msg: Msg) -> Flow {
        match msg {
            Msg::Cancel(tasks) => return self.cancel(&tasks),
            Msg::RemoveProject => return self.remove_project(),
            Msg::MoveTasks(tasks, to) => return self.move_tasks(&tasks, to.as_ref()),
            Msg::ShowMoveDialog(tasks) => self.show_move_dialog(tasks),
            Msg::PickMoveChoice(at) => {
                if let Some(dialog) = &mut self.move_dialog {
                    dialog.at = at.min(dialog.choices.len().saturating_sub(1));
                }
            }
            Msg::ConfirmMove => return self.confirm_move(),
            Msg::HideMoveDialog => {
                self.move_dialog = None;
                self.mode = Mode::Board;
            }
            Msg::JournalFailed(action, why) => self.journal_failed(&action, why),
            Msg::Undo => return self.undo(false),
            Msg::Redo => return self.undo(true),
            Msg::Settled {
                change,
                root,
                tasks,
                failure,
            } => self.settled(change, &root, &tasks, failure.as_deref()),
            _ => {}
        }
        Flow::Continue
    }
}

/// Applies `msg` to `app`. Opening something, going back or switching project ends the
/// search, and so does going to the import view or leaving it.
pub fn update(app: &mut App, msg: Msg) -> Flow {
    let before = app.screen();
    let flow = apply(app, msg);
    if app.screen() != before {
        app.search = None;
    }
    flow
}

fn apply(app: &mut App, msg: Msg) -> Flow {
    match msg {
        Msg::ShowHelp => app.mode = Mode::Help,
        Msg::HideHelp | Msg::HideProjectDetails => app.mode = Mode::Board,
        Msg::ShowProjectDetails => app.mode = Mode::ProjectDetails,
        Msg::ShiftHue(side) => return app.shift_hue(side),
        Msg::Refresh => {
            app.refresh_asked();
            return Flow::Refresh;
        }
        Msg::RefreshStarted => app.refresh_started(),
        Msg::Quit => return Flow::Quit,
        Msg::Projects(projects) => return app.set_projects(projects, Instant::now()),
        Msg::Progress(progress) => app.progress_changed(progress),
        Msg::Release(msg) => return app.release_changed(msg),
        Msg::SwitchTab(side) => {
            app.switch_tab(side);
            return Flow::SaveTabs;
        }
        Msg::OpenTab(index) => return app.open_tab(index),
        Msg::MoveTab(side) => {
            app.move_tab(side);
            return Flow::SaveTabs;
        }
        Msg::Select(row) => app.select(row),
        Msg::ToggleDone => app.toggle_done(),
        Msg::TogglePlan(task) => app.toggle_plan(task),
        Msg::Tick => app.tick(Instant::now()),
        Msg::Resize(width) => {
            app.width = width;
            app.focus = app.focus();
            app.focus_below = app.focus_below();
            app.leave_panel();
            return Flow::Resize;
        }
        Msg::Focus(focus) => app.move_focus(focus),
        Msg::SelectPanel(row) => app.panel_cursor = Some(row),
        Msg::Workspaces(workspaces) => return app.set_workspaces(workspaces),
        Msg::ArchiveWorkspaces(ids) => return app.archive_workspaces(ids),
        Msg::ToggleWorkspaceSelection(id) => app.toggle_workspace_selection(id),
        Msg::ClearWorkspaceSelection => app.clear_workspaces(),
        Msg::ToggleTaskSelection(root, key) => app.toggle_task_selection(&root, key),
        Msg::ClearPicks => {
            app.selections.clear();
            app.clear_workspaces();
        }
        Msg::FocusWorkspace(id) => app.focus_workspace(id),
        Msg::OpenSession(id) => return app.open_session(&id),
        Msg::OpenSessionOn(id, key) => return app.open_session_on(&id, key),
        Msg::ToggleConversationFocus => app.toggle_conversation_focus(),
        Msg::SelectTasksCursor(row) => app.tasks_cursor = Some(row),
        Msg::Open(key) => return app.open_task(key),
        Msg::NewConversation => return app.new_conversation(),
        Msg::SetUp => return app.set_up(),
        Msg::OpenFailed(why) => app.open_failed(why),
        Msg::Attached { target, job } => return app.attached(&target, job),
        Msg::Input(key) if app.attach_failed.is_none() => {
            app.pressed(key);
            return Flow::Input(key);
        }
        Msg::Mouse(event) if app.mode == Mode::Conversation && app.attach_failed.is_none() => {
            return Flow::Mouse(event);
        }
        Msg::Paste(text) if app.mode == Mode::Conversation && app.attach_failed.is_none() => {
            return Flow::Paste(text);
        }
        Msg::Aged | Msg::Input(_) | Msg::Paste(_) | Msg::Mouse(_) => {}
        Msg::AttachFailed(code) => app.attach_ended(code),
        Msg::Detach => return app.detach(),
        Msg::AttachClosed => return app.attach_closed(),
        Msg::Back => return app.go_back(),
        Msg::ToggleSelection(task) => app.toggle_selection(task),
        Msg::ClearSelection => app.clear_selection(),
        Msg::OpenField(purpose) => return app.open_field(None, purpose),
        Msg::OpenFieldIn(root, purpose) => return app.open_field(Some(root), purpose),
        Msg::EditField(edit) => app.edit_field(edit),
        Msg::CompleteField => app.complete_field(),
        Msg::CloseField => app.close_field(),
        Msg::SubmitField => return app.submit_field(),
        Msg::Act(action) => return app.act(action),
        Msg::ActIn(root, action) => return app.act_in(&root, action, LoneGrill::Opens),
        Msg::OpenIn(root, key) => return app.open_task_in(root, key),
        Msg::Search(msg) => app.search_changed(msg),
        Msg::Import(msg) => return app.import_changed(msg),
        Msg::ActionFailed(why) => app.notice = Some(why),
        msg @ (Msg::Cancel(_)
        | Msg::RemoveProject
        | Msg::MoveTasks(..)
        | Msg::ShowMoveDialog(_)
        | Msg::PickMoveChoice(_)
        | Msg::ConfirmMove
        | Msg::HideMoveDialog
        | Msg::JournalFailed(..)
        | Msg::Undo
        | Msg::Redo
        | Msg::Settled { .. }) => return app.reversibly(msg),
        Msg::StepFailed { root, step, why } => app.step_failed(&root, &step, &why),
        Msg::StepEnded { root, step, job } => return app.step_ended(&root, &step, job),
        Msg::UpdateStarted { root, job } => app.update_started(root, job),
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Local, TaskId, TaskState, resolve};
    use std::time::{Duration, Instant, SystemTime};

    #[test]
    fn a_done_task_is_never_picked() {
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(12)),
            "Ajouter la connexion",
            TaskState::Done,
        )];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::ToggleSelection(TaskKey::Number(TaskId(12))));
        assert_eq!(app.selection(), None);
    }

    /// Task `#14` of `/repo`, held by the workspace W1 whose jobs run `sessions`, its target
    /// resolved as the sync does.
    fn with_task_14(sessions: Vec<Session>) -> App {
        let mut project = Project::new("/repo");
        let mut task = Task::new(
            TaskKey::Number(TaskId(14)),
            "Link sessions",
            TaskState::Todo,
        );
        let jobs = sessions.iter().map(|session| {
            format!(r#"{{"event":"job","ws":"W1","job":"{}"}}"#, session.job_id().as_str())
        });
        let journal: Vec<String> = [
            r#"{"event":"launch","ws":"W1","project":"/repo"}"#.to_owned(),
            r#"{"event":"claim","ws":"W1","task":14}"#.to_owned(),
        ]
        .into_iter()
        .chain(jobs)
        .collect();
        let workspaces = Workspaces::fold(&journal.join("\n"));
        let checkouts = [PathBuf::from("/repo")];
        let local = Local {
            machine: None,
            checkouts: &checkouts,
            workspaces: &workspaces,
            sessions: &sessions,
            now: SystemTime::now(),
        };
        task.target = resolve(&task, &local).target;
        project.tasks = vec![task];
        project.sessions = sessions;
        App::new(vec![project])
    }

    fn task_14() -> TaskKey {
        TaskKey::Number(TaskId(14))
    }

    /// Opens task `#14` and attaches the job its start names.
    fn open_and_attach(app: &mut App) -> Flow {
        let Flow::Open(target) = update(app, Msg::Open(task_14())) else {
            return Flow::Continue;
        };
        update(
            app,
            Msg::Attached {
                target,
                job: SessionId("5f0c1d2e".to_owned()).job(),
            },
        )
    }

    /// The step coding #14, run while the conversation of its idle workspace W1 is on screen.
    fn sent_to_the_conversation_on_screen() -> anyhow::Result<(App, NextStep, JobId)> {
        let idle = Session {
            id: SessionId("aaaaaaaa-1d2e".to_owned()),
            job: Some(SessionId("aaaaaaaa".to_owned()).job()),
            status: SessionStatus::Idle,
            last_active: Some(SystemTime::now()),
            ..Session::sample()
        };
        let mut app = with_task_14(vec![idle.clone()]);
        let journal = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"claim","ws":"W1","task":14}
{"event":"job","ws":"W1","job":"aaaaaaaa"}"#;
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        update(&mut app, Msg::OpenSession(idle.id.clone()));
        let step = app
            .task(&task_14())
            .and_then(|task| NextStep::of([task]))
            .ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let flow = update(&mut app, Msg::Act(Action::Next(step.clone())));
        assert!(matches!(flow, Flow::Act(_)));
        Ok((app, step, idle.job_id()))
    }

    #[test]
    fn a_conversation_sent_a_command_stays_on_screen() -> anyhow::Result<()> {
        let (mut app, step, job) = sent_to_the_conversation_on_screen()?;
        assert_eq!(update(&mut app, Msg::AttachClosed), Flow::Detach);
        assert_eq!(app.mode(), Mode::Conversation);
        assert!(app.is_starting());
        let ended = Msg::StepEnded {
            root: PathBuf::from("/repo"),
            step,
            job: Some(job.clone()),
        };
        assert_eq!(update(&mut app, ended), Flow::Attach(job));
        assert!(!app.is_starting());
        assert_eq!(update(&mut app, Msg::AttachClosed), Flow::Detach);
        assert_eq!(app.mode(), Mode::Board);
        Ok(())
    }

    #[test]
    fn a_conversation_left_while_sent_a_command_stays_closed() -> anyhow::Result<()> {
        let (mut app, step, _) = sent_to_the_conversation_on_screen()?;
        update(&mut app, Msg::AttachClosed);
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert_eq!(app.mode(), Mode::Board);
        let ended = Msg::StepEnded {
            root: PathBuf::from("/repo"),
            step,
            job: None,
        };
        assert_eq!(update(&mut app, ended), Flow::Continue);
        Ok(())
    }

    #[test]
    fn ctrl_z_leaves_a_conversation_about_to_be_stopped() -> anyhow::Result<()> {
        let (mut app, step, job) = sent_to_the_conversation_on_screen()?;
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert_eq!(app.mode(), Mode::Board);
        let ended = Msg::StepEnded {
            root: PathBuf::from("/repo"),
            step,
            job: Some(job),
        };
        assert_eq!(update(&mut app, ended), Flow::Continue);
        assert_eq!(app.mode(), Mode::Board);
        Ok(())
    }

    #[test]
    fn a_conversation_starts_until_its_job_is_attached() {
        let mut app = with_task_14(Vec::new());
        let Flow::Open(target) = update(&mut app, Msg::Open(task_14())) else {
            panic!("a free task opens a conversation");
        };
        assert!(app.is_starting());
        let job = SessionId("5f0c1d2e".to_owned()).job();
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: job.clone()
                }
            ),
            Flow::Attach(job)
        );
        assert!(!app.is_starting());
    }

    #[test]
    fn a_job_started_after_leaving_is_remembered_not_attached() {
        let mut app = with_task_14(Vec::new());
        let Flow::Open(target) = update(&mut app, Msg::Open(task_14())) else {
            panic!("a free task opens a conversation");
        };
        update(&mut app, Msg::Detach);
        let job = SessionId("5f0c1d2e".to_owned()).job();
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: job.clone()
                }
            ),
            Flow::Continue
        );
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Attach { job })
        );
    }

    /// `/repo` without a config, `sessions` running in it.
    fn without_config(sessions: Vec<Session>) -> Project {
        let mut project = Project::new("/repo");
        project.needs_setup = true;
        project.sessions = sessions;
        project
    }

    /// The session of the setup's job, at `status`.
    fn setting_up(status: SessionStatus) -> Session {
        Session {
            job: Some(new_job()),
            status,
            ..Session::sample()
        }
    }

    fn setup_started() -> (App, SessionTarget) {
        let mut app = App::new(vec![without_config(Vec::new())]);
        let target = setup_target(Path::new("/repo"));
        assert_eq!(update(&mut app, Msg::SetUp), Flow::Open(target.clone()));
        assert_eq!(app.mode(), Mode::Conversation);
        (app, target)
    }

    #[test]
    fn a_setup_left_before_the_end_spins_then_asks_and_opens_again() {
        let (mut app, target) = setup_started();
        update(&mut app, Msg::Detach);
        assert_eq!(app.setup_progress(), Some(JobProgress::Running));
        // Its job isn't named yet: no second one starts.
        assert_eq!(update(&mut app, Msg::SetUp), Flow::Continue);
        assert!(app.is_starting());
        let job = new_job();
        let attached = Msg::Attached {
            target,
            job: job.clone(),
        };
        assert_eq!(update(&mut app, attached), Flow::Attach(job.clone()));
        update(&mut app, Msg::Detach);
        let running = without_config(vec![setting_up(SessionStatus::Running)]);
        update(&mut app, Msg::Projects(vec![running]));
        assert_eq!(app.setup_progress(), Some(JobProgress::Running));
        let asking = without_config(vec![setting_up(SessionStatus::Question)]);
        update(&mut app, Msg::Projects(vec![asking]));
        let session = Session::sample().id;
        assert_eq!(app.setup_progress(), Some(JobProgress::Asking(&session)));
        assert_eq!(
            update(&mut app, Msg::SetUp),
            Flow::Open(SessionTarget::Attach { job })
        );
    }

    #[test]
    fn a_setup_ends_once_the_config_is_written() {
        let (mut app, target) = setup_started();
        update(&mut app, Msg::Detach);
        update(&mut app, Msg::Attached { target, job: new_job() });
        assert_eq!(app.setup_progress(), Some(JobProgress::Running));
        update(&mut app, Msg::Projects(vec![Project::new("/repo")]));
        assert_eq!(app.setup_progress(), None);
        assert_eq!(update(&mut app, Msg::SetUp), Flow::Continue);
    }

    #[test]
    fn a_setup_goes_on_while_its_project_is_taken_out() {
        let (mut app, target) = setup_started();
        update(&mut app, Msg::Detach);
        let job = new_job();
        let attached = Msg::Attached {
            target,
            job: job.clone(),
        };
        update(&mut app, attached);
        let running = without_config(vec![setting_up(SessionStatus::Running)]);
        update(&mut app, Msg::Projects(vec![running.clone()]));
        update(&mut app, Msg::RemoveProject);
        update(&mut app, Msg::Projects(Vec::new()));
        update(&mut app, Msg::Undo);
        // A round started before the project came back.
        update(&mut app, Msg::Projects(Vec::new()));
        update(&mut app, Msg::Projects(vec![running]));
        assert_eq!(app.setup_progress(), Some(JobProgress::Running));
        assert_eq!(
            update(&mut app, Msg::SetUp),
            Flow::Open(SessionTarget::Attach { job })
        );
    }

    #[test]
    fn a_setup_that_could_not_start_is_offered_again() {
        let (mut app, target) = setup_started();
        update(&mut app, Msg::OpenFailed("claude introuvable".to_owned()));
        assert_eq!(app.setup_progress(), None);
        assert_eq!(update(&mut app, Msg::SetUp), Flow::Open(target));
    }

    /// A new request in `/repo`, its job `5f0c1d2e` attached.
    fn new_request_attached() -> App {
        let mut app = App::new(vec![Project::new("/repo")]);
        if let Flow::Open(target) = update(&mut app, Msg::NewConversation) {
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: new_job(),
                },
            );
        }
        app
    }

    fn new_job() -> JobId {
        SessionId("5f0c1d2e".to_owned()).job()
    }

    fn stop_new_job() -> Request {
        Request {
            root: PathBuf::from("/repo"),
            backend: Backend::default(),
            action: Action::Stop(new_job()),
        }
    }

    #[test]
    fn a_new_request_left_without_a_message_stops_its_job_and_drops_its_workspace() {
        let mut app = new_request_attached();
        let session = Session {
            id: SessionId("5f0c1d2e-255f".to_owned()),
            job: Some(new_job()),
            ..Session::sample()
        };
        assert!(!app.is_dropped(&session));
        assert_eq!(
            update(&mut app, Msg::Detach),
            Flow::DetachThen(stop_new_job())
        );
        assert_eq!(app.mode(), Mode::Board);
        assert!(app.is_dropped(&session));
        assert!(app.is_dropped(&Session {
            job: None,
            ended: true,
            ..session
        }));
    }

    #[test]
    fn a_new_request_with_a_message_keeps_its_job() {
        let mut app = new_request_attached();
        update(&mut app, Msg::Input(KeyEvent::from(KeyCode::Char('h'))));
        update(&mut app, Msg::Input(KeyEvent::from(KeyCode::Enter)));
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert!(!app.is_dropped(&Session {
            job: Some(new_job()),
            ..Session::sample()
        }));
    }

    #[test]
    fn a_new_request_left_before_its_job_starts_stops_it_once_started() {
        let mut app = App::new(vec![Project::new("/repo")]);
        let Flow::Open(target) = update(&mut app, Msg::NewConversation) else {
            panic!("a new request opens a conversation");
        };
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: new_job()
                }
            ),
            Flow::Act(stop_new_job())
        );
    }

    #[test]
    fn a_dropped_request_archives_its_workspace_once_the_journal_names_its_job() {
        let mut app = new_request_attached();
        update(&mut app, Msg::Detach);
        let journal = format!(
            r#"{{"event":"launch","ws":"W1","project":"/repo"}}
{{"event":"job","ws":"W1","job":"{}"}}"#,
            new_job().as_str()
        );
        let w1 = WorkspaceId("W1".to_owned());
        assert_eq!(
            update(&mut app, Msg::Workspaces(Workspaces::fold(&journal))),
            Flow::Archive(vec![w1.clone()])
        );
        assert!(app.workspaces.get(&w1).is_some_and(|found| found.archived));
        let projects = app.projects().to_vec();
        assert_eq!(update(&mut app, Msg::Projects(projects)), Flow::Continue);
    }

    #[test]
    fn two_new_requests_left_before_their_jobs_start_stop_both() {
        let mut app = App::new(vec![Project::new("/repo")]);
        update(&mut app, Msg::NewConversation);
        update(&mut app, Msg::Detach);
        let Flow::Open(target) = update(&mut app, Msg::NewConversation) else {
            panic!("a new request opens a conversation");
        };
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target: target.clone(),
                    job: new_job()
                }
            ),
            Flow::Attach(new_job())
        );
        let second = SessionId("7a1b2c3d".to_owned()).job();
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: second.clone()
                }
            ),
            Flow::Act(Request {
                action: Action::Stop(second.clone()),
                ..stop_new_job()
            })
        );
        assert!(app.is_dropped(&Session {
            job: Some(second),
            ..Session::sample()
        }));
        assert_eq!(
            update(&mut app, Msg::Detach),
            Flow::DetachThen(stop_new_job())
        );
    }

    #[test]
    fn a_new_request_left_for_another_conversation_before_its_job_starts_stops_it_once_started() {
        let ended = Session {
            ended: true,
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![ended.clone()];
        let mut app = App::new(vec![project]);
        let Flow::Open(target) = update(&mut app, Msg::NewConversation) else {
            panic!("a new request opens a conversation");
        };
        update(&mut app, Msg::Detach);
        assert!(matches!(
            update(&mut app, Msg::OpenSession(ended.id)),
            Flow::Open(SessionTarget::Resume { .. })
        ));
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: new_job()
                }
            ),
            Flow::Act(stop_new_job())
        );
    }

    #[test]
    fn a_new_request_that_failed_to_start_stops_no_later_job() {
        let mut app = App::new(vec![Project::new("/repo")]);
        update(&mut app, Msg::NewConversation);
        update(&mut app, Msg::OpenFailed("claude --bg a échoué".to_owned()));
        let Flow::Open(target) = update(&mut app, Msg::NewConversation) else {
            panic!("a new request opens a conversation");
        };
        update(&mut app, Msg::Detach);
        update(
            &mut app,
            Msg::Attached {
                target: target.clone(),
                job: new_job(),
            },
        );
        assert_eq!(
            update(
                &mut app,
                Msg::Attached {
                    target,
                    job: SessionId("7a1b2c3d".to_owned()).job()
                }
            ),
            Flow::Continue
        );
    }

    #[test]
    fn an_existing_conversation_left_without_a_message_keeps_its_job() {
        let background = Session {
            job: Some(new_job()),
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![background.clone()];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::OpenSession(background.id.clone()));
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert!(!app.is_dropped(&background));
    }

    #[test]
    fn opens_the_first_project() {
        let app = App::new(vec![Project::new("weathr"), Project::new("whackagent")]);
        assert_eq!(app.open(), Some(0));
    }

    #[test]
    fn opens_nothing_without_projects() {
        assert_eq!(App::new(Vec::new()).open(), None);
    }

    #[test]
    fn show_help_switches_to_the_legend() {
        let mut app = App::new(Vec::new());
        assert_eq!(update(&mut app, Msg::ShowHelp), Flow::Continue);
        assert_eq!(app.mode(), Mode::Help);
    }

    #[test]
    fn hide_help_goes_back_to_the_board() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::ShowHelp);
        update(&mut app, Msg::HideHelp);
        assert_eq!(app.mode(), Mode::Board);
    }

    #[test]
    fn project_details_show_over_the_board_and_hide() {
        let mut app = three_projects();
        assert_eq!(update(&mut app, Msg::ShowProjectDetails), Flow::Continue);
        assert_eq!(app.mode(), Mode::ProjectDetails);
        update(&mut app, Msg::HideProjectDetails);
        assert_eq!(app.mode(), Mode::Board);
    }

    #[test]
    fn shifting_the_hue_recolors_the_open_project_only_and_saves() {
        let mut app = three_projects();
        let weathr = app.projects()[1].clone();
        let api = app.hue(&app.projects()[0]);
        update(&mut app, Msg::SwitchTab(Side::Right));
        let before = app.hue(&weathr);
        assert_eq!(update(&mut app, Msg::ShiftHue(Side::Right)), Flow::SaveTabs);
        assert_eq!(app.hue(&weathr), before.shifted(1));
        assert_eq!(app.hue(&app.projects()[0]), api);
        update(&mut app, Msg::ShiftHue(Side::Left));
        update(&mut app, Msg::ShiftHue(Side::Left));
        assert_eq!(app.hue(&weathr), before.shifted(-1));
        assert_eq!(
            app.tabs().hues,
            BTreeMap::from([(
                PathBuf::from("/repo/weathr"),
                before.shifted(-1).name().to_owned()
            )])
        );
    }

    #[test]
    fn quit_stops_the_loop() {
        assert_eq!(update(&mut App::new(Vec::new()), Msg::Quit), Flow::Quit);
    }

    #[test]
    fn refresh_asks_the_sync() {
        assert_eq!(
            update(&mut App::new(Vec::new()), Msg::Refresh),
            Flow::Refresh
        );
    }

    #[test]
    fn the_first_projects_end_the_loading() {
        let mut app = App::loading().with_tabs(tabs_of(&["/repo/weathr"]));
        update(&mut app, Msg::Projects(vec![Project::new("/repo/weathr")]));
        assert!(!app.is_loading());
        assert_eq!(app.open(), Some(0));
    }

    #[test]
    fn progress_shows_until_the_sync_lands() {
        let mut app = App::loading();
        let progress = SyncProgress { done: 1, total: 3 };
        update(&mut app, Msg::Progress(Some(progress)));
        assert_eq!(app.progress(), Some(progress));
        update(&mut app, Msg::Progress(None));
        assert_eq!(app.progress(), None);
    }

    #[test]
    fn a_refresh_shows_its_progress_until_it_lands() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::Progress(None));
        assert_eq!(update(&mut app, Msg::Refresh), Flow::Refresh);
        assert!(app.is_animating());
        // An earlier automatic round ending before the sync took the refresh.
        update(&mut app, Msg::Progress(None));
        assert!(app.is_animating());
        update(&mut app, Msg::RefreshStarted);
        let progress = SyncProgress { done: 1, total: 3 };
        update(&mut app, Msg::Progress(Some(progress)));
        assert_eq!(app.progress(), Some(progress));
        update(&mut app, Msg::Progress(None));
        assert_eq!(app.progress(), None);
        assert!(!app.is_animating());
    }

    #[test]
    fn a_refresh_with_nothing_to_fetch_ends() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::Progress(None));
        update(&mut app, Msg::Refresh);
        update(&mut app, Msg::RefreshStarted);
        update(&mut app, Msg::Progress(None));
        assert_eq!(app.progress(), None);
        assert!(!app.is_animating());
    }

    #[test]
    fn a_refresh_keeps_the_tab_order() {
        let mut app = three_projects();
        update(&mut app, Msg::Progress(None));
        update(&mut app, Msg::MoveTab(Side::Right));
        let order = app.tabs().order;
        update(&mut app, Msg::Refresh);
        update(&mut app, Msg::RefreshStarted);
        update(
            &mut app,
            Msg::Projects(vec![
                Project::new("/repo/whackagent"),
                Project::new("/repo/weathr"),
                Project::new("/repo/api"),
            ]),
        );
        update(&mut app, Msg::Progress(None));
        assert_eq!(app.tabs().order, order);
    }

    #[test]
    fn automatic_rounds_after_launch_show_no_progress() {
        let mut app = App::loading();
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 2 })),
        );
        update(&mut app, Msg::Progress(None));
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 1 })),
        );
        assert_eq!(app.progress(), None);
    }

    /// The tabs of the projects at `roots`, as saved.
    fn tabs_of(roots: &[&str]) -> Tabs {
        Tabs {
            order: roots.iter().map(PathBuf::from).collect(),
            chosen: true,
            ..Tabs::default()
        }
    }

    fn three_projects() -> App {
        App::new(vec![
            Project::new("/repo/api"),
            Project::new("/repo/weathr"),
            Project::new("/repo/whackagent"),
        ])
    }

    fn names(app: &App) -> Vec<&str> {
        app.projects().iter().map(Project::name).collect()
    }

    #[test]
    fn switching_right_from_the_last_tab_wraps_to_the_first() {
        let mut app = three_projects();
        update(&mut app, Msg::SwitchTab(Side::Left));
        assert_eq!(app.open(), Some(2));
        assert_eq!(
            update(&mut app, Msg::SwitchTab(Side::Right)),
            Flow::SaveTabs
        );
        assert_eq!(app.open(), Some(0));
    }

    #[test]
    fn switching_tabs_keeps_the_cursor_of_each_project() {
        let mut app = three_projects();
        let login = BoardRow::Task(TaskKey::Number(TaskId(12)));
        update(&mut app, Msg::Select(login.clone()));
        update(&mut app, Msg::SwitchTab(Side::Right));
        assert_eq!(app.cursor(), None);
        update(&mut app, Msg::Select(BoardRow::DoneSection));
        update(&mut app, Msg::SwitchTab(Side::Left));
        assert_eq!(app.cursor(), Some(&login));
    }

    #[test]
    fn moving_a_tab_right_swaps_it_with_its_neighbor() {
        let mut app = three_projects();
        assert_eq!(update(&mut app, Msg::MoveTab(Side::Right)), Flow::SaveTabs);
        assert_eq!(names(&app), ["weathr", "api", "whackagent"]);
        assert_eq!(app.open_project().map(Project::name), Some("api"));
    }

    #[test]
    fn the_first_tab_moves_no_further_left() {
        let mut app = three_projects();
        update(&mut app, Msg::MoveTab(Side::Left));
        assert_eq!(names(&app), ["api", "weathr", "whackagent"]);
    }

    #[test]
    fn saved_tabs_order_and_open_the_projects_the_others_never_show() {
        let tabs = Tabs {
            open: Some(PathBuf::from("/repo/api")),
            ..tabs_of(&["/repo/whackagent", "/repo/api"])
        };
        let mut app = App::loading().with_tabs(tabs);
        update(
            &mut app,
            Msg::Projects(vec![
                Project::new("/repo/api"),
                Project::new("/repo/weathr"),
                Project::new("/repo/whackagent"),
            ]),
        );
        assert_eq!(names(&app), ["whackagent", "api"]);
        assert_eq!(app.open_project().map(Project::name), Some("api"));
    }

    #[test]
    fn a_saved_hue_colors_its_project_and_an_unknown_one_falls_back_to_the_name() {
        let tabs = Tabs {
            hues: BTreeMap::from([
                (PathBuf::from("/repo/api"), "Olive".to_owned()),
                (PathBuf::from("/repo/weathr"), "Fuchsia".to_owned()),
            ]),
            ..tabs_of(&["/repo/api", "/repo/weathr"])
        };
        let mut app = App::loading().with_tabs(tabs);
        update(
            &mut app,
            Msg::Projects(vec![
                Project::new("/repo/api"),
                Project::new("/repo/weathr"),
            ]),
        );
        let hues: Vec<ProjectHue> = app
            .projects()
            .iter()
            .map(|project| app.hue(project))
            .collect();
        assert_eq!(hues, [ProjectHue::Olive, ProjectHue::for_name("weathr")]);
        assert_eq!(
            app.tabs().hues,
            BTreeMap::from([(PathBuf::from("/repo/api"), "Olive".to_owned())])
        );
    }

    #[test]
    fn a_tab_index_opens_its_project_and_nothing_past_the_last() {
        let mut app = three_projects();
        assert_eq!(update(&mut app, Msg::OpenTab(2)), Flow::SaveTabs);
        assert_eq!(app.open_project().map(Project::name), Some("whackagent"));
        assert_eq!(update(&mut app, Msg::OpenTab(3)), Flow::Continue);
        assert_eq!(app.open_project().map(Project::name), Some("whackagent"));
    }

    #[test]
    fn a_tab_the_sync_has_not_read_yet_shows_and_stays() {
        let mut app = App::loading().with_tabs(tabs_of(&["/repo/api", "/repo/new"]));
        update(&mut app, Msg::Projects(vec![Project::new("/repo/api")]));
        update(&mut app, Msg::Progress(None));
        assert_eq!(names(&app), ["api", "new"]);
        assert_eq!(app.tabs().order, tabs_of(&["/repo/api", "/repo/new"]).order);
    }

    #[test]
    fn a_removed_project_leaves_and_undo_puts_it_back_at_its_place() {
        let mut app = three_projects();
        let synced = app.projects().to_vec();
        update(&mut app, Msg::OpenTab(1));
        assert_eq!(update(&mut app, Msg::RemoveProject), Flow::SaveTabs);
        assert_eq!(names(&app), ["api", "whackagent"]);
        assert_eq!(app.open(), Some(1));
        // The sync's last round, started before the removal.
        update(&mut app, Msg::Projects(synced));
        assert_eq!(names(&app), ["api", "whackagent"]);
        assert_eq!(update(&mut app, Msg::Undo), Flow::SaveTabs);
        assert_eq!(names(&app), ["api", "weathr", "whackagent"]);
        assert_eq!(app.open(), Some(1));
        assert_eq!(update(&mut app, Msg::Redo), Flow::SaveTabs);
        assert_eq!(app.tabs().order, tabs_of(&["/repo/api", "/repo/whackagent"]).order);
    }

    #[test]
    fn a_removed_project_takes_its_workspaces_out_of_the_inbox() {
        let mut app = with_task_14(vec![Session::sample()]);
        let journal = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"claim","ws":"W1","task":14}"#;
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        assert_eq!(app.inbox().len(), 1);
        let synced = app.projects().to_vec();
        update(&mut app, Msg::RemoveProject);
        assert_eq!(app.inbox().len(), 0);
        update(&mut app, Msg::Undo);
        update(&mut app, Msg::Projects(synced));
        assert_eq!(app.inbox().len(), 1);
    }

    #[test]
    fn the_keys_go_to_the_board_once_the_last_project_is_removed() {
        let mut app = App::new(vec![Project::new("/repo")]);
        update(&mut app, Msg::Focus(Focus::Projects));
        update(&mut app, Msg::RemoveProject);
        assert_eq!((app.open(), app.focus()), (None, Focus::Board));
        assert_eq!(update(&mut app, Msg::RemoveProject), Flow::Continue);
    }

    #[test]
    fn done_tasks_start_folded_and_toggle_per_project() {
        let mut app = three_projects();
        assert!(!app.is_done_unfolded());
        update(&mut app, Msg::ToggleDone);
        assert!(app.is_done_unfolded());
        update(&mut app, Msg::SwitchTab(Side::Right));
        assert!(!app.is_done_unfolded());
        update(&mut app, Msg::SwitchTab(Side::Left));
        update(&mut app, Msg::ToggleDone);
        assert!(!app.is_done_unfolded());
    }

    #[test]
    fn plans_start_folded_and_toggle_per_task_and_project() {
        let mut app = three_projects();
        let task = TaskKey::Number(TaskId(12));
        assert_eq!(app.unfolded_plans(), None);
        update(&mut app, Msg::TogglePlan(task.clone()));
        assert!(
            app.unfolded_plans()
                .is_some_and(|plans| plans.contains(&task))
        );
        update(&mut app, Msg::SwitchTab(Side::Right));
        assert_eq!(app.unfolded_plans(), None);
        update(&mut app, Msg::SwitchTab(Side::Left));
        update(&mut app, Msg::TogglePlan(task));
        assert_eq!(app.unfolded_plans(), None);
    }

    #[test]
    fn a_tick_moves_to_the_next_frame() {
        let mut app = three_projects();
        update(&mut app, Msg::Tick);
        assert_eq!(app.frame(), 1);
    }

    #[test]
    fn animates_during_the_launch_sync_only() {
        let mut app = three_projects();
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 2 })),
        );
        assert!(app.is_animating());
        update(&mut app, Msg::Progress(None));
        assert!(!app.is_animating());
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 1 })),
        );
        assert!(!app.is_animating());
    }

    #[test]
    fn animates_while_a_task_held_here_shows() {
        let board = |mark| {
            let mut project = Project::new("/repo/weathr");
            project.tasks = vec![Task {
                mark,
                ..Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToClose)
            }];
            vec![project]
        };
        let mut app = App::new(board(Some(crate::domain::Mark::Working)));
        update(&mut app, Msg::Progress(None));
        assert!(app.is_animating());
        update(&mut app, Msg::Projects(board(None)));
        assert!(!app.is_animating());
    }

    #[test]
    fn animates_while_a_task_held_here_asks() {
        let board = |mark| {
            let mut project = Project::new("/repo/weathr");
            project.tasks = vec![Task {
                mark,
                ..Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToTest)
            }];
            vec![project]
        };
        let mut app = App::new(board(Some(Mark::Asking)));
        update(&mut app, Msg::Progress(None));
        assert!(app.is_animating());
        update(&mut app, Msg::Projects(board(None)));
        assert!(!app.is_animating());
    }

    /// The workspace `W1` of `/repo`, running `session` in its job.
    fn workspace_of(session: &Session) -> Workspaces {
        let job = session.job.clone().unwrap_or_else(|| session.id.job());
        Workspaces::fold(&format!(
            "{{\"event\":\"launch\",\"ws\":\"W1\",\"project\":\"/repo\"}}\n\
             {{\"event\":\"job\",\"ws\":\"W1\",\"job\":\"{job}\"}}"
        ))
    }

    /// A wide screen showing the inbox with one workspace, its session in `status`, the launch
    /// sync over.
    fn panel_with(status: SessionStatus) -> App {
        let session = Session {
            status,
            ..Session::sample()
        };
        let workspaces = workspace_of(&session);
        let mut project = Project::new("/repo");
        project.sessions = vec![session];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Workspaces(workspaces));
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Progress(None));
        app
    }

    #[test]
    fn animates_while_a_session_waits_for_an_answer() {
        assert!(panel_with(SessionStatus::Question).is_animating());
        assert!(!panel_with(SessionStatus::Idle).is_animating());
    }

    #[test]
    fn archiving_a_workspace_takes_it_out_at_once() {
        let mut app = panel_with(SessionStatus::Question);
        let w1 = WorkspaceId("W1".to_owned());
        update(&mut app, Msg::ToggleWorkspaceSelection(w1.clone()));
        assert_eq!(
            update(&mut app, Msg::ArchiveWorkspaces(vec![w1.clone()])),
            Flow::Journal(Reversible::Archive(vec![w1]))
        );
        assert_eq!(app.inbox(), []);
        assert!(app.picked_workspaces().is_empty());
        assert!(!app.is_animating());
    }

    #[test]
    fn a_session_at_work_in_a_terminal_tab_is_busy_too() {
        let in_a_tab = Session {
            job: None,
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![in_a_tab.clone()];
        let app = App::new(vec![project]);
        assert_eq!(app.busy_jobs(), BTreeSet::from([in_a_tab.id.job()]));
    }

    fn wide() -> App {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        app
    }

    #[test]
    fn the_focus_goes_to_the_panel_and_back() {
        let mut app = wide();
        update(&mut app, Msg::Focus(Focus::Sessions));
        assert_eq!(app.focus(), Focus::Sessions);
        update(&mut app, Msg::Focus(Focus::Board));
        assert_eq!(app.focus(), Focus::Board);
    }

    #[test]
    fn the_focus_stays_on_the_board_while_the_panel_is_hidden() {
        let mut app = App::new(Vec::new());
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH - 1));
        update(&mut app, Msg::Focus(Focus::Sessions));
        assert_eq!(app.focus(), Focus::Board);
    }

    #[test]
    fn the_project_tabs_remember_the_area_they_were_reached_from() {
        let mut app = wide();
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::Focus(Focus::Projects));
        assert_eq!(app.focus(), Focus::Projects);
        assert_eq!(app.focus_below(), Focus::Sessions);
        update(&mut app, Msg::Focus(Focus::Projects));
        assert_eq!(app.focus_below(), Focus::Sessions);
    }

    #[test]
    fn a_narrower_terminal_gives_the_keys_back_to_the_board() {
        let mut app = wide();
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::Resize(80));
        assert_eq!(app.focus(), Focus::Board);
    }

    #[test]
    fn select_panel_moves_the_panel_cursor() {
        let mut app = App::new(Vec::new());
        let row = PanelRow::Workspace(WorkspaceId("W2".to_owned()));
        update(&mut app, Msg::SelectPanel(row.clone()));
        assert_eq!(app.panel_cursor(), Some(&row));
    }

    #[test]
    fn focus_workspace_gives_the_keys_to_the_panel_on_that_workspace() {
        let mut app = wide();
        let w2 = WorkspaceId("W2".to_owned());
        update(&mut app, Msg::FocusWorkspace(w2.clone()));
        assert_eq!(app.focus(), Focus::Sessions);
        assert_eq!(app.panel_cursor(), Some(&PanelRow::Workspace(w2)));
    }

    #[test]
    fn open_session_focuses_its_tab() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session::sample()];
        let mut app = App::new(vec![project]);
        assert_eq!(
            update(&mut app, Msg::OpenSession(Session::sample().id)),
            Flow::Open(SessionTarget::Focus { pid: 1 })
        );
    }

    #[test]
    fn open_session_on_a_background_session_shows_its_conversation() {
        let background = Session {
            job: Some(SessionId("110c2922".to_owned()).job()),
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![background.clone()];
        let mut app = App::new(vec![project]);
        assert_eq!(
            update(&mut app, Msg::OpenSession(background.id.clone())),
            Flow::Open(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job()
            })
        );
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::Session(&background))
        );
    }

    #[test]
    fn open_session_on_a_tab_stays_on_the_board() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session::sample()];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::OpenSession(Session::sample().id));
        assert_eq!(app.mode(), Mode::Board);
    }

    /// The sync's projects of `app` with `sessions` listed.
    fn synced(app: &App, sessions: &[Session]) -> Msg {
        let mut projects = app.projects().to_vec();
        projects[0].sessions = sessions.to_vec();
        Msg::Projects(projects)
    }

    /// A background session `id` in `/repo`, active now.
    fn started(id: &str) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            job: Some(SessionId(id.to_owned()).job()),
            last_active: Some(SystemTime::now()),
            ..Session::sample()
        }
    }

    /// The journal of a workspace whose session `id` created task `#14`.
    fn created_14(id: &str) -> Msg {
        let journal = format!(
            r#"{{"event":"launch","ws":"W1","project":"/repo"}}
{{"event":"job","ws":"W1","job":"{}"}}
{{"event":"create","ws":"W1","task":14,"to":"draft"}}"#,
            SessionId(id.to_owned()).job().as_str()
        );
        Msg::Workspaces(Workspaces::fold(&journal))
    }

    #[test]
    fn a_new_conversation_shows_an_empty_panel_then_follows_its_new_session() {
        let mut app = with_task_14(Vec::new());
        let older = started("old");
        let sync = synced(&app, std::slice::from_ref(&older));
        update(&mut app, sync);
        update(&mut app, Msg::NewConversation);
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::New)
        );
        assert!(!app.shows_tasks_panel());
        update(&mut app, Msg::ToggleConversationFocus);
        assert_eq!(app.conversation_focus(), ConversationFocus::Conversation);
        let new = started("new");
        let busier = Session {
            last_active: Some(SystemTime::now() + Duration::from_secs(60)),
            ..older
        };
        let sync = synced(&app, &[busier, new.clone()]);
        update(&mut app, sync);
        update(&mut app, created_14("new"));
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::Session(&new))
        );
        let tasks: Vec<&TaskKey> = app.workspace_tasks().iter().map(|task| &task.key).collect();
        assert_eq!(tasks, vec![&task_14()]);
        update(&mut app, Msg::Detach);
        update(&mut app, Msg::OpenSession(new.id.clone()));
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::Session(&new))
        );
    }

    #[test]
    fn a_task_with_no_session_shows_an_empty_panel_then_follows_its_new_session() {
        let mut app = with_task_14(Vec::new());
        update(&mut app, Msg::Open(task_14()));
        assert!(matches!(
            app.conversation(),
            Some((_, Subject::Task(task))) if task.key == task_14()
        ));
        assert!(!app.shows_tasks_panel());
        let new = started("new");
        let sync = synced(&app, std::slice::from_ref(&new));
        update(&mut app, sync);
        update(&mut app, created_14("new"));
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::Session(&new))
        );
        assert_eq!(app.workspace_tasks().len(), 1);
        assert_eq!(app.conversation_task(), Some(&task_14()));
    }

    #[test]
    fn a_task_with_a_session_opens_its_workspace() {
        let ended = Session {
            ended: true,
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.tasks = vec![Task {
            target: Some(SessionTarget::Resume {
                session: ended.id.clone(),
                cwd: PathBuf::from("/repo"),
            }),
            ..Task::new(task_14(), "Link sessions", TaskState::Coding)
        }];
        project.sessions = vec![ended.clone()];
        let mut app = App::new(vec![project]);
        update(&mut app, created_14("s1"));
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(
            app.conversation().map(|(_, subject)| subject),
            Some(Subject::Session(&ended))
        );
        assert_eq!(app.workspace_tasks().len(), 1);
    }

    #[test]
    fn nothing_animates_under_a_conversation() {
        let mut app = with_task_14(Vec::new());
        update(
            &mut app,
            Msg::Progress(Some(SyncProgress { done: 0, total: 2 })),
        );
        update(&mut app, Msg::Open(task_14()));
        assert!(!app.is_animating());
    }

    #[test]
    fn a_waiting_session_never_animates_under_its_conversation() {
        let waiting = Session {
            status: SessionStatus::Question,
            job: Some(SessionId("110c2922".to_owned()).job()),
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![waiting.clone()];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Workspaces(workspace_of(&waiting)));
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        update(&mut app, Msg::Progress(None));
        assert!(app.is_animating());
        update(&mut app, Msg::OpenSession(waiting.id));
        assert_eq!(app.mode(), Mode::Conversation);
        assert!(!app.is_animating());
    }

    #[test]
    fn a_resize_fits_the_conversation() {
        assert_eq!(
            update(&mut App::new(Vec::new()), Msg::Resize(120)),
            Flow::Resize
        );
    }

    #[test]
    fn open_session_on_an_agent_goes_to_the_tab_of_its_session() {
        let parent = Session {
            id: SessionId("s1".to_owned()),
            pid: 42,
            ..Session::sample()
        };
        let agent = Session {
            id: SessionId("a1".to_owned()),
            parent: Some(parent.id.clone()),
            pid: 0,
            ..Session::sample()
        };
        let mut project = Project::new("/repo");
        project.sessions = vec![parent, agent.clone()];
        let mut app = App::new(vec![project]);
        assert_eq!(
            update(&mut app, Msg::OpenSession(agent.id)),
            Flow::Open(SessionTarget::Focus { pid: 42 })
        );
        assert_eq!(app.mode(), Mode::Board);
    }

    #[test]
    fn a_failed_attach_keeps_the_conversation_and_forgets_its_job() {
        let mut app = with_task_14(Vec::new());
        open_and_attach(&mut app);
        update(&mut app, Msg::AttachFailed(1));
        assert_eq!(
            (app.mode(), app.attach_failed()),
            (Mode::Conversation, Some(1))
        );
        let key = KeyEvent::from(ratatui::crossterm::event::KeyCode::Char('o'));
        assert_eq!(update(&mut app, Msg::Input(key)), Flow::Continue);
        update(&mut app, Msg::Detach);
        assert_eq!(app.attach_failed(), None);
        assert!(!matches!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Attach { .. })
        ));
    }

    #[test]
    fn open_session_on_an_ended_session_does_nothing() {
        let id = SessionId("gone".to_owned());
        assert_eq!(
            update(&mut App::new(Vec::new()), Msg::OpenSession(id)),
            Flow::Continue
        );
    }

    #[test]
    fn open_resumes_the_latest_session_of_the_task() {
        let mut app = with_task_14(vec![Session {
            cwd: PathBuf::from("/wt/14"),
            ended: true,
            ..Session::sample()
        }]);
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Resume {
                session: SessionId("s1".to_owned()),
                cwd: PathBuf::from("/wt/14"),
            })
        );
    }

    #[test]
    fn open_without_a_session_here_starts_an_idle_one() {
        let mut app = with_task_14(Vec::new());
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Start {
                cwd: PathBuf::from("/repo"),
                prompt: None,
            })
        );
    }

    #[test]
    fn open_on_a_lock_no_known_session_holds_opens_nothing_and_says_how_to_release() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task {
            target: Some(SessionTarget::Unknown),
            ..Task::new(task_14(), "Link sessions", TaskState::Coding)
        }];
        let mut app = App::new(vec![project]);
        assert_eq!(update(&mut app, Msg::Open(task_14())), Flow::Continue);
        assert_eq!(app.mode, Mode::Board);
        assert_eq!(
            app.notice(),
            Some("Aucune session connue · /wa-task release 14")
        );
    }

    #[test]
    fn open_on_an_unknown_task_does_nothing() {
        let mut app = with_task_14(Vec::new());
        let unknown = TaskKey::Number(TaskId(99));
        assert_eq!(update(&mut app, Msg::Open(unknown)), Flow::Continue);
    }

    #[test]
    fn a_failed_open_shows_until_the_next_one() {
        let mut app = with_task_14(Vec::new());
        update(&mut app, Msg::OpenFailed("Onglet introuvable.".to_owned()));
        assert_eq!(app.notice(), Some("Onglet introuvable."));
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(app.notice(), None);
    }

    fn background_14() -> Session {
        Session {
            id: SessionId("110c2922-255f".to_owned()),
            job: Some(SessionId("110c2922".to_owned()).job()),
            ..Session::sample()
        }
    }

    #[test]
    fn open_on_a_background_session_shows_its_conversation() {
        let mut app = with_task_14(vec![background_14()]);
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Attach {
                job: SessionId("110c2922".to_owned()).job()
            })
        );
        assert_eq!(app.mode(), Mode::Conversation);
        assert!(matches!(
            app.conversation(),
            Some((_, Subject::Session(session))) if session.id == background_14().id
        ));
    }

    #[test]
    fn open_on_a_tab_stays_on_the_board() {
        let tab = Session {
            pid: 7,
            ..Session::sample()
        };
        let mut app = with_task_14(vec![tab]);
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Focus { pid: 7 })
        );
        assert_eq!(app.mode(), Mode::Board);
        assert!(app.conversation().is_none());
    }

    #[test]
    fn keys_of_the_conversation_go_to_it() {
        let mut app = with_task_14(vec![background_14()]);
        update(&mut app, Msg::Open(task_14()));
        let key = KeyEvent::from(ratatui::crossterm::event::KeyCode::Char('o'));
        assert_eq!(update(&mut app, Msg::Input(key)), Flow::Input(key));
    }

    #[test]
    fn a_paste_goes_to_the_conversation_only() {
        let mut app = with_task_14(vec![background_14()]);
        let paste = || Msg::Paste("bonjour".to_owned());
        assert_eq!(update(&mut app, paste()), Flow::Continue);
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(update(&mut app, paste()), Flow::Paste("bonjour".to_owned()));
    }

    #[test]
    fn the_mouse_goes_to_the_conversation_only() {
        let mut app = with_task_14(vec![background_14()]);
        let wheel = MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::ScrollUp,
            column: 3,
            row: 4,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        };
        assert_eq!(update(&mut app, Msg::Mouse(wheel)), Flow::Continue);
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(update(&mut app, Msg::Mouse(wheel)), Flow::Mouse(wheel));
    }

    #[test]
    fn detaching_goes_back_to_the_board() {
        let mut app = with_task_14(vec![background_14()]);
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(update(&mut app, Msg::Detach), Flow::Detach);
        assert_eq!(app.mode(), Mode::Board);
        assert!(app.conversation().is_none());
    }

    #[test]
    fn open_again_attaches_the_job_started_before() {
        let mut app = with_task_14(Vec::new());
        open_and_attach(&mut app);
        update(&mut app, Msg::Detach);
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Attach {
                job: SessionId("5f0c1d2e".to_owned()).job()
            })
        );
    }

    #[test]
    fn a_job_started_before_that_ended_is_resumed_not_attached() {
        let mut app = with_task_14(Vec::new());
        open_and_attach(&mut app);
        update(&mut app, Msg::Detach);
        let mut running = with_task_14(Vec::new()).projects().to_vec();
        for project in &mut running {
            project.sessions = vec![Session {
                job: Some(SessionId("5f0c1d2e".to_owned()).job()),
                ..Session::sample()
            }];
        }
        update(&mut app, Msg::Projects(running));
        update(
            &mut app,
            Msg::Projects(with_task_14(Vec::new()).projects().to_vec()),
        );
        assert!(!matches!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Attach { .. })
        ));
    }

    #[test]
    fn a_newer_tab_wins_over_the_job_started_before() {
        let mut app = with_task_14(Vec::new());
        open_and_attach(&mut app);
        update(&mut app, Msg::Detach);
        let tab = Session {
            pid: 7,
            ..Session::sample()
        };
        app.projects = Some(with_task_14(vec![tab]).projects().to_vec());
        assert_eq!(
            update(&mut app, Msg::Open(task_14())),
            Flow::Open(SessionTarget::Focus { pid: 7 })
        );
    }

    #[test]
    fn a_conversation_that_fails_to_open_goes_back_to_the_board() {
        let mut app = with_task_14(Vec::new());
        update(&mut app, Msg::Open(task_14()));
        assert_eq!(app.mode(), Mode::Conversation);
        update(&mut app, Msg::OpenFailed("claude --bg a échoué".to_owned()));
        assert_eq!(app.mode(), Mode::Board);
        assert_eq!(app.notice(), Some("claude --bg a échoué"));
    }

    /// Weathr with task #12 in `state`, the sync answered.
    fn weathr(state: TaskState) -> Vec<Project> {
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![Task::new(TaskKey::Number(TaskId(12)), "Add login", state)];
        vec![project]
    }

    /// Weathr with #12 in `state`, ⇥ run on it.
    fn launched(state: TaskState) -> anyhow::Result<App> {
        let mut app = App::new(weathr(state));
        update(&mut app, Msg::Progress(None));
        let step =
            NextStep::of(&weathr(state)[0].tasks).ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let flow = update(&mut app, Msg::Act(Action::Next(step)));
        assert!(matches!(flow, Flow::Act(_)));
        Ok(app)
    }

    fn shown(app: &App) -> Option<&Task> {
        app.open_project()?.tasks.first()
    }

    #[test]
    fn a_launched_task_shows_in_progress_at_once() -> anyhow::Result<()> {
        let app = launched(TaskState::Todo)?;
        assert_eq!(shown(&app).map(|task| task.state), Some(TaskState::Coding));
        assert!(shown(&app).is_some_and(Task::is_in_progress));
        assert!(app.is_animating());
        Ok(())
    }

    #[test]
    fn a_failed_launch_puts_its_tasks_back_with_a_notice() -> anyhow::Result<()> {
        let mut app = launched(TaskState::ToTest)?;
        let step = NextStep::of(&weathr(TaskState::ToTest)[0].tasks)
            .ok_or_else(|| anyhow::anyhow!("no next step"))?;
        update(
            &mut app,
            Msg::StepFailed {
                root: PathBuf::from("/repo/weathr"),
                step,
                why: vec!["claude --bg a échoué".to_owned()],
            },
        );
        assert_eq!(shown(&app), weathr(TaskState::ToTest)[0].tasks.first());
        assert_eq!(app.notice(), Some("claude --bg a échoué"));
        Ok(())
    }

    #[test]
    fn a_pr_refused_shows_in_the_notice() -> anyhow::Result<()> {
        let projects = weathr(TaskState::ToClose);
        let step =
            NextStep::of(&projects[0].tasks).ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let mut app = App::new(projects);
        let flow = update(
            &mut app,
            Msg::StepFailed {
                root: PathBuf::from("/repo/weathr"),
                step,
                why: vec![
                    "PR #140 non mergée : checks en échec".to_owned(),
                    "PR #141 non tentée après #140".to_owned(),
                ],
            },
        );
        assert_eq!(flow, Flow::Continue);
        assert_eq!(
            app.notice(),
            Some("PR #140 non mergée : checks en échec · PR #141 non tentée après #140")
        );
        Ok(())
    }

    /// Weathr with draft #12, its target `target`, ⇥ run on it: what the update returned.
    fn grilled(target: Option<SessionTarget>) -> anyhow::Result<(App, Flow)> {
        let mut projects = weathr(TaskState::Draft);
        projects[0].tasks[0].target = target;
        let mut app = App::new(projects);
        update(&mut app, Msg::Progress(None));
        let step = NextStep::of(&weathr(TaskState::Draft)[0].tasks)
            .ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let flow = update(&mut app, Msg::Act(Action::Next(step)));
        Ok((app, flow))
    }

    fn grill_of_12() -> SessionTarget {
        SessionTarget::Start {
            cwd: PathBuf::from("/repo/weathr"),
            prompt: Some("/wa-task #12".to_owned()),
        }
    }

    #[test]
    fn tab_on_a_draft_opens_its_grill_in_a_new_conversation() -> anyhow::Result<()> {
        let (app, flow) = grilled(None)?;
        assert_eq!(flow, Flow::Open(grill_of_12()));
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(app.conversation_task(), Some(&TaskKey::Number(TaskId(12))));
        assert_eq!(
            shown(&app).map(|task| task.state),
            Some(TaskState::Grilling)
        );
        Ok(())
    }

    #[test]
    fn a_draft_grilled_beside_a_merge_leaves_the_confirm_on_screen() -> anyhow::Result<()> {
        let mut projects = weathr(TaskState::Draft);
        let mut merged = Task::new(task_14(), "Link sessions", TaskState::ToClose);
        merged.pr = Some(crate::domain::PullRequest {
            number: 57,
            state: crate::domain::PrState::Open,
            url: String::new(),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        });
        projects[0].tasks.push(merged);
        let step =
            NextStep::of(&projects[0].tasks).ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let mut app = App::new(projects);
        update(&mut app, Msg::Progress(None));
        let flow = update(&mut app, Msg::OpenField(Purpose::Next(step)));
        assert!(matches!(flow, Flow::Act(_)), "the grill starts in the background");
        assert_eq!(app.mode(), Mode::Board);
        assert!(app.field().is_some());
        Ok(())
    }

    #[test]
    fn the_merge_confirm_pulses_on_a_quiet_board() -> anyhow::Result<()> {
        let mut projects = weathr(TaskState::ToClose);
        projects[0].tasks[0].pr = Some(crate::domain::PullRequest {
            number: 57,
            state: crate::domain::PrState::Open,
            url: String::new(),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        });
        let step =
            NextStep::of(&projects[0].tasks).ok_or_else(|| anyhow::anyhow!("no next step"))?;
        let mut app = App::new(projects);
        update(&mut app, Msg::Progress(None));
        assert!(!app.is_animating());
        update(&mut app, Msg::OpenField(Purpose::Next(step)));
        assert!(app.is_animating());
        update(&mut app, Msg::CloseField);
        assert!(!app.is_animating());
        Ok(())
    }

    #[test]
    fn tab_on_a_draft_with_a_session_still_opens_a_new_grill() -> anyhow::Result<()> {
        let (_, flow) = grilled(Some(SessionTarget::Resume {
            session: SessionId("s1".to_owned()),
            cwd: PathBuf::from("/repo/weathr"),
        }))?;
        assert_eq!(flow, Flow::Open(grill_of_12()));
        Ok(())
    }

    #[test]
    fn a_grill_that_fails_to_start_puts_the_draft_back_with_a_notice() -> anyhow::Result<()> {
        let (mut app, _) = grilled(None)?;
        update(&mut app, Msg::OpenFailed("claude --bg a échoué".to_owned()));
        assert_eq!(app.mode(), Mode::Board);
        assert_eq!(app.notice(), Some("claude --bg a échoué"));
        assert_eq!(shown(&app), weathr(TaskState::Draft)[0].tasks.first());
        Ok(())
    }

    #[test]
    fn a_grill_left_reopens_its_session() -> anyhow::Result<()> {
        let (mut app, _) = grilled(None)?;
        let job = SessionId("46d122f0".to_owned()).job();
        let attached = update(
            &mut app,
            Msg::Attached {
                target: grill_of_12(),
                job: job.clone(),
            },
        );
        assert_eq!(attached, Flow::Attach(job.clone()));
        update(&mut app, Msg::Detach);
        assert_eq!(
            update(&mut app, Msg::Open(TaskKey::Number(TaskId(12)))),
            Flow::Open(SessionTarget::Attach { job })
        );
        Ok(())
    }

    #[test]
    fn a_sync_before_the_claim_keeps_the_task_in_progress() -> anyhow::Result<()> {
        let mut app = launched(TaskState::Todo)?;
        update(&mut app, Msg::Projects(weathr(TaskState::Todo)));
        assert_eq!(shown(&app).map(|task| task.state), Some(TaskState::Coding));
        assert!(shown(&app).is_some_and(Task::is_in_progress));
        Ok(())
    }

    #[test]
    fn the_claim_hands_the_task_to_the_sync() -> anyhow::Result<()> {
        let mut app = launched(TaskState::Todo)?;
        update(&mut app, Msg::Projects(weathr(TaskState::Coding)));
        assert_eq!(shown(&app), weathr(TaskState::Coding)[0].tasks.first());
        update(&mut app, Msg::Projects(weathr(TaskState::Todo)));
        assert_eq!(shown(&app), weathr(TaskState::Todo)[0].tasks.first());
        Ok(())
    }

    #[test]
    fn a_lock_held_here_hands_the_task_to_the_sync() -> anyhow::Result<()> {
        let mut app = launched(TaskState::ToTest)?;
        let mut held = weathr(TaskState::ToTest);
        held[0].tasks[0].mark = Some(crate::domain::Mark::Working);
        update(&mut app, Msg::Projects(held.clone()));
        assert_eq!(shown(&app), held[0].tasks.first());
        update(&mut app, Msg::Projects(weathr(TaskState::ToTest)));
        assert!(!shown(&app).is_some_and(Task::is_in_progress));
        Ok(())
    }

    #[test]
    fn a_launch_unconfirmed_for_two_minutes_ends() -> anyhow::Result<()> {
        let (mut app, _) = grilled(None)?;
        let now = Instant::now();
        app.tick(now);
        assert_eq!(
            shown(&app).map(|task| task.state),
            Some(TaskState::Grilling)
        );
        let later = now + Launched::TIMEOUT;
        app.tick(later);
        assert_eq!(shown(&app), weathr(TaskState::Draft)[0].tasks.first());
        app.set_projects(weathr(TaskState::Draft), later);
        assert_eq!(shown(&app), weathr(TaskState::Draft)[0].tasks.first());
        Ok(())
    }

    #[test]
    fn a_sync_two_minutes_after_the_launch_ends_it() -> anyhow::Result<()> {
        let mut app = launched(TaskState::Todo)?;
        app.set_projects(weathr(TaskState::Todo), Instant::now() + Launched::TIMEOUT);
        assert_eq!(shown(&app), weathr(TaskState::Todo)[0].tasks.first());
        Ok(())
    }

    #[test]
    fn installs_the_newer_release_once_and_relaunches_on_it() {
        let mut app = App::new(Vec::new());
        assert_eq!(
            update(&mut app, Msg::Release(ReleaseMsg::Install)),
            Flow::Continue
        );
        update(&mut app, Msg::Progress(None));
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Found("v1.1.0".to_owned())),
        );
        assert_eq!(
            update(&mut app, Msg::Release(ReleaseMsg::Install)),
            Flow::Install("v1.1.0".to_owned())
        );
        assert_eq!(app.install_step(), Some(1));
        assert!(app.is_animating());
        assert_eq!(
            update(&mut app, Msg::Release(ReleaseMsg::Install)),
            Flow::Continue
        );
        update(&mut app, Msg::Release(ReleaseMsg::Step(2)));
        assert_eq!(app.install_step(), Some(2));
        assert_eq!(
            update(&mut app, Msg::Release(ReleaseMsg::Installed)),
            Flow::Relaunch
        );
    }

    #[test]
    fn a_failed_install_says_so_and_keeps_its_offer() {
        let mut app = App::new(Vec::new());
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Found("v1.1.0".to_owned())),
        );
        update(&mut app, Msg::Release(ReleaseMsg::Install));
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Failed(
                "mise à jour échouée : cargo install".to_owned(),
            )),
        );
        assert_eq!(app.install_step(), None);
        assert_eq!(app.notice(), Some("mise à jour échouée : cargo install"));
        assert_eq!(app.new_release(), Some("v1.1.0"));
        assert_eq!(
            update(&mut app, Msg::Release(ReleaseMsg::Install)),
            Flow::Install("v1.1.0".to_owned())
        );
        assert_eq!(app.notice(), None);
    }

    #[test]
    fn an_install_keeps_a_notice_it_did_not_cause() {
        let mut app = App::new(Vec::new());
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Found("v1.1.0".to_owned())),
        );
        update(
            &mut app,
            Msg::ActionFailed("claude --bg a échoué".to_owned()),
        );
        update(&mut app, Msg::Release(ReleaseMsg::Install));
        assert_eq!(app.notice(), Some("claude --bg a échoué"));
    }

    /// Weathr on GitHub with #42 to do, as the sync lists it.
    fn weathr_42() -> Vec<Project> {
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![Task::new(task_42(), "Add login", TaskState::Todo)];
        vec![project]
    }

    fn task_42() -> TaskKey {
        TaskKey::Number(TaskId(42))
    }

    fn shown_42(app: &App) -> Option<&Task> {
        app.projects()
            .first()?
            .tasks
            .iter()
            .find(|task| task.key == task_42())
    }

    /// The state #42 shows in, and whether it spins.
    fn state_42(app: &App) -> Option<(TaskState, bool)> {
        shown_42(app).map(|task| (task.state, task.pending.is_some()))
    }

    /// The board's answer to the change number `change` of #42, counted from 0.
    fn settled_42(change: u64, failure: Option<&str>) -> Msg {
        Msg::Settled {
            change: ChangeId(change),
            root: PathBuf::from("/repo/weathr"),
            tasks: vec![task_42()],
            failure: failure.map(str::to_owned),
        }
    }

    /// Weathr with #42 canceled by `x`, the board not answered yet, and what it was told.
    fn canceled_42() -> (App, Flow) {
        let mut app = App::new(weathr_42());
        let flow = update(
            &mut app,
            Msg::Cancel(vec![(PathBuf::from("/repo/weathr"), task_42())]),
        );
        (app, flow)
    }

    fn told(change: u64, action: Action) -> Flow {
        Flow::Acts(vec![Change {
            id: ChangeId(change),
            request: Request {
                root: PathBuf::from("/repo/weathr"),
                backend: Backend::Github,
                action,
            },
        }])
    }

    #[test]
    fn x_shows_the_task_canceled_and_spinning_before_the_board_answers() {
        let (app, flow) = canceled_42();
        assert_eq!(state_42(&app), Some((TaskState::Canceled, true)));
        assert!(app.is_animating());
        assert_eq!(flow, told(0, Action::Cancel { tasks: vec![task_42()] }));
    }

    #[test]
    fn a_sync_before_the_answer_keeps_the_task_canceled() {
        let (mut app, _) = canceled_42();
        update(&mut app, Msg::Projects(weathr_42()));
        assert_eq!(state_42(&app), Some((TaskState::Canceled, true)));
    }

    #[test]
    fn a_cancel_the_board_agrees_to_says_nothing_and_stops_spinning() {
        let (mut app, _) = canceled_42();
        update(&mut app, settled_42(0, None));
        assert_eq!(state_42(&app), Some((TaskState::Canceled, false)));
        assert_eq!(app.notice(), None);
        // A board lists no canceled task.
        let mut synced = weathr_42();
        synced[0].tasks.clear();
        update(&mut app, Msg::Projects(synced));
        assert_eq!(state_42(&app), None);
    }

    #[test]
    fn a_cancel_the_board_refuses_puts_the_task_back_and_says_why() {
        let (mut app, _) = canceled_42();
        update(&mut app, settled_42(0, Some("gh injoignable")));
        assert_eq!(state_42(&app), Some((TaskState::Todo, false)));
        assert_eq!(app.notice(), Some("#42 : gh injoignable"));
        assert_eq!(update(&mut app, Msg::Undo), Flow::Continue);
        assert_eq!(app.notice(), Some(NOTHING_TO_UNDO));
    }

    #[test]
    fn u_puts_a_canceled_task_back_and_r_cancels_it_again() {
        let (mut app, _) = canceled_42();
        update(&mut app, settled_42(0, None));
        let mut synced = weathr_42();
        synced[0].tasks.clear();
        update(&mut app, Msg::Projects(synced));

        let flow = update(&mut app, Msg::Undo);
        assert_eq!(state_42(&app), Some((TaskState::Todo, true)));
        assert_eq!(
            flow,
            told(
                1,
                Action::Restore {
                    tasks: vec![(task_42(), TaskState::Todo)]
                }
            )
        );
        update(&mut app, settled_42(1, None));
        update(&mut app, Msg::Projects(weathr_42()));
        assert_eq!(state_42(&app), Some((TaskState::Todo, false)));

        let flow = update(&mut app, Msg::Redo);
        assert_eq!(state_42(&app), Some((TaskState::Canceled, true)));
        assert_eq!(flow, told(2, Action::Cancel { tasks: vec![task_42()] }));
        assert_eq!(update(&mut app, Msg::Redo), Flow::Continue);
        assert_eq!(app.notice(), Some(NOTHING_TO_REDO));
    }

    #[test]
    fn an_undo_the_board_refuses_can_be_tried_again() {
        let (mut app, _) = canceled_42();
        update(&mut app, settled_42(0, None));
        update(&mut app, Msg::Undo);
        update(&mut app, settled_42(1, Some("gh injoignable")));
        assert_eq!(state_42(&app).map(|(state, _)| state), Some(TaskState::Canceled));
        assert_ne!(update(&mut app, Msg::Undo), Flow::Continue);
    }

    #[test]
    fn the_answer_to_a_cancel_leaves_the_undo_after_it_spinning() {
        let (mut app, _) = canceled_42();
        update(&mut app, Msg::Undo);
        update(&mut app, settled_42(0, None));
        assert_eq!(state_42(&app), Some((TaskState::Todo, true)));
        update(&mut app, settled_42(1, Some("gh injoignable")));
        assert_eq!(
            state_42(&app).map(|(state, _)| state),
            Some(TaskState::Canceled),
            "the board canceled it and refused to put it back"
        );
    }

    #[test]
    fn a_cancel_refused_after_its_undo_leaves_the_task_as_it_really_is() {
        let (mut app, _) = canceled_42();
        update(&mut app, Msg::Undo);
        update(&mut app, settled_42(0, Some("gh injoignable")));
        assert_eq!(state_42(&app), Some((TaskState::Todo, true)));
        update(&mut app, settled_42(1, Some("gh injoignable")));
        assert_eq!(state_42(&app), Some((TaskState::Todo, false)));
        assert_eq!(update(&mut app, Msg::Redo), Flow::Continue);
        assert_eq!(app.notice(), Some(NOTHING_TO_REDO));
    }

    #[test]
    fn each_canceled_task_settles_on_its_own_and_only_the_refused_one_goes_back() {
        let key = |number| TaskKey::Number(TaskId(number));
        let root = PathBuf::from("/repo/weathr");
        let mut projects = weathr_42();
        projects[0]
            .tasks
            .push(Task::new(key(43), "Add logout", TaskState::ToTest));
        let mut app = App::new(projects);
        let picked = vec![(root.clone(), key(42)), (root.clone(), key(43))];
        let Flow::Acts(changes) = update(&mut app, Msg::Cancel(picked)) else {
            panic!("a cancel goes to the board");
        };
        assert_eq!(changes.len(), 2);
        update(&mut app, settled_42(0, None));
        let shown = |app: &App, number| {
            let tasks = &app.projects()[0].tasks;
            let task = tasks.iter().find(|task| task.key == key(number));
            task.map(|task| (task.state, task.pending.is_some()))
        };
        assert_eq!(shown(&app, 42), Some((TaskState::Canceled, false)));
        assert_eq!(shown(&app, 43), Some((TaskState::Canceled, true)));
        update(
            &mut app,
            Msg::Settled {
                change: ChangeId(0),
                root,
                tasks: vec![key(43)],
                failure: Some("gh injoignable".to_owned()),
            },
        );
        assert_eq!(shown(&app, 42), Some((TaskState::Canceled, false)));
        assert_eq!(shown(&app, 43), Some((TaskState::ToTest, false)));
        assert_eq!(app.notice(), Some("#43 : gh injoignable"));
        update(&mut app, Msg::Undo);
        assert_eq!(shown(&app, 42), Some((TaskState::Todo, true)));
        assert_eq!(shown(&app, 43), Some((TaskState::ToTest, false)));
    }

    #[test]
    fn a_task_canceled_just_after_its_launch_goes_back_to_what_it_was() -> anyhow::Result<()> {
        let mut app = launched(TaskState::Todo)?;
        let root = PathBuf::from("/repo/weathr");
        let key = TaskKey::Number(TaskId(12));
        update(&mut app, Msg::Cancel(vec![(root, key)]));
        // Its launch expires without drawing it again.
        app.end_launches(|_, _| true);
        assert_eq!(shown(&app).map(|task| task.state), Some(TaskState::Canceled));
        update(&mut app, Msg::Undo);
        assert_eq!(shown(&app).map(|task| task.state), Some(TaskState::Todo));
        assert!(!shown(&app).is_some_and(Task::is_in_progress));
        Ok(())
    }

    #[test]
    fn undoing_a_cancel_takes_its_workspace_out_of_the_archive() {
        let mut app = weathr_42_in_w16();
        update(
            &mut app,
            Msg::Cancel(vec![(PathBuf::from("/repo/weathr"), task_42())]),
        );
        app.workspaces
            .ahead(Reversible::Archive(vec![WorkspaceId("W16".to_owned())]).journal());
        assert!(app.inbox().iter().all(|listed| listed.workspace.id.0 != "W16"));
        update(&mut app, Msg::Undo);
        assert!(app.inbox().iter().any(|listed| listed.workspace.id.0 == "W16"));
    }

    /// Weathr on GitHub with #42 to do in the workspace W16, and W17 beside it.
    fn weathr_42_in_w16() -> App {
        let journal = [
            r#"{"event":"launch","ws":"W16","kind":"Code","command":"/wa-code #42","project":"/repo/weathr"}"#,
            r#"{"event":"claim","ws":"W16","task":42,"from":"todo","to":"todo"}"#,
            r#"{"event":"launch","ws":"W17","kind":"Request","command":"","project":"/repo/weathr"}"#,
        ];
        let mut app = App::new(weathr_42());
        update(&mut app, Msg::Workspaces(Workspaces::fold(&journal.join("\n"))));
        app
    }

    fn holder_42(app: &App) -> Option<&str> {
        app.workspaces
            .holder(Path::new("/repo/weathr"), &task_42())
            .map(|id| id.0.as_str())
    }

    #[test]
    fn m_moves_a_task_to_another_workspace_at_once_and_u_brings_it_back() {
        let mut app = weathr_42_in_w16();
        let w17 = WorkspaceId("W17".to_owned());
        let flow = update(
            &mut app,
            Msg::MoveTasks(vec![(PathBuf::from("/repo/weathr"), task_42())], Some(w17)),
        );
        assert!(matches!(flow, Flow::Journal(Reversible::Move(_))));
        assert_eq!(holder_42(&app), Some("W17"));
        update(&mut app, Msg::Undo);
        assert_eq!(holder_42(&app), Some("W16"));
        update(&mut app, Msg::Redo);
        assert_eq!(holder_42(&app), Some("W17"));
    }

    #[test]
    fn a_move_the_journal_refuses_goes_back_and_says_why() {
        let mut app = weathr_42_in_w16();
        let Flow::Journal(moved) = update(
            &mut app,
            Msg::MoveTasks(vec![(PathBuf::from("/repo/weathr"), task_42())], None),
        ) else {
            panic!("a move writes the journal");
        };
        assert_eq!(holder_42(&app), None);
        update(&mut app, Msg::JournalFailed(moved, "disque plein".to_owned()));
        assert_eq!(holder_42(&app), Some("W16"));
        assert_eq!(app.notice(), Some("disque plein"));
    }
}
