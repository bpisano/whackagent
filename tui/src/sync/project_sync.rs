use std::{
    collections::BTreeMap,
    iter,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use super::Merge;
use crate::{
    domain::{
        Backend, Local, Machine, Plan, PluginVersions, Project, PullRequest, Session, SessionLink,
        SessionStatus, TaskKey, resolve,
    },
    sources::{
        Checkouts, ConfigError, Copies, FilesSource, Git, Listed, ProjectConfig, SourceError,
        TaskBranches, TaskSource, read_plans,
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
    /// A fetch that can't answer, its project stale until one does.
    fn failed() -> Self {
        Self {
            state: FetchState::Failed,
            ..Self::default()
        }
    }

    /// Whether a new fetch should start: none running, and none since `ttl`.
    pub(super) fn is_due(&self, ttl: Duration) -> bool {
        matches!(self.state, FetchState::Idle | FetchState::Failed)
            && self.last.is_none_or(|last| last.elapsed() >= ttl)
    }

    /// Whether the last fetch failed.
    const fn has_failed(&self) -> bool {
        matches!(self.state, FetchState::Failed | FetchState::Retrying)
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
    /// Sessions of this machine linked to its tasks.
    pub(super) links: Vec<SessionLink>,
    /// Branches whose worktree has work not pushed.
    pub(super) unpushed: Vec<String>,
    /// This machine, as claims name it.
    pub(super) machine: Option<Machine>,
    /// The whackagent version it is on and the one installed, none without a config.
    versions: Option<PluginVersions>,
    branches: Option<TaskBranches>,
    config_failed: bool,
    local_error: Option<SourceError>,
    listed: Option<Vec<Listed>>,
    prs: Vec<(TaskKey, PullRequest)>,
    plans: BTreeMap<TaskKey, Plan>,
}

impl ProjectSync {
    /// The project at `root` with `config`, its board picked by `remote_for`, its task branches
    /// read through `git`, starting from the `cached` project and merge of the last snapshot.
    pub(super) fn new(
        root: &Path,
        config: Result<Option<ProjectConfig>, ConfigError>,
        remote_for: impl FnOnce(&ProjectConfig) -> Option<Arc<dyn TaskSource>>,
        git: &Git,
        cached: Option<(Project, Merge)>,
    ) -> Self {
        let config_failed = config.is_err();
        let config = config.ok().flatten();
        let versions = config.as_ref().map(|config| PluginVersions {
            stamp: config.version.clone(),
            installed: None,
        });
        let mut project = Project::new(root);
        if let Some(config) = &config {
            project.backend = config.backend;
        }
        let remote = config.as_ref().and_then(remote_for);
        let unreachable = project.backend != Backend::Files && remote.is_none();
        let (project, merge) = match cached {
            Some((cached, merge)) if remote.is_some() => (cached, merge),
            Some((cached, _)) => (cached, Merge::default()),
            None => (project, Merge::default()),
        };
        let prs = project
            .tasks
            .iter()
            .filter_map(|task| Some((task.key.clone(), task.pr.clone()?)))
            .collect();
        Self {
            project,
            checkouts: Checkouts::main_only(root.to_path_buf()),
            branches: config
                .as_ref()
                .map(|config| TaskBranches::new(git.clone(), &config.branch_prefix, &config.tasks)),
            local: config.map(|config| {
                let copies = match config.backend {
                    Backend::Files => Copies::Everywhere,
                    Backend::Github | Backend::Plane => Copies::OwnBranch,
                };
                FilesSource::new(config.tasks, config.branch_prefix, copies)
            }),
            remote,
            board: if unreachable {
                Fetch::failed()
            } else {
                Fetch::default()
            },
            pull_requests: Fetch::default(),
            git_fetch: Fetch::default(),
            merge,
            links: Vec::new(),
            unpushed: Vec::new(),
            machine: None,
            versions,
            config_failed,
            local_error: None,
            listed: None,
            prs,
            plans: BTreeMap::new(),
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
            Ok(Listed::best(
                copies.map(|copy| (copy.task.branch.is_some(), copy)),
            ))
        });
        match read {
            Ok(listed) => {
                self.listed = Some(listed);
                self.local_error = None;
            }
            Err(error) => self.local_error = Some(error),
        }
    }

    /// Takes the board's answer; a failure keeps the last tasks and marks the project stale.
    pub(super) fn board_answered(&mut self, answer: Result<Vec<Listed>, SourceError>) {
        self.board.finish(answer.is_err());
        if let Ok(listed) = answer {
            self.merge.board_answered(
                listed.into_iter().map(|listed| listed.task),
                SystemTime::now(),
            );
        }
    }

    /// Takes `gh`'s answer; a failure keeps the last pull requests and marks the project stale.
    pub(super) fn pull_requests_answered(
        &mut self,
        answer: Result<Vec<(TaskKey, PullRequest)>, SourceError>,
    ) {
        self.pull_requests.finish(answer.is_err());
        if let Ok(prs) = answer {
            self.prs = prs;
        }
    }

    /// Builds the project from what is known, with its `sessions`. True when it changed.
    pub(super) fn rebuild(&mut self, sessions: &[Session]) -> bool {
        let mut project = Project::new(self.project.root());
        project.backend = self.project.backend;
        project.sessions = sessions
            .iter()
            .filter(|session| session.project == project.root())
            .cloned()
            .collect();
        project.tasks = match &self.listed {
            Some(listed) => self.merge.tasks(listed, &self.prs, SystemTime::now()),
            None => self.project.tasks.clone(),
        };
        project.links.clone_from(&self.links);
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
            links: &self.links,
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
            task.asking = task.target.as_ref().is_some_and(|target| {
                local.sessions.iter().any(|session| {
                    session.status == SessionStatus::Question && session.target() == *target
                })
            });
            task.plan = task
                .mark
                .as_ref()
                .filter(|mark| mark.shows_plan())
                .and_then(|_| self.plans.get(&task.key))
                .cloned();
        }
        project.stale = self.config_failed
            || self.local_error.is_some()
            || self.board.has_failed()
            || self.pull_requests.has_failed();
        let changed = project != self.project;
        self.project = project;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{Holder, Lock, LockPhase, Mark, Task, TaskId, TaskState},
        sources::{GithubSource, RunError, testing::FakeRunner},
        sync::Board,
    };
    use std::{path::PathBuf, time::Duration};

    fn github(config: &ProjectConfig) -> Option<Arc<dyn TaskSource>> {
        (config.backend == Backend::Github).then(|| {
            Arc::new(GithubSource::new(
                Arc::new(FakeRunner::answering("[]")),
                Path::new("/plugin"),
            )) as Arc<dyn TaskSource>
        })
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
            stderr: "offline".to_owned(),
        })
    }

    #[test]
    fn an_offline_board_keeps_the_cached_tasks_and_goes_stale() {
        let config = ProjectConfig {
            backend: Backend::Github,
            tasks: PathBuf::from("/nowhere"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let saved_at = SystemTime::now() - Duration::from_secs(60);
        let merge = Merge::from(Board::new(cached().tasks, saved_at));
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(Some(config)),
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
        assert!(sync.project.stale);
    }

    #[test]
    fn a_board_answer_clears_the_stale_mark() {
        let config = ProjectConfig {
            backend: Backend::Github,
            tasks: PathBuf::from("/nowhere"),
            branch_prefix: "wa/".to_owned(),
            version: None,
        };
        let mut sync = ProjectSync::new(Path::new("/repo"), Ok(Some(config)), github, &git(), None);
        sync.listed = Some(Vec::new());
        sync.board_answered(Err(offline()));
        sync.rebuild(&[]);
        sync.board_answered(Ok(Vec::new()));
        sync.rebuild(&[]);
        assert!(!sync.project.stale);
    }

    #[test]
    fn a_task_gets_the_pull_request_of_its_branch() {
        let mut sync = ProjectSync::new(
            Path::new("/repo"),
            Ok(None),
            github,
            &git(),
            Some((cached(), Merge::default())),
        );
        let pr = PullRequest {
            number: 31,
            state: crate::domain::PrState::Open,
            url: "u31".to_owned(),
            merged_at: None,
        };
        sync.pull_requests_answered(Ok(vec![(TaskKey::Number(TaskId(10)), pr.clone())]));
        sync.rebuild(&[]);
        assert_eq!(sync.project.tasks[0].pr, Some(pr));
    }

    #[test]
    fn keeps_the_sessions_of_its_repo() {
        let mut sync = ProjectSync::new(Path::new("/repo"), Ok(None), github, &git(), None);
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
        sync.links = vec![SessionLink::sample()];
        sync.machine = Some(Machine::new("me-mbp"));
        sync.rebuild(&[]);
        assert_eq!(sync.project.links, vec![SessionLink::sample()]);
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
        let mut sync = claimed_by("me-mbp:/repo");
        let asking = Session {
            status: SessionStatus::Question,
            ..Session::sample()
        };
        sync.rebuild(&[asking]);
        let task = &sync.project.tasks[0];
        assert_eq!(task.mark, Some(Mark::Working));
        assert!(task.plan.is_some());
        assert!(task.asking);
    }

    #[test]
    fn a_task_held_elsewhere_shows_no_plan() {
        let mut sync = claimed_by("alice-mbp:/Users/alice/repo");
        sync.rebuild(&[Session::sample()]);
        let task = &sync.project.tasks[0];
        assert!(matches!(task.mark, Some(Mark::Held(_))));
        assert_eq!(task.plan, None);
        assert!(!task.asking);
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
        let mut sync = ProjectSync::new(Path::new("/repo"), Ok(None), github, &git(), None);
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
