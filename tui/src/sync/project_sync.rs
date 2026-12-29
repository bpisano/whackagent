use std::{
    collections::BTreeMap,
    iter,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use super::{
    Merge, Ttls, trouble::trouble_of, unpushed::Unpushed, worktree_list::WorktreeList,
};
use crate::{
    domain::{
        Backend, Local, Machine, Mark, Plan, PluginVersions, Project, PullRequest, Session,
        SyncTrouble, TaskKey, TaskState, Workspaces, resolve,
    },
    sources::{
        Checkouts, ConfigError, Copies, FilesSource, Git, Listed, ProjectConfig,
        SourceError, TaskBranches, TaskSource, read_plans,
    },
};

/// Whether a slow fetch runs now, and how the last one ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum FetchState {
    /// None runs; the last one answered, or none ran yet.
    #[default]
    Idle,
    /// None runs; the last one failed.
    Failed,
    /// One runs; the last one answered, or none ran yet.
    Running,
    /// One runs; the last one failed.
    Retrying,
}

/// When a slow fetch last ran, and where it stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fetch {
    pub(super) last: Option<Instant>,
    state: FetchState,
}

impl Fetch {
    /// A fetch that can't answer.
    fn failed() -> Self {
        Self {
            state: FetchState::Failed,
            ..Self::default()
        }
    }

    /// Whether a new fetch should start: none running, and none since `ttl`.
    pub(super) fn is_due(&self, ttl: Duration) -> bool {
        self.due_at(ttl).is_some_and(|at| at <= Instant::now())
    }

    /// When a new fetch should start, none while one runs.
    fn due_at(&self, ttl: Duration) -> Option<Instant> {
        matches!(self.state, FetchState::Idle | FetchState::Failed)
            .then(|| self.last.map_or_else(Instant::now, |last| last + ttl))
    }

    /// Whether one started more than `ttl` ago still runs: its answer may never come.
    pub(super) fn hangs(&self, ttl: Duration) -> bool {
        matches!(self.state, FetchState::Running | FetchState::Retrying)
            && self.last.is_some_and(|last| last.elapsed() > ttl)
    }

    pub(super) fn start(&mut self) {
        self.state = match self.state {
            FetchState::Idle | FetchState::Running => FetchState::Running,
            FetchState::Failed | FetchState::Retrying => FetchState::Retrying,
        };
        self.last = Some(Instant::now());
    }

    pub(super) fn finish(&mut self, failed: bool) {
        self.state = if failed {
            FetchState::Failed
        } else {
            FetchState::Idle
        };
    }
}

/// Everything the sync holds about one project, and the project it builds from it.
pub(super) struct ProjectSync {
    pub(super) project: Project,
    pub(super) checkouts: Checkouts,
    pub(super) local: Option<FilesSource>,
    pub(super) remote: Option<Arc<dyn TaskSource>>,
    pub(super) board: Fetch,
    pub(super) pull_requests: Fetch,
    pub(super) git_fetch: Fetch,
    pub(super) merge: Merge,
    /// The workspaces, as the journal tells them: which session works on each task.
    pub(super) workspaces: Workspaces,
    /// Branches whose worktree has commits not pushed.
    pub(super) unpushed: Vec<String>,
    worktree_list: WorktreeList,
    /// What `git` last said of each worktree.
    worktrees_read: Unpushed,
    /// This machine, as claims name it.
    pub(super) machine: Option<Machine>,
    /// The whackagent version it is on and the one installed, none without a config.
    versions: Option<PluginVersions>,
    /// The plugin folder its board script is taken from, none when no folder holds it.
    plugin_root: Option<PathBuf>,
    branches: Option<TaskBranches>,
    /// Its config as it was tracked with, none without a usable one.
    config: Option<ProjectConfig>,
    /// Why its config can't be used, none once it can.
    config_trouble: Option<SyncTrouble>,
    local_error: Option<SourceError>,
    /// Why the last board fetch of this run failed, none once one answers.
    board_trouble: Option<SyncTrouble>,
    /// Why the last `gh pr list` of this run failed, none once one answers.
    pull_requests_trouble: Option<SyncTrouble>,
    listed: Option<Vec<Listed>>,
    prs: Vec<(TaskKey, PullRequest)>,
    plans: BTreeMap<TaskKey, Plan>,
    /// Whether its tasks changed since the last [`Self::take_tasks_changed`].
    tasks_changed: bool,
}

impl ProjectSync {
    /// The project at `root` with `config`, its board picked by `remote_for` among the scripts of
    /// the plugin at `plugin_root`, its task branches read through `git`, starting from the
    /// `cached` project and merge of the last snapshot.
    pub(super) fn new(
        root: &Path,
        config: Result<Option<ProjectConfig>, ConfigError>,
        plugin_root: Option<PathBuf>,
        remote_for: impl FnOnce(Backend, &Path) -> Option<Arc<dyn TaskSource>>,
        git: &Git,
        cached: Option<(Project, Merge)>,
    ) -> Self {
        let config_trouble = match &config {
            Err(ConfigError::Backend(_)) => Some(SyncTrouble::BackendUnsupported),
            Err(ConfigError::Read { .. }) => Some(SyncTrouble::ConfigUnreadable),
            Ok(_) => None,
        };
        let needs_setup = matches!(config, Ok(None));
        let config = config.ok().flatten();
        let versions = config.as_ref().map(|config| PluginVersions {
            stamp: config.version.clone(),
            installed: None,
        });
        let remote = config
            .as_ref()
            .zip(plugin_root.as_deref())
            .and_then(|(config, plugin_root)| remote_for(config.backend, plugin_root));
        let (mut project, merge) = match cached {
            Some((cached, merge)) if remote.is_some() => (cached, merge),
            Some((cached, _)) => (cached, Merge::default()),
            None => (Project::new(root), Merge::default()),
        };
        project.needs_setup = needs_setup;
        if let Some(config) = &config {
            project.backend = config.backend;
            project.board.clone_from(&config.board);
        }
        let prs = project
            .tasks
            .iter()
            .filter_map(|task| Some((task.key.clone(), task.pr.clone()?)))
            .collect();
        let mut sync = Self {
            project,
            checkouts: Checkouts::main_only(root.to_path_buf()),
            branches: config
                .as_ref()
                .map(|config| TaskBranches::new(git.clone(), &config.branch_prefix, &config.tasks)),
            config: config.clone(),
            local: config.map(|config| {
                let copies = match config.backend {
                    Backend::Files => Copies::Everywhere,
                    Backend::Github => Copies::OwnBranch,
                };
                FilesSource::new(config.tasks, config.branch_prefix, copies)
            }),
            remote,
            board: Fetch::default(),
            pull_requests: Fetch::default(),
            git_fetch: Fetch::default(),
            merge,
            workspaces: Workspaces::default(),
            unpushed: Vec::new(),
            worktree_list: WorktreeList::default(),
            worktrees_read: Unpushed::default(),
            machine: None,
            versions,
            plugin_root,
            config_trouble,
            local_error: None,
            board_trouble: None,
            pull_requests_trouble: None,
            listed: None,
            prs,
            plans: BTreeMap::new(),
            tasks_changed: false,
        };
        sync.board = sync.board_fetch();
        sync
    }

    /// When the next of its remote fetches is due, none while each one runs or has no source.
    pub(super) fn next_fetch(&self, ttls: Ttls) -> Option<Instant> {
        let board = self
            .remote
            .as_ref()
            .and_then(|_| self.board.due_at(ttls.board));
        let local = self.local.as_ref().and_then(|_| {
            let fetch = self.git_fetch.due_at(ttls.board);
            let pull_requests = self.pull_requests.due_at(ttls.pull_requests);
            fetch.into_iter().chain(pull_requests).min()
        });
        board.into_iter().chain(local).min()
    }

    /// The plugin folder its board script is taken from.
    pub(super) fn plugin_root(&self) -> Option<&Path> {
        self.plugin_root.as_deref()
    }

    /// Takes its board script from the plugin at `plugin_root`, picked by `remote_for`: its board
    /// is fetched at the next round.
    pub(super) fn repoint(
        &mut self,
        plugin_root: Option<PathBuf>,
        remote_for: impl FnOnce(Backend, &Path) -> Option<Arc<dyn TaskSource>>,
    ) {
        if self.local.is_some() {
            self.remote = plugin_root
                .as_deref()
                .and_then(|plugin_root| remote_for(self.project.backend, plugin_root));
        }
        self.plugin_root = plugin_root;
        self.board = self.board_fetch();
        self.board_trouble = None;
    }

    /// Whether its config asks for a board and no plugin folder holds the board scripts.
    pub(super) fn plugin_missing(&self) -> bool {
        self.local.is_some() && self.project.backend.has_board() && self.plugin_root.is_none()
    }

    /// A board fetch not run yet: failed for good while the plugin is missing.
    fn board_fetch(&self) -> Fetch {
        if self.plugin_missing() {
            Fetch::failed()
        } else {
            Fetch::default()
        }
    }

    /// Whether `read`, its config as it is now, asks to track it again: written since, usable at
    /// last, or changed beyond its version. One gone or unusable keeps the last one.
    pub(super) fn is_reconfigured_by(
        &self,
        read: &Result<Option<ProjectConfig>, ConfigError>,
    ) -> bool {
        match (read, &self.config) {
            (Ok(Some(read)), Some(known)) => {
                let known = ProjectConfig {
                    version: read.version.clone(),
                    ..known.clone()
                };
                *read != known
            }
            (Ok(Some(_)), None) => true,
            (Ok(None), _) => self.config_trouble.is_some(),
            (Err(_), _) => false,
        }
    }

    /// Re-reads the version its config is stamped with: `/wa-update` moves it. A config that
    /// can't be read keeps the last one.
    pub(super) fn read_stamp(&mut self) {
        let Some(versions) = &mut self.versions else {
            return;
        };
        if let Ok(Some(config)) = ProjectConfig::read(self.project.root()) {
            versions.stamp = config.version;
        }
    }

    /// Re-reads, through `git`, its checkouts. Outside git, the main checkout alone holds the task
    /// files.
    pub(super) fn read_checkouts(&mut self, git: &Git) {
        if let Some(checkouts) = self.worktree_list.changed(git, &self.checkouts.root) {
            self.checkouts = checkouts;
        }
    }

    /// Re-reads, through `git`, which task branches have commits not pushed in their worktree. A
    /// worktree on no task branch shows no mark: it isn't read.
    pub(super) fn read_unpushed(&mut self, git: &Git) {
        let prefix = self.local.as_ref().map(FilesSource::prefix);
        let tasks = &self.project.tasks;
        let of_a_task = self.checkouts.worktrees.iter().filter(|worktree| {
            worktree.branch.as_ref().is_some_and(|branch| {
                prefix.is_some_and(|prefix| branch.starts_with(prefix))
                    || tasks.iter().any(|task| task.branch.as_ref() == Some(branch))
            })
        });
        self.unpushed =
            self.worktrees_read
                .branches(git, &self.checkouts.root, of_a_task, Instant::now());
    }

    /// Has every worktree read again at the next [`Self::read_unpushed`].
    pub(super) fn forget_unpushed(&mut self) {
        self.worktrees_read.forget();
    }

    /// Re-reads the plans `wa-plan` writes for its tasks.
    pub(super) fn read_plans(&mut self) {
        self.plans = read_plans(self.project.root());
    }

    /// Takes `installed` as the whackagent version Claude runs in it.
    pub(super) fn set_installed(&mut self, installed: Option<&str>) {
        if let Some(versions) = &mut self.versions {
            versions.installed = installed.map(str::to_owned);
        }
    }

    /// Re-reads the task files of every checkout and of every task branch: a copy on the task's
    /// own branch wins, then the newest.
    pub(super) fn read_local(&mut self) {
        let (Some(local), Some(branches)) = (&self.local, &self.branches) else {
            self.listed = Some(Vec::new());
            return;
        };
        let read = local.list(&self.checkouts).and_then(|files| {
            let committed = branches.list(&self.checkouts)?;
            let copies = files.into_iter().chain(committed);
            Ok(Listed::best(copies.map(|copy| (copy.task.branch.is_some(), copy))))
        });
        match read {
            Ok(listed) => {
                self.listed = Some(listed);
                self.local_error = None;
            }
            Err(error) => self.local_error = Some(error),
        }
    }

    /// Takes the board's answer, none when it is the last one again; a failure keeps the last
    /// tasks and names its cause. Whether the project must be rebuilt.
    pub(super) fn board_answered(
        &mut self,
        answer: Result<Option<Vec<Listed>>, SourceError>,
    ) -> bool {
        self.board.finish(answer.is_err());
        match answer {
            Ok(Some(listed)) => {
                self.board_trouble = None;
                self.merge.board_answered(
                    listed.into_iter().map(|listed| listed.task),
                    SystemTime::now(),
                );
                true
            }
            Ok(None) => {
                self.merge.board_unchanged(SystemTime::now());
                self.board_trouble.take().is_some()
            }
            Err(error) => {
                self.board_trouble = Some(trouble_of(&error));
                true
            }
        }
    }

    /// Takes `gh`'s answer; a failure keeps the last pull requests and names its cause.
    pub(super) fn pull_requests_answered(
        &mut self,
        answer: Result<Vec<(TaskKey, PullRequest)>, SourceError>,
    ) {
        self.pull_requests.finish(answer.is_err());
        match answer {
            Ok(prs) => {
                self.pull_requests_trouble = None;
                self.prs = prs;
            }
            Err(error) => self.pull_requests_trouble = Some(trouble_of(&error)),
        }
    }

    /// The worst cause of this run's failures, none while every source answers.
    fn trouble(&self) -> Option<SyncTrouble> {
        [
            self.plugin_missing().then_some(SyncTrouble::PluginMissing),
            self.board_trouble,
            self.pull_requests_trouble,
            self.config_trouble,
            self.local_error
                .is_some()
                .then_some(SyncTrouble::TasksUnreadable),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Builds the project from what is known, with its `sessions`. True when it changed.
    pub(super) fn rebuild(&mut self, sessions: &[Session]) -> bool {
        let mut project = Project::new(self.project.root());
        project.backend = self.project.backend;
        project.board.clone_from(&self.project.board);
        project.needs_setup = self.project.needs_setup;
        project.sessions = sessions
            .iter()
            .filter(|session| session.project == project.root())
            .cloned()
            .collect();
        project.tasks = match &self.listed {
            Some(listed) => self.merge.tasks(listed, &self.prs, SystemTime::now()),
            None => self.project.tasks.clone(),
        };
        project.versions.clone_from(&self.versions);
        let checkouts: Vec<PathBuf> = iter::once(self.checkouts.root.clone())
            .chain(
                self.checkouts
                    .worktrees
                    .iter()
                    .map(|worktree| worktree.path.clone()),
            )
            .collect();
        let local = Local {
            machine: self.machine.as_ref(),
            checkouts: &checkouts,
            workspaces: &self.workspaces,
            sessions: &project.sessions,
            now: SystemTime::now(),
        };
        for task in &mut project.tasks {
            task.pr = self
                .prs
                .iter()
                .find(|(key, _)| *key == task.key)
                .map(|(_, pr)| pr.clone());
            task.unpushed = task
                .branch
                .as_ref()
                .is_some_and(|branch| self.unpushed.contains(branch));
            let resolution = resolve(task, &local);
            task.mark = resolution.mark;
            task.target = resolution.target;
            let shows_plan = match project.backend {
                // A files task keeps no lock, so no mark: its state says a round codes it.
                Backend::Files => task.state == TaskState::Coding,
                Backend::Github => {
                    task.mark.as_ref().is_some_and(Mark::shows_plan)
                }
            };
            task.plan = self.plans.get(&task.key).filter(|_| shows_plan).cloned();
        }
        project.trouble = self.trouble();
        let changed = project != self.project;
        self.tasks_changed |= changed && project.tasks != self.project.tasks;
        self.project = project;
        changed
    }

    /// Whether its tasks changed since the last call.
    pub(super) const fn take_tasks_changed(&mut self) -> bool {
        std::mem::replace(&mut self.tasks_changed, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{Holder, Lock, LockPhase, SessionStatus, Task, TaskId},
        sources::{GithubSource, RunError, Worktree, testing::FakeRunner},
        sync::Board,
    };
    use std::{path::PathBuf, time::Duration};

    fn github(backend: Backend, _plugin_root: &Path) -> Option<Arc<dyn TaskSource>> {
        (backend == Backend::Github).then(|| {
            Arc::new(GithubSource::new(
                Arc::new(FakeRunner::answering("[]")),
                Path::new("/plugin"),
            )) as Arc<dyn TaskSource>
        })
    }

    fn plugin() -> PathBuf {
        PathBuf::from("/plugin")
    }

    fn git() -> Git {
        Git::new(Arc::new(FakeRunner::answering("")))
    }

    fn cached() -> Project {
        let mut project = Project::new("/repo");
        project.backend = Backend::Github;
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(10)),
            "Add collection",
            TaskState::Coding,
        )];
        project
    }

    fn offline() -> SourceError {
        SourceError::Run(RunError::Failed {
            program: PathBuf::from("gh"),
            stderr: "error connecting to api.github.com".to_owned(),
        })
    }

    #[test]
    fn an_offline_board_keeps_the_cached_tasks_and_says_so() {
        let config = ProjectConfig {
            backend: Backend::Github,
            board: None,
            tasks: PathBuf::from("/nowhere"),
            backlog: PathBuf::from("/nowhere/BACKLOG.md"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let saved_at = SystemTime::now() - Duration::from_secs(60);
        let merge = Merge::from(Board::new(cached().tasks, saved_at));
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
            Some(plugin()),
            github,
            &git(),
            Some((cached(), merge)),
        );
        sync.listed = Some(Vec::new());
        sync.board.start();
        sync.board_answered(Err(offline()));
        sync.rebuild(&[]);
        let shown: Vec<Task> = sync
            .project
            .tasks
            .iter()
            .map(|task| Task {
                target: None,
                ..task.clone()
            })
            .collect();
        assert_eq!(shown, cached().tasks);
        assert_eq!(sync.project.trouble, Some(SyncTrouble::Offline));
    }

    #[test]
    fn the_worst_failure_names_the_trouble() {
        let config = ProjectConfig {
            backend: Backend::Github,
            board: None,
            tasks: PathBuf::from("/nowhere"),
            backlog: PathBuf::from("/nowhere/BACKLOG.md"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        sync.listed = Some(Vec::new());
        sync.board_answered(Err(offline()));
        sync.pull_requests_answered(Err(SourceError::Run(RunError::Failed {
            program: PathBuf::from("gh"),
            stderr: "To get started with GitHub CLI, please run:  gh auth login".to_owned(),
        })));
        sync.rebuild(&[]);
        assert_eq!(sync.project.trouble, Some(SyncTrouble::GhLoggedOut));
        sync.pull_requests_answered(Ok(Vec::new()));
        sync.rebuild(&[]);
        assert_eq!(sync.project.trouble, Some(SyncTrouble::Offline));
    }

    #[test]
    fn a_board_answer_clears_the_trouble() {
        let config = ProjectConfig {
            backend: Backend::Github,
            board: None,
            tasks: PathBuf::from("/nowhere"),
            backlog: PathBuf::from("/nowhere/BACKLOG.md"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        sync.listed = Some(Vec::new());
        sync.board_answered(Err(offline()));
        sync.rebuild(&[]);
        sync.board_answered(Ok(Some(Vec::new())));
        sync.rebuild(&[]);
        assert_eq!(sync.project.trouble, None);
    }

    #[test]
    fn an_unchanged_board_needs_no_rebuild() {
        let config = ProjectConfig {
            backend: Backend::Github,
            board: None,
            tasks: PathBuf::from("/nowhere"),
            backlog: PathBuf::from("/nowhere/BACKLOG.md"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        assert!(sync.board_answered(Ok(Some(Vec::new()))));
        assert!(!sync.board_answered(Ok(None)));
        sync.board_answered(Err(offline()));
        assert!(sync.board_answered(Ok(None)));
    }

    #[test]
    fn a_board_without_plugin_says_so_until_one_is_found() {
        let config = ProjectConfig {
            backend: Backend::Github,
            board: None,
            tasks: PathBuf::from("/nowhere"),
            backlog: PathBuf::from("/nowhere/BACKLOG.md"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
            None,
            github,
            &git(),
            None,
        );
        sync.listed = Some(Vec::new());
        sync.rebuild(&[]);
        assert!(sync.plugin_missing());
        assert!(sync.remote.is_none());
        assert_eq!(sync.project.trouble, Some(SyncTrouble::PluginMissing));
        sync.repoint(Some(plugin()), github);
        assert!(!sync.plugin_missing());
        assert!(sync.remote.is_some());
        assert!(sync.board.is_due(Duration::from_secs(60)));
        sync.rebuild(&[]);
        assert_eq!(sync.project.trouble, None);
    }

    #[test]
    fn a_task_gets_the_pull_request_of_its_branch() {
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(None),
            Some(plugin()),
            github,
            &git(),
            Some((cached(), Merge::default())),
        );
        let pr = PullRequest {
            number: 31,
            state: crate::domain::PrState::Open,
            url: "u31".to_owned(),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        };
        sync.pull_requests_answered(Ok(vec![(TaskKey::Number(TaskId(10)), pr.clone())]));
        sync.rebuild(&[]);
        assert_eq!(sync.project.tasks[0].pr, Some(pr));
    }

    #[test]
    fn keeps_the_sessions_of_its_repo() {
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(None),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        let elsewhere = Session {
            project: PathBuf::from("/other"),
            ..Session::sample()
        };
        sync.rebuild(&[Session::sample(), elsewhere]);
        assert_eq!(sync.project.sessions, vec![Session::sample()]);
    }

    fn showing(task: Task) -> ProjectSync {
        let mut project = Project::new("/repo");
        project.tasks = vec![task];
        ProjectSync::new(
            Path::new("/repo"),
            Ok(None),
            Some(plugin()),
            github,
            &git(),
            Some((project, Merge::default())),
        )
    }

    #[test]
    fn a_task_interrupted_here_is_marked() {
        let mut sync = showing(Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: Holder {
                    agent: "me-mbp:/repo".to_owned(),
                    since: SystemTime::now(),
                },
            }),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::Coding,
            )
        });
        sync.workspaces = Workspaces::fold(
            r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"claim","ws":"W1","task":14,"from":"todo","to":"coding"}"#,
        );
        sync.machine = Some(Machine::new("me-mbp"));
        sync.rebuild(&[]);
        assert_eq!(sync.project.tasks[0].mark, Some(Mark::Interrupted));
    }

    fn claimed_by(agent: &str) -> ProjectSync {
        let mut sync = showing(Task {
            lock: Some(Lock {
                phase: LockPhase::Coding,
                holder: Holder {
                    agent: agent.to_owned(),
                    since: SystemTime::now(),
                },
            }),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::Coding,
            )
        });
        sync.project.backend = Backend::Github;
        sync.machine = Some(Machine::new("me-mbp"));
        sync.plans = BTreeMap::from([(
            TaskKey::Number(TaskId(14)),
            Plan {
                steps: Vec::new(),
                current: None,
            },
        )]);
        sync
    }

    #[test]
    fn a_task_worked_on_here_shows_its_plan_and_its_session_asking() {
        let mut sync = claimed_by("me-mbp:/repo/.wa-worktrees/14-link");
        sync.checkouts.worktrees = vec![Worktree {
            path: PathBuf::from("/repo/.wa-worktrees/14-link"),
            branch: Some("wa/14-link".to_owned()),
        }];
        let asking = Session {
            status: SessionStatus::Question,
            cwd: PathBuf::from("/repo/.wa-worktrees/14-link"),
            ..Session::sample()
        };
        sync.rebuild(&[asking]);
        let task = &sync.project.tasks[0];
        assert_eq!(task.mark, Some(Mark::Asking));
        assert!(task.plan.is_some());
    }

    #[test]
    fn a_task_held_elsewhere_shows_no_plan() {
        let mut sync = claimed_by("alice-mbp:/Users/alice/repo");
        sync.rebuild(&[Session::sample()]);
        let task = &sync.project.tasks[0];
        assert!(matches!(task.mark, Some(Mark::Held(_))));
        assert_eq!(task.plan, None);
    }

    fn planned_file(state: TaskState) -> ProjectSync {
        let key = TaskKey::Slug("fix-plan".to_owned());
        let mut sync = showing(Task::new(key.clone(), "Fix plan", state));
        sync.plans = BTreeMap::from([(
            key,
            Plan {
                steps: Vec::new(),
                current: None,
            },
        )]);
        sync
    }

    #[test]
    fn a_task_file_in_coding_shows_its_plan() {
        let mut sync = planned_file(TaskState::Coding);
        sync.rebuild(&[]);
        assert!(sync.project.tasks[0].plan.is_some());
    }

    #[test]
    fn a_task_file_to_test_shows_no_leftover_plan() {
        let mut sync = planned_file(TaskState::ToTest);
        sync.rebuild(&[]);
        assert_eq!(sync.project.tasks[0].plan, None);
    }

    #[test]
    fn a_task_file_in_coding_without_plan_shows_none() {
        let mut sync = planned_file(TaskState::Coding);
        sync.plans.clear();
        sync.rebuild(&[]);
        assert_eq!(sync.project.tasks[0].plan, None);
    }

    #[test]
    fn a_task_whose_worktree_has_work_not_pushed_is_marked() {
        let mut sync = showing(Task {
            branch: Some("wa/14-link".to_owned()),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::ToTest,
            )
        });
        sync.unpushed = vec!["wa/14-link".to_owned()];
        sync.rebuild(&[]);
        assert!(sync.project.tasks[0].unpushed);
        assert_eq!(sync.project.tasks[0].mark, Some(Mark::Unpushed));
    }

    #[test]
    fn the_stamp_read_again_and_the_installed_version_reach_the_project() -> anyhow::Result<()> {
        let repo = tempfile::tempdir()?;
        let config_path = repo.path().join(".whackagent/config.md");
        std::fs::create_dir_all(repo.path().join(".whackagent"))?;
        std::fs::write(&config_path, "whackagent_version: 0.41.0\n")?;
        let mut sync = ProjectSync::new(
            repo.path(),
            ProjectConfig::read(repo.path()),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        sync.set_installed(Some("0.42.1"));
        sync.rebuild(&[]);
        assert_eq!(
            sync.project.update_offer(),
            Some(crate::domain::UpdateOffer {
                from: Some("0.41.0"),
                to: "0.42.1"
            })
        );
        std::fs::write(&config_path, "whackagent_version: 0.42.1\n")?;
        sync.read_stamp();
        sync.rebuild(&[]);
        assert_eq!(sync.project.update_offer(), None);
        Ok(())
    }

    #[test]
    fn a_repo_without_config_has_no_versions() {
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(None),
            Some(plugin()),
            github,
            &git(),
            None,
        );
        sync.set_installed(Some("0.42.1"));
        sync.rebuild(&[]);
        assert_eq!(sync.project.versions, None);
    }

    #[test]
    fn a_fetch_is_due_once_its_ttl_passed() {
        let mut fetch = Fetch::default();
        assert!(fetch.is_due(Duration::from_secs(60)));
        fetch.start();
        assert!(!fetch.is_due(Duration::ZERO));
        fetch.finish(false);
        assert!(!fetch.is_due(Duration::from_secs(60)));
        assert!(fetch.is_due(Duration::ZERO));
    }
}
