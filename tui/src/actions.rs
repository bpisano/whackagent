//! What the user asks the TUI to do outside it: bring a session's tab to the front, or attach
//! its background job inside the TUI, started first when none runs; or act on tasks, through a
//! skill in a background Claude session, the plugin's board script, or a write to the task
//! files of a project without board; or install a newer whackagent release. Run from the event
//! loop on an update's result, never from a widget; actions on tasks and the install on a worker
//! thread.

mod action;
mod background;
mod board_queue;
mod install_release;
mod open_session;
mod set_aside;
mod task_files;
mod terminal_tab;
mod workspace_launcher;

pub use action::Action;
pub use board_queue::{Answer, BoardQueue};
pub use install_release::{INSTALL_STEPS, InstallError, InstallStep, ReleaseInstaller};
pub use open_session::{OpenError, attach, background_job};
pub use set_aside::SetAside;
pub use task_files::{TaskFileError, TaskFiles, TaskFilesError};
pub use terminal_tab::FocusError;
pub use workspace_launcher::{LaunchError, WorkspaceLauncher};

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    domain::{
        Backend, ChangeId, JobId, JournalEvent, Launch, NextStep, TaskId, TaskKey, TaskState,
    },
    sources::{
        BoardScript, Checkouts, ConfigError, Copies, FilesSource, Git, JournalError, PluginRoots,
        PrBranches, ProjectConfig, PullRequests, RunError, Runner, SourceError,
    },
};
use set_aside::{Hold, close_reason, listed, notes, reason, task_of};

/// Why the TUI releases a lock, as the board's comment says it.
const RELEASE_REASON: &str = "released from the TUI";
/// Why the TUI cancels a task, as the board's comment and the task file say it.
const CANCEL_REASON: &str = "canceled from the TUI";
/// The skill that writes a project's whackagent config.
pub(crate) const SETUP: &str = "/wa-setup";
/// The skill that brings a project to the installed plugin version.
const UPDATE: &str = "/wa-update";
/// The command that prints today's local date.
const DATE_COMMAND: &str = "date";
/// The format it prints it in: `YYYY-MM-DD`.
const DATE_FORMAT: &str = "+%Y-%m-%d";
/// How many merged pull requests a stack is followed down, past which the base is kept: a
/// cycle of branches would loop forever.
const STACK_DEPTH: usize = 8;

/// An action on the project checked out at `root`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The project's main checkout, where every command runs.
    pub root: PathBuf,
    /// Where its task states live.
    pub backend: Backend,
    /// What to do.
    pub action: Action,
}

/// A request changing tasks the screen already shows changed: its answer settles `id` only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The change it belongs to.
    pub id: ChangeId,
    /// What to run.
    pub request: Request,
}

/// An action that didn't go through.
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    /// The project's board has no script: the plugin wasn't found.
    #[error("script du board introuvable")]
    NoBoard,
    /// The merge pass left pull requests unmerged, the others merged.
    #[error("{}", listed(.aside, .unlaunched.as_ref()))]
    SetAside {
        /// The pull requests left unmerged, in merge order.
        aside: Vec<SetAside>,
        /// Why the `/wa-close` resolving them didn't start, when it didn't.
        unlaunched: Option<LaunchError>,
    },
    /// Task files left as they were.
    #[error(transparent)]
    TaskFiles(#[from] TaskFilesError),
    /// A command failed.
    #[error(transparent)]
    Run(#[from] RunError),
    /// A session's workspace could not be written.
    #[error("journal des workspaces : {0}")]
    Journal(#[from] JournalError),
    /// The project's config can't be read.
    #[error(transparent)]
    Config(#[from] ConfigError),
}

impl ActionError {
    /// What the user hears about it, part by part: each pull request the merge pass held, the
    /// ones sent to a `/wa-close` that started left out; else why it failed.
    #[must_use]
    pub fn notes(&self) -> Vec<String> {
        match self {
            Self::SetAside { aside, unlaunched } => notes(aside, unlaunched.as_ref()),
            other => vec![other.to_string()],
        }
    }
}

impl From<LaunchError> for ActionError {
    fn from(error: LaunchError) -> Self {
        match error {
            LaunchError::Journal(error) => Self::Journal(error),
            LaunchError::Run(error) => Self::Run(error),
        }
    }
}

/// Runs actions with real or fake processes.
#[derive(Clone)]
pub struct Actions {
    runner: Arc<dyn Runner>,
    plugins: PluginRoots,
    launcher: WorkspaceLauncher,
}

impl Actions {
    /// Runs through `runner`, each project's board script taken from its folder in `plugins`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>, plugins: PluginRoots) -> Self {
        Self {
            runner,
            plugins,
            launcher: WorkspaceLauncher::default(),
        }
    }

    /// The same, its sessions started in workspaces by `launcher`.
    #[must_use]
    pub fn with_launcher(self, launcher: WorkspaceLauncher) -> Self {
        Self { launcher, ..self }
    }

    /// The same, knowing the `busy` jobs, whose workspaces are never absorbed.
    #[must_use]
    pub fn seeing(&self, busy: BTreeSet<JobId>) -> Self {
        self.clone().with_launcher(self.launcher.seeing(busy))
    }

    /// What starts its sessions in workspaces.
    #[must_use]
    pub const fn launcher(&self) -> &WorkspaceLauncher {
        &self.launcher
    }

    /// Runs `request`, one command per task when the command takes one. Stops at the first
    /// failure, except a pull request not merged: it is set aside with the ones stacked on it,
    /// the others still merge. Task files are the other exception: one that can't change leaves
    /// the others going. The background job it started, when it started a single one.
    ///
    /// # Errors
    /// [`ActionError::NoBoard`] for a board change without a script, [`ActionError::SetAside`]
    /// when pull requests were left unmerged, [`ActionError::TaskFiles`] naming the task files
    /// left as they were, [`ActionError::Run`] when another command fails.
    pub fn run(&self, request: &Request) -> Result<Option<JobId>, ActionError> {
        let ran = self.carry_out(request);
        // The change went through or not whatever the journal says: best effort, as for the
        // board scripts.
        self.launcher
            .note(journaled(request, ran.is_ok()))
            .ok();
        ran
    }

    fn carry_out(&self, request: &Request) -> Result<Option<JobId>, ActionError> {
        let root = request.root.as_path();
        let job = match &request.action {
            Action::SetSprint { tasks, sprint } => {
                if request.backend.has_board() {
                    let board = self.board(request.backend, root)?;
                    numbers(tasks).try_for_each(|task| board.set_sprint(task, sprint, root))?;
                } else {
                    self.task_files(root)?.set_sprint(tasks, sprint)?;
                }
                None
            }
            Action::Cancel { tasks } => {
                if request.backend.has_board() {
                    let board = self.board(request.backend, root)?;
                    numbers(tasks).try_for_each(|task| board.cancel(task, CANCEL_REASON, root))?;
                } else {
                    let today = self
                        .runner
                        .run(Path::new(DATE_COMMAND), &[DATE_FORMAT], root)?;
                    self.task_files(root)?
                        .cancel(tasks, CANCEL_REASON, today.trim())?;
                }
                None
            }
            Action::Restore { tasks } => {
                if request.backend.has_board() {
                    let board = self.board(request.backend, root)?;
                    tasks
                        .iter()
                        .filter_map(|(task, state)| match task {
                            TaskKey::Number(id) => Some((*id, *state)),
                            TaskKey::Slug(_) => None,
                        })
                        .try_for_each(|(task, state)| board.restore(task, state, root))?;
                } else {
                    self.task_files(root)?.restore(tasks)?;
                }
                None
            }
            Action::Release { task, phase } => {
                self.board(request.backend, root)?
                    .release(*task, *phase, RELEASE_REASON, root)?;
                None
            }
            Action::Next(step) => self.next(step, root)?,
            Action::Update => self.launch(UPDATE, &[], root)?,
            Action::Stop(job) => {
                background::stop(&*self.runner, job, root)?;
                None
            }
        };
        Ok(job)
    }

    /// Starts the sessions of `step`, then merges its pull requests. The background job it
    /// started, when it started a single one.
    ///
    /// # Errors
    /// [`ActionError::SetAside`] when pull requests were left unmerged, [`ActionError::Run`]
    /// when a session doesn't start.
    fn next(&self, step: &NextStep, root: &Path) -> Result<Option<JobId>, ActionError> {
        let mut jobs = step
            .launches()
            .iter()
            .map(|launch| self.launch(&launch.to_string(), launch.tasks(), root))
            .collect::<Result<Vec<_>, _>>()?;
        self.merge_all(step.merges(), root)?;
        Ok(if jobs.len() == 1 {
            jobs.pop().flatten()
        } else {
            None
        })
    }

    /// The board script of the `backend` project at `root`, from its plugin folder as installed
    /// now.
    fn board(&self, backend: Backend, root: &Path) -> Result<BoardScript, ActionError> {
        let plugin_root = self.plugins.root_for(root).ok_or(ActionError::NoBoard)?;
        BoardScript::of(Arc::clone(&self.runner), &plugin_root, backend).ok_or(ActionError::NoBoard)
    }

    /// Merges `prs` in order, each with a merge commit: a squash would break the ones stacked on
    /// it. A PR stacked on a task branch already merged, in this run or before, still targets
    /// it: it is moved onto the branch that one landed on first, else it would never reach it.
    ///
    /// A PR `gh` refuses is set aside with every one stacked on it. One refused for a conflict
    /// has its task, and the tasks stacked on it, sent to one `/wa-close` at the end, blocker
    /// first, what held them after; any other refusal is only reported. A PR whose branches
    /// `gh` doesn't give stops the pass: the ones after it might be stacked on it, they are set
    /// aside unmerged.
    fn merge_all(&self, prs: &[u32], root: &Path) -> Result<(), ActionError> {
        if prs.is_empty() {
            return Ok(());
        }
        let prefix = ProjectConfig::branch_prefix_of(root)?;
        let pull_requests = PullRequests::new(Arc::clone(&self.runner));
        let mut landed: Vec<PrBranches> = Vec::with_capacity(prs.len());
        let mut aside: Vec<SetAside> = Vec::new();
        for (at, &pr) in prs.iter().enumerate() {
            let mut branches = match pull_requests.branches(pr, root) {
                Ok(branches) => branches,
                Err(error) => {
                    aside.push(SetAside {
                        pr,
                        head: None,
                        hold: Hold::Refused(reason(error)),
                        task: None,
                        close: false,
                    });
                    aside.extend(prs[at + 1..].iter().map(|&next| SetAside {
                        pr: next,
                        head: None,
                        hold: Hold::Unreached(pr),
                        task: None,
                        close: false,
                    }));
                    break;
                }
            };
            let task = task_of(&branches.head_ref_name, &prefix);
            let head = Some(branches.head_ref_name.clone());
            let below = aside
                .iter()
                .find(|below| below.head.as_ref() == Some(&branches.base_ref_name));
            if let Some(below) = below {
                let close = below.close;
                aside.push(SetAside {
                    pr,
                    head,
                    hold: Hold::Stacked(below.pr),
                    close: close && task.is_some(),
                    task,
                });
                continue;
            }
            let landing = live_base(
                &pull_requests,
                &branches.base_ref_name,
                &prefix,
                &landed,
                root,
            )
            .and_then(|base| {
                if base != branches.base_ref_name {
                    pull_requests.retarget(pr, &base, root)?;
                    branches.base_ref_name = base;
                }
                pull_requests.merge(pr, root)
            });
            match landing {
                Ok(()) => landed.push(branches),
                // A failed mergeability check leaves the refusal reported as `gh` gave it.
                Err(_) if pull_requests.is_conflicting(pr, root).unwrap_or(false) => {
                    aside.push(SetAside {
                        pr,
                        head,
                        hold: Hold::Conflict,
                        close: task.is_some(),
                        task,
                    });
                }
                Err(error) => aside.push(SetAside {
                    pr,
                    head,
                    hold: Hold::Refused(reason(error)),
                    task,
                    close: false,
                }),
            }
        }
        let resolved: Vec<TaskKey> = aside.iter().filter_map(SetAside::closed).cloned().collect();
        let unlaunched = if resolved.is_empty() {
            None
        } else {
            let close = Launch::Close(resolved);
            let command = format!("{close} {}", close_reason(&aside));
            self.launch(&command, close.tasks(), root).err()
        };
        if aside.is_empty() {
            Ok(())
        } else {
            Err(ActionError::SetAside { aside, unlaunched })
        }
    }

    /// The task files of the `files` project at `root`, where its config puts them, read in
    /// every checkout as its board reads them.
    fn task_files(&self, root: &Path) -> Result<TaskFiles, ConfigError> {
        let config = ProjectConfig::of(root)?;
        let backlog = config.backlog_in(root);
        // Outside git, the main checkout alone holds the task files.
        let checkouts = Git::new(Arc::clone(&self.runner))
            .checkouts(root)
            .unwrap_or_else(|_| Checkouts::main_only(root.to_path_buf()));
        let source = FilesSource::new(config.tasks, config.branch_prefix, Copies::Everywhere);
        Ok(TaskFiles::new(source, checkouts, backlog))
    }

    /// Starts `command` on `tasks` in a background session and a workspace of its own, to
    /// attach it from the sessions panel. Its job, when `claude --bg` named it.
    fn launch(
        &self,
        command: &str,
        tasks: &[TaskKey],
        root: &Path,
    ) -> Result<Option<JobId>, LaunchError> {
        self.launcher
            .start(root, command, tasks, |workspace| {
                background::start(self.runner.as_ref(), command, root, workspace)
            })
            .map(|printed| background::job_of(&printed))
    }
}

/// Where a pull request based on `base` should land: down the stack past every task branch,
/// starting with `prefix`, already merged, the ones of `landed` as they landed. Any other
/// branch is where it lands: `main`, `develop` or a sprint's are merged on into others without
/// being done with.
fn live_base(
    pull_requests: &PullRequests,
    base: &str,
    prefix: &str,
    landed: &[PrBranches],
    root: &Path,
) -> Result<String, SourceError> {
    let mut base = base.to_owned();
    for _ in 0..STACK_DEPTH {
        if !base.starts_with(prefix) {
            break;
        }
        if let Some(below) = landed.iter().find(|below| below.head_ref_name == base) {
            return Ok(below.base_ref_name.clone());
        }
        match pull_requests.merged_base(&base, root)? {
            Some(below) => base = below,
            None => break,
        }
    }
    Ok(base)
}

/// The journal lines telling how `request` ended, `went_through` or not: the new task states of
/// a project without a board script, which journals its own, and a task not put back.
fn journaled(request: &Request, went_through: bool) -> Vec<JournalEvent> {
    let root = request.root.as_path();
    let has_board = request.backend.has_board();
    match &request.action {
        Action::Restore { tasks } if !went_through => tasks
            .iter()
            .map(|(task, _)| JournalEvent::restore_refused(root, task))
            .collect(),
        Action::Restore { tasks } if !has_board => tasks
            .iter()
            .map(|(task, state)| JournalEvent::put_in(root, task, *state))
            .collect(),
        Action::Cancel { tasks } if went_through && !has_board => tasks
            .iter()
            .map(|task| JournalEvent::put_in(root, task, TaskState::Canceled))
            .collect(),
        _ => Vec::new(),
    }
}

/// The numbers of `tasks`: the only ones a board script knows.
fn numbers(tasks: &[TaskKey]) -> impl Iterator<Item = TaskId> + '_ {
    tasks.iter().filter_map(|task| match task {
        TaskKey::Number(id) => Some(*id),
        TaskKey::Slug(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use std::{
        fmt::Write,
        sync::atomic::{AtomicBool, Ordering},
        time::SystemTime,
    };

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::{
        app::{App, Flow, update},
        domain::{
            Holder, Lock, LockPhase, Mark, NextStep, PrState, Project, PullRequest, Task, TaskId,
            TaskKey, TaskState,
        },
        screens::ActiveScreen,
        sources::testing::{FakeRunner, plugin_folder},
    };

    /// The plugin at `/plugin` for every project.
    fn fixed_plugin() -> PluginRoots {
        PluginRoots::new(
            Some(PathBuf::from("/plugin")),
            PathBuf::from("/nowhere/.claude"),
        )
    }

    /// No plugin folder anywhere.
    fn no_plugin() -> PluginRoots {
        PluginRoots::new(None, PathBuf::from("/nowhere/.claude"))
    }

    fn task(number: u32, title: &str) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, TaskState::Todo)
    }

    fn weathr() -> App {
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![
            task(12, "Ajouter la connexion"),
            task(13, "Ajouter la déconnexion"),
            task(14, "Changer le mot de passe"),
        ];
        App::new(vec![project])
    }

    fn typed(text: &str) -> Vec<KeyCode> {
        text.chars().map(KeyCode::Char).collect()
    }

    /// Presses `keys` in order, and the requests the board hands to the event loop.
    fn press(app: &mut App, keys: &[KeyCode]) -> Vec<Request> {
        let mut requests = Vec::new();
        for &code in keys {
            let key = KeyEvent::new(code, KeyModifiers::NONE);
            let Some(msg) = ActiveScreen::new(app).on_key(key) else {
                continue;
            };
            match update(app, msg) {
                Flow::Act(request) => requests.push(request),
                Flow::Acts(changes) => {
                    requests.extend(changes.into_iter().map(|change| change.request));
                }
                _ => {}
            }
        }
        requests
    }

    /// What `gh` prints for `command`: PR #57 from `wa/41-login` onto `main`, #58 stacked on
    /// it, no merged PR from any branch, every PR mergeable. Every other command prints `{}`.
    fn github(command: &str) -> String {
        let printed = match command {
            "gh pr view 57 --json headRefName,baseRefName" => {
                r#"{"headRefName":"wa/41-login","baseRefName":"main"}"#
            }
            "gh pr view 58 --json headRefName,baseRefName" => {
                r#"{"headRefName":"wa/42-logout","baseRefName":"wa/41-login"}"#
            }
            _ if command.starts_with("gh pr list") => "[]",
            _ if command.ends_with("--json mergeable") => r#"{"mergeable":"MERGEABLE"}"#,
            _ => "{}",
        };
        printed.to_owned()
    }

    /// The commands `requests` run, as `program args @ cwd`.
    fn commands(requests: &[Request]) -> anyhow::Result<Vec<String>> {
        let runner = Arc::new(FakeRunner::with(|command| Ok(github(command))));
        let actions = Actions::new(runner.clone(), fixed_plugin());
        for request in requests {
            actions.run(request)?;
        }
        Ok(runner.calls())
    }

    const SPACE: KeyCode = KeyCode::Char(' ');
    const DOWN: KeyCode = KeyCode::Char('j');

    #[test]
    fn three_picked_tasks_go_to_the_typed_sprint() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut keys = vec![SPACE, DOWN, SPACE, DOWN, SPACE, KeyCode::Char('s')];
        keys.extend(typed("Login"));
        keys.push(KeyCode::Enter);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            [12, 13, 14].map(|number| format!(
                "/plugin/scripts/github-board set-field {number} sprint Login @ /repo/weathr"
            ))
        );
        assert_eq!((app.field(), app.selection()), (None, None));
        Ok(())
    }

    #[test]
    fn x_cancels_the_cursor_task_with_no_reason_asked() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[KeyCode::Char('x')]);
        assert_eq!(
            commands(&requests)?,
            ["/plugin/scripts/github-board cancel 12 --reason canceled from the TUI @ /repo/weathr"]
        );
        assert_eq!(app.field(), None);
        Ok(())
    }

    #[test]
    fn a_restore_puts_the_task_back_and_reopens_its_issue() -> anyhow::Result<()> {
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Restore {
                tasks: vec![(TaskKey::Number(TaskId(12)), TaskState::Todo)],
            },
        };
        assert_eq!(
            commands(&[request])?,
            ["/plugin/scripts/github-board set-state 12 todo --reopen @ /repo/weathr"]
        );
        Ok(())
    }

    /// Weathr on GitHub, task 12 locked in coding by alice, marked by `mark`.
    fn locked_by_alice(mark: fn(Holder) -> Mark) -> App {
        let holder = Holder {
            agent: "alice-mbp:/Users/alice/weathr".to_owned(),
            since: SystemTime::UNIX_EPOCH,
        };
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: holder.clone(),
            }),
            mark: Some(mark(holder)),
            ..task(12, "Ajouter la connexion")
        }];
        App::new(vec![project])
    }

    #[test]
    fn a_confirmed_release_frees_the_orphan_lock() -> anyhow::Result<()> {
        let mut app = locked_by_alice(Mark::Orphan);
        let requests = press(&mut app, &[KeyCode::Char('R'), KeyCode::Enter]);
        assert_eq!(
            commands(&requests)?,
            [
                "/plugin/scripts/github-board release 12 coding --reason released from the TUI @ /repo/weathr"
            ]
        );
        Ok(())
    }

    #[test]
    fn r_on_a_lock_still_fresh_releases_nothing() {
        let mut app = locked_by_alice(Mark::Held);
        let requests = press(&mut app, &[KeyCode::Char('R'), KeyCode::Enter]);
        assert_eq!((requests, app.field()), (Vec::new(), None));
    }

    /// Weathr on GitHub with `tasks`.
    fn weathr_with(tasks: Vec<Task>) -> App {
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = tasks;
        App::new(vec![project])
    }

    /// Task `number` in `state`.
    fn in_state(number: u32, state: TaskState) -> Task {
        Task::new(
            TaskKey::Number(TaskId(number)),
            "Ajouter la connexion",
            state,
        )
    }

    /// Task `number` to close, its PR `pr` open.
    fn to_close(number: u32, pr: u32) -> Task {
        Task {
            pr: Some(PullRequest {
                number: pr,
                state: PrState::Open,
                url: format!("https://github.com/acme/weathr/pull/{pr}"),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..in_state(number, TaskState::ToClose)
        }
    }

    /// Task #41 to close with PR #57, and #42 stacked on it with PR #58, both picked.
    fn stacked_pair() -> App {
        let stacked = Task {
            blockers: vec!["#41".to_owned()],
            ..to_close(42, 58)
        };
        weathr_with(vec![to_close(41, 57), stacked])
    }

    #[test]
    fn tab_codes_the_task_to_do_under_the_cursor() -> anyhow::Result<()> {
        let mut app = weathr();
        let requests = press(&mut app, &[DOWN, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-autopilot #13 @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn tab_closes_a_task_to_test() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![in_state(12, TaskState::ToTest)]);
        let requests = press(&mut app, &[KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-close #12 @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn tab_on_a_draft_opens_its_grill() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![in_state(12, TaskState::Draft)]);
        let key = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        let flow = ActiveScreen::new(&app)
            .on_key(key)
            .map(|msg| update(&mut app, msg));
        let Some(Flow::Open(target)) = flow else {
            anyhow::bail!("⇥ opened nothing: {flow:?}");
        };
        let runner = FakeRunner::answering("claude attach 46d122f0\n");
        background_job(&target, &[], &WorkspaceLauncher::default(), &runner)?;
        assert_eq!(
            runner.calls(),
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-task #12 @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn tab_on_picked_drafts_grills_each_in_the_background() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![
            in_state(12, TaskState::Draft),
            in_state(13, TaskState::Draft),
        ]);
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-task #12 @ /repo/weathr"#,
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-task #13 @ /repo/weathr"#,
            ]
        );
        assert_eq!(app.mode(), crate::app::Mode::Board);
        Ok(())
    }

    #[test]
    fn tab_on_a_draft_picked_with_a_task_to_do_runs_both_in_the_background() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![
            in_state(12, TaskState::Draft),
            in_state(13, TaskState::Todo),
        ]);
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-task #12 @ /repo/weathr"#,
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-autopilot #13 @ /repo/weathr"#,
            ]
        );
        assert_eq!(app.mode(), crate::app::Mode::Board);
        Ok(())
    }

    #[test]
    fn tab_on_a_mixed_selection_starts_each_group_without_confirm() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![
            in_state(42, TaskState::Todo),
            in_state(43, TaskState::Todo),
            in_state(44, TaskState::ToTest),
        ]);
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, DOWN, SPACE, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-autopilot #42,#43 @ /repo/weathr"#,
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-close #44 @ /repo/weathr"#,
            ]
        );
        assert_eq!((app.field(), app.selection()), (None, None));
        Ok(())
    }

    #[test]
    fn tab_leaves_a_picked_task_in_progress_alone() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![
            in_state(12, TaskState::Todo),
            in_state(13, TaskState::Coding),
        ]);
        let requests = press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-autopilot #12 @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn tab_does_nothing_on_a_task_in_progress() {
        let mut app = weathr_with(vec![in_state(12, TaskState::Coding)]);
        assert_eq!(press(&mut app, &[KeyCode::Tab]), Vec::new());
        assert_eq!(app.field(), None);
    }

    #[test]
    fn tab_again_on_a_launched_task_launches_nothing() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![in_state(12, TaskState::Todo)]);
        let requests = press(&mut app, &[KeyCode::Tab, KeyCode::Tab]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-autopilot #12 @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn a_merge_waits_for_its_confirm() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![to_close(41, 57)]);
        assert_eq!(press(&mut app, &[KeyCode::Tab, KeyCode::Esc]), Vec::new());
        assert_eq!(app.field(), None);
        let requests = press(&mut app, &[KeyCode::Tab, KeyCode::Enter]);
        assert_eq!(
            commands(&requests)?,
            [
                "gh pr view 57 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 57 --merge @ /repo/weathr",
            ]
        );
        assert!(
            requests
                .iter()
                .all(|request| request.action.changes_board())
        );
        Ok(())
    }

    #[test]
    fn stacked_prs_merge_blocker_first_onto_its_base() -> anyhow::Result<()> {
        let mut app = stacked_pair();
        let requests = press(
            &mut app,
            &[SPACE, DOWN, SPACE, KeyCode::Tab, KeyCode::Enter],
        );
        assert_eq!(
            commands(&requests)?,
            [
                "gh pr view 57 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 57 --merge @ /repo/weathr",
                "gh pr view 58 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr edit 58 --base main @ /repo/weathr",
                "gh pr merge 58 --merge @ /repo/weathr",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_pr_stacked_on_one_merged_before_lands_on_its_base() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![Task {
            blockers: vec!["#41".to_owned()],
            ..to_close(42, 58)
        }]);
        let requests = press(&mut app, &[KeyCode::Tab, KeyCode::Enter]);
        let runner = Arc::new(FakeRunner::with(|command| {
            Ok(if command.starts_with("gh pr list --head wa/41-login") {
                r#"[{"baseRefName":"main"}]"#.to_owned()
            } else {
                github(command)
            })
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        for request in &requests {
            actions.run(request)?;
        }
        assert_eq!(
            runner.calls(),
            [
                "gh pr view 58 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr list --head wa/41-login --state merged --json baseRefName @ /repo/weathr",
                "gh pr edit 58 --base main @ /repo/weathr",
                "gh pr merge 58 --merge @ /repo/weathr",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_pr_onto_a_branch_not_a_task_one_stays_there() -> anyhow::Result<()> {
        let mut app = weathr_with(vec![to_close(41, 57)]);
        let requests = press(&mut app, &[KeyCode::Tab, KeyCode::Enter]);
        let runner = Arc::new(FakeRunner::with(|command| {
            Ok(if command.starts_with("gh pr list") {
                r#"[{"baseRefName":"release"}]"#.to_owned()
            } else {
                github(command)
            })
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        for request in &requests {
            actions.run(request)?;
        }
        assert_eq!(
            runner.calls(),
            [
                "gh pr view 57 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 57 --merge @ /repo/weathr",
            ]
        );
        Ok(())
    }

    /// Tasks #41, #43, #44 to close with PRs #57, #59, #60 onto `main`, and #45 with PR #61
    /// stacked on #43, all picked and merged. `gh` refuses to merge #59 with `refusal`, then
    /// says it is `mergeable`; `claude` fails when `close_fails`. The errors and the commands
    /// run.
    fn merge_with_59_refused(
        refusal: &'static str,
        mergeable: &'static str,
        close_fails: bool,
    ) -> (Vec<ActionError>, Vec<String>) {
        let stacked = Task {
            blockers: vec!["#43".to_owned()],
            ..to_close(45, 61)
        };
        let mut app = weathr_with(vec![
            to_close(41, 57),
            to_close(43, 59),
            to_close(44, 60),
            stacked,
        ]);
        let requests = press(
            &mut app,
            &[
                SPACE,
                DOWN,
                SPACE,
                DOWN,
                SPACE,
                DOWN,
                SPACE,
                KeyCode::Tab,
                KeyCode::Enter,
            ],
        );
        let runner = Arc::new(FakeRunner::with(move |command| {
            let printed = match command {
                _ if close_fails && command.starts_with("claude") => {
                    return Err(RunError::Failed {
                        program: PathBuf::from("claude"),
                        stderr: "not logged in".to_owned(),
                    });
                }
                "gh pr merge 59 --merge" => {
                    return Err(RunError::Failed {
                        program: PathBuf::from("gh"),
                        stderr: format!("{refusal}\n"),
                    });
                }
                "gh pr view 59 --json mergeable" => format!(r#"{{"mergeable":"{mergeable}"}}"#),
                "gh pr view 59 --json headRefName,baseRefName" => {
                    r#"{"headRefName":"wa/43-profile","baseRefName":"main"}"#.to_owned()
                }
                "gh pr view 60 --json headRefName,baseRefName" => {
                    r#"{"headRefName":"wa/44-avatar","baseRefName":"main"}"#.to_owned()
                }
                "gh pr view 61 --json headRefName,baseRefName" => {
                    r#"{"headRefName":"wa/45-cover","baseRefName":"wa/43-profile"}"#.to_owned()
                }
                _ => github(command),
            };
            Ok(printed)
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        let errors = requests
            .iter()
            .filter_map(|request| actions.run(request).err())
            .collect();
        (errors, runner.calls())
    }

    /// What `errors` say, one line each.
    fn said(errors: &[ActionError]) -> Vec<String> {
        errors.iter().map(ToString::to_string).collect()
    }

    /// What the user hears of `errors`, part by part.
    fn heard(errors: &[ActionError]) -> Vec<String> {
        errors.iter().flat_map(ActionError::notes).collect()
    }

    #[test]
    fn a_conflict_sets_its_pr_aside_and_sends_it_with_the_stacked_one_to_one_close() {
        let (errors, calls) = merge_with_59_refused(
            "GraphQL: Pull Request has merge conflicts (mergePullRequest)",
            "CONFLICTING",
            false,
        );
        assert_eq!(
            said(&errors),
            ["PR #59 en conflit → /wa-close #43 · PR #61 empilée sur #59 → /wa-close #45"]
        );
        assert_eq!(heard(&errors), Vec::<String>::new());
        assert_eq!(
            calls,
            [
                "gh pr view 57 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 57 --merge @ /repo/weathr",
                "gh pr view 59 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 59 --merge @ /repo/weathr",
                "gh pr view 59 --json mergeable @ /repo/weathr",
                "gh pr view 60 --json headRefName,baseRefName @ /repo/weathr",
                "gh pr merge 60 --merge @ /repo/weathr",
                "gh pr view 61 --json headRefName,baseRefName @ /repo/weathr",
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-close #43,#45 PR #59 en conflit · PR #61 empilée sur #59 @ /repo/weathr"#,
            ]
        );
    }

    #[test]
    fn a_close_that_does_not_start_still_lists_the_prs_set_aside() {
        let (errors, calls) = merge_with_59_refused(
            "GraphQL: Pull Request has merge conflicts (mergePullRequest)",
            "CONFLICTING",
            true,
        );
        let notice = [
            "PR #59 en conflit → /wa-close #43",
            "PR #61 empilée sur #59 → /wa-close #45",
            "/wa-close non lancé : claude failed: not logged in",
        ];
        assert_eq!(said(&errors), [notice.join(" · ")]);
        assert_eq!(heard(&errors), notice);
        assert!(calls.contains(&"gh pr merge 60 --merge @ /repo/weathr".to_owned()));
    }

    #[test]
    fn a_pr_without_branches_stops_the_pass() {
        let mut app = stacked_pair();
        let requests = press(
            &mut app,
            &[SPACE, DOWN, SPACE, KeyCode::Tab, KeyCode::Enter],
        );
        let runner = Arc::new(FakeRunner::with(|command| {
            if command == "gh pr view 57 --json headRefName,baseRefName" {
                return Err(RunError::Failed {
                    program: PathBuf::from("gh"),
                    stderr: "HTTP 502\n".to_owned(),
                });
            }
            Ok(github(command))
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        let errors: Vec<ActionError> = requests
            .iter()
            .filter_map(|request| actions.run(request).err())
            .collect();
        assert_eq!(
            heard(&errors),
            ["PR #57 non mergée : HTTP 502", "PR #58 non tentée après #57"]
        );
        assert_eq!(
            runner.calls(),
            ["gh pr view 57 --json headRefName,baseRefName @ /repo/weathr"]
        );
    }

    #[test]
    fn a_refusal_other_than_a_conflict_is_only_reported() {
        let (errors, calls) = merge_with_59_refused(
            "GraphQL: Required status check \"build\" is failing",
            "MERGEABLE",
            false,
        );
        assert_eq!(
            said(&errors),
            [
                "PR #59 non mergée : GraphQL: Required status check \"build\" is failing · PR #61 empilée sur #59"
            ]
        );
        assert_eq!(
            heard(&errors),
            [
                "PR #59 non mergée : GraphQL: Required status check \"build\" is failing",
                "PR #61 empilée sur #59",
            ]
        );
        assert!(calls.iter().all(|call| !call.starts_with("claude")));
        assert!(calls.contains(&"gh pr merge 60 --merge @ /repo/weathr".to_owned()));
    }

    #[test]
    fn a_pr_github_moved_by_itself_meanwhile_still_merges() {
        let mut app = stacked_pair();
        let requests = press(
            &mut app,
            &[SPACE, DOWN, SPACE, KeyCode::Tab, KeyCode::Enter],
        );
        let moved = AtomicBool::new(false);
        let runner = Arc::new(FakeRunner::with(move |command| {
            if command.starts_with("gh pr edit 58") {
                moved.store(true, Ordering::Relaxed);
                return Err(RunError::Failed {
                    program: PathBuf::from("gh"),
                    stderr: "GraphQL: A pull request already exists for base branch 'main' and head branch 'wa/42-logout' (updatePullRequest)\n".to_owned(),
                });
            }
            if command.starts_with("gh pr view 58 --json headRefName")
                && moved.load(Ordering::Relaxed)
            {
                return Ok(r#"{"headRefName":"wa/42-logout","baseRefName":"main"}"#.to_owned());
            }
            Ok(github(command))
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        let errors: Vec<String> = requests
            .iter()
            .filter_map(|request| actions.run(request).err())
            .map(|error| error.to_string())
            .collect();
        assert_eq!(errors, Vec::<String>::new());
        assert_eq!(
            runner.calls().last().map(String::as_str),
            Some("gh pr merge 58 --merge @ /repo/weathr")
        );
    }

    #[test]
    fn a_refused_retarget_leaves_the_stacked_pr_unmerged() {
        let mut app = stacked_pair();
        let requests = press(
            &mut app,
            &[SPACE, DOWN, SPACE, KeyCode::Tab, KeyCode::Enter],
        );
        let runner = Arc::new(FakeRunner::with(|command| {
            if command.starts_with("gh pr edit") {
                return Err(RunError::Failed {
                    program: PathBuf::from("gh"),
                    stderr: "GraphQL: base branch not found\n".to_owned(),
                });
            }
            Ok(github(command))
        }));
        let actions = Actions::new(runner.clone(), no_plugin());
        let errors: Vec<String> = requests
            .iter()
            .filter_map(|request| actions.run(request).err())
            .map(|error| error.to_string())
            .collect();
        assert_eq!(
            errors,
            ["PR #58 non mergée : GraphQL: base branch not found"]
        );
        assert_eq!(
            runner.calls().last().map(String::as_str),
            Some("gh pr view 58 --json mergeable @ /repo/weathr")
        );
    }

    #[test]
    fn the_old_step_keys_do_nothing() {
        let mut app = weathr();
        let keys = [KeyCode::Char('g'), KeyCode::Char('a'), KeyCode::Char('c')];
        assert_eq!(press(&mut app, &keys), Vec::new());
        assert_eq!(app.field(), None);
    }

    #[test]
    fn n_opens_a_new_conversation_in_the_project() {
        let mut app = weathr();
        let key = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE);
        let flow = ActiveScreen::new(&app)
            .on_key(key)
            .map(|msg| update(&mut app, msg));
        assert_eq!(
            flow,
            Some(Flow::Open(crate::domain::SessionTarget::Start {
                cwd: PathBuf::from("/repo/weathr"),
                prompt: None,
            }))
        );
        assert_eq!(app.field(), None);
        assert!(app.is_starting());
    }

    #[test]
    fn enter_on_the_update_row_runs_wa_update_once_in_the_background() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![task(12, "Ajouter la connexion")];
        project.versions = Some(crate::domain::PluginVersions {
            stamp: Some("0.41.0".to_owned()),
            installed: Some("0.42.1".to_owned()),
        });
        update(&mut app, crate::app::Msg::Projects(vec![project]));
        let requests = press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
        assert_eq!(
            commands(&requests)?,
            [
                r#"claude --bg --settings {"worktree":{"bgIsolation":"none"}} /wa-update @ /repo/weathr"#
            ]
        );
        Ok(())
    }

    #[test]
    fn tab_completes_a_live_sprint() -> anyhow::Result<()> {
        let mut app = weathr();
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.tasks = vec![Task {
            sprint: Some("Login".to_owned()),
            ..task(12, "Ajouter la connexion")
        }];
        update(&mut app, crate::app::Msg::Projects(vec![project]));
        let mut keys = vec![KeyCode::Char('s')];
        keys.extend(typed("lo"));
        keys.extend([KeyCode::Tab, KeyCode::Enter]);
        let requests = press(&mut app, &keys);
        assert_eq!(
            commands(&requests)?,
            ["/plugin/scripts/github-board set-field 12 sprint Login @ /repo/weathr"]
        );
        Ok(())
    }

    /// A files project in a temp folder, `add-login` and `add-logout` to do and in its backlog.
    fn notes() -> anyhow::Result<(tempfile::TempDir, App)> {
        let dir = tempfile::tempdir()?;
        let tasks = dir.path().join(".whackagent/tasks");
        std::fs::create_dir_all(&tasks)?;
        let mut project = Project::new(dir.path());
        let mut backlog = String::from("## Todo\n\n");
        for slug in ["add-login", "add-logout"] {
            std::fs::write(
                tasks.join(format!("{slug}.md")),
                "---\nstatus: todo\n---\n\n## Context / Decisions\n",
            )?;
            writeln!(backlog, "- [{slug}](tasks/{slug}.md)")?;
            let key = TaskKey::Slug(slug.to_owned());
            project.tasks.push(Task::new(key, slug, TaskState::Todo));
        }
        backlog.push_str("\n## Canceled\n");
        std::fs::write(dir.path().join(".whackagent/BACKLOG.md"), backlog)?;
        Ok((dir, App::new(vec![project])))
    }

    /// Runs `requests` on task files, today being 2026-12-07.
    fn write(requests: &[Request]) -> anyhow::Result<()> {
        let actions = Actions::new(Arc::new(FakeRunner::answering("2026-12-07\n")), no_plugin());
        requests.iter().try_for_each(|request| {
            actions.run(request)?;
            Ok(())
        })
    }

    fn read(dir: &tempfile::TempDir, path: &str) -> anyhow::Result<String> {
        Ok(std::fs::read_to_string(dir.path().join(path))?)
    }

    #[test]
    fn picked_task_files_are_canceled_in_place() -> anyhow::Result<()> {
        let (dir, mut app) = notes()?;
        write(&press(&mut app, &[SPACE, DOWN, SPACE, KeyCode::Char('x')]))?;
        for slug in ["add-login", "add-logout"] {
            assert_eq!(
                read(&dir, &format!(".whackagent/tasks/{slug}.md"))?,
                "---\nstatus: canceled\n---\n\n## Context / Decisions\n\n- Canceled 2026-12-07 : canceled from the TUI\n"
            );
        }
        assert_eq!(
            read(&dir, ".whackagent/BACKLOG.md")?,
            "## Todo\n\n## Canceled\n\n- [add-logout](tasks/add-logout.md)\n- [add-login](tasks/add-login.md)\n"
        );
        Ok(())
    }

    /// The journal in `folder`, and the actions telling it what they change.
    fn journaling(folder: &Path, runner: FakeRunner) -> (PathBuf, Actions) {
        let path = folder.join("workspaces.jsonl");
        let launcher = WorkspaceLauncher::new(crate::sources::WorkspaceJournal::new(&path));
        let actions = Actions::new(Arc::new(runner), fixed_plugin()).with_launcher(launcher);
        (path, actions)
    }

    #[test]
    fn a_task_file_canceled_here_is_told_to_the_journal() -> anyhow::Result<()> {
        let (dir, mut app) = notes()?;
        let (journal, actions) = journaling(dir.path(), FakeRunner::answering("2026-12-07\n"));
        for request in press(&mut app, &[KeyCode::Char('x')]) {
            actions.run(&request)?;
        }
        let told = std::fs::read_to_string(journal)?;
        assert!(told.contains(r#""event":"state""#), "{told}");
        assert!(told.contains(r#""task":"add-login""#), "{told}");
        assert!(told.contains(r#""to":"canceled""#), "{told}");
        Ok(())
    }

    #[test]
    fn a_task_the_board_refuses_to_put_back_is_told_to_the_journal() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let offline = || RunError::Failed {
            program: PathBuf::from("github-board"),
            stderr: "offline".to_owned(),
        };
        let (journal, actions) = journaling(dir.path(), FakeRunner::failing(offline));
        let restore = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Restore {
                tasks: vec![(TaskKey::Number(TaskId(12)), TaskState::Todo)],
            },
        };
        assert!(actions.run(&restore).is_err());
        assert!(std::fs::read_to_string(journal)?.contains(r#""event":"restore-refused""#));
        Ok(())
    }

    #[test]
    fn x_cancels_only_the_cursor_task_file() -> anyhow::Result<()> {
        let (dir, mut app) = notes()?;
        write(&press(&mut app, &[KeyCode::Char('x')]))?;
        assert!(read(&dir, ".whackagent/tasks/add-login.md")?.contains("status: canceled"));
        assert!(read(&dir, ".whackagent/tasks/add-logout.md")?.contains("status: todo"));
        Ok(())
    }

    #[test]
    fn picked_task_files_go_to_the_typed_sprint() -> anyhow::Result<()> {
        let (dir, mut app) = notes()?;
        let mut keys = vec![SPACE, DOWN, SPACE, KeyCode::Char('s')];
        keys.extend(typed("Login refacto"));
        keys.push(KeyCode::Enter);
        write(&press(&mut app, &keys))?;
        for slug in ["add-login", "add-logout"] {
            assert!(
                read(&dir, &format!(".whackagent/tasks/{slug}.md"))?
                    .contains("sprint: Login refacto\n")
            );
        }
        assert_eq!(
            read(&dir, ".whackagent/BACKLOG.md")?,
            "## Todo\n\n- [add-login](tasks/add-login.md) · Login refacto\n- [add-logout](tasks/add-logout.md) · Login refacto\n\n## Canceled\n"
        );
        Ok(())
    }

    #[test]
    fn a_deleted_task_file_is_named_and_the_others_change() -> anyhow::Result<()> {
        let (dir, mut app) = notes()?;
        std::fs::remove_file(dir.path().join(".whackagent/tasks/add-login.md"))?;
        let mut keys = vec![SPACE, DOWN, SPACE, KeyCode::Char('s')];
        keys.extend(typed("Login"));
        keys.push(KeyCode::Enter);
        let error = write(&press(&mut app, &keys)).map_err(|error| error.to_string());
        assert_eq!(
            error,
            Err("tâches non modifiées : add-login (fichier introuvable)".to_owned())
        );
        assert!(read(&dir, ".whackagent/tasks/add-logout.md")?.contains("sprint: Login\n"));
        Ok(())
    }

    #[test]
    fn a_failing_command_says_why() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("claude"),
            stderr: "not logged in".to_owned(),
        }));
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Next(
                NextStep::of(&[in_state(12, TaskState::ToTest)])
                    .ok_or_else(|| anyhow::anyhow!("a task to test has a next step"))?,
            ),
        };
        let error = Actions::new(runner, no_plugin()).run(&request);
        assert!(matches!(error, Err(ActionError::Run(_))));
        Ok(())
    }

    #[test]
    fn a_board_change_without_the_plugin_says_so() {
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Cancel {
                tasks: vec![TaskKey::Number(TaskId(12))],
            },
        };
        let error = Actions::new(Arc::new(FakeRunner::answering("{}")), no_plugin()).run(&request);
        assert!(matches!(error, Err(ActionError::NoBoard)));
    }

    #[test]
    fn a_board_change_runs_the_script_of_the_installed_plugin() -> anyhow::Result<()> {
        let (home, plugin) = (tempfile::tempdir()?, plugin_folder()?);
        std::fs::create_dir_all(home.path().join("plugins"))?;
        std::fs::write(
            home.path().join("plugins/installed_plugins.json"),
            format!(
                r#"{{"plugins": {{"whackagent@whackagent": [{{ "installPath": "{}", "version": "1.0.0" }}]}}}}"#,
                plugin.path().display()
            ),
        )?;
        let runner = Arc::new(FakeRunner::answering("{}"));
        let request = Request {
            root: PathBuf::from("/repo/weathr"),
            backend: Backend::Github,
            action: Action::Cancel {
                tasks: vec![TaskKey::Number(TaskId(12))],
            },
        };
        Actions::new(
            runner.clone(),
            PluginRoots::new(None, home.path().to_path_buf()),
        )
        .run(&request)?;
        let script = plugin.path().join("scripts/github-board");
        assert!(runner.calls()[0].starts_with(&format!("{} cancel", script.display())));
        Ok(())
    }
}
