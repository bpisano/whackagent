use std::{
    path::PathBuf,
    sync::mpsc::{self, Sender},
    thread,
};

use super::{
    SyncConfig,
    collector::{Collector, Event},
};
use crate::{
    app::Msg,
    sources::{Watch, WatchError},
};

/// The sync, running on its own threads. Sends [`Msg::Projects`] and [`Msg::Progress`].
#[derive(Debug)]
pub struct Worker {
    events: Sender<Event>,
}

impl Worker {
    /// Starts the sync: the cached snapshot goes to `out` first, then live data as it lands.
    ///
    /// # Errors
    /// [`WatchError`] when the file watcher can't start.
    pub fn spawn(config: SyncConfig, out: Sender<Msg>) -> Result<Self, WatchError> {
        let (events, inbox) = mpsc::channel();
        let watched = events.clone();
        let watch = Watch::new(move |change| {
            // A closed inbox means the sync stopped: the change has no one left to tell.
            watched.send(Event::Files(change)).ok();
        })?;
        let collector = Collector::new(config, out, events.clone(), watch);
        thread::spawn(move || collector.run(&inbox));
        Ok(Self { events })
    }

    /// Keeps up to date the projects at `roots`, and only them.
    pub fn track(&self, roots: Vec<PathBuf>) {
        // A stopped sync has nothing to keep up to date.
        self.events.send(Event::Track(roots)).ok();
    }

    /// Asks every source to run now.
    pub fn refresh(&self) {
        // A stopped sync has nothing to refresh.
        self.events.send(Event::Refresh).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            Backend, Machine, Project, PullRequest, SyncTrouble, TaskId, TaskKey, TaskState,
            Workspaces,
        },
        sources::{
            PluginRoots, RunError, Runner, SystemRunner, WorkspaceJournal,
            testing::{self, AllAlive, FakeRunner, GitRepo},
        },
        sync::{Cache, Ttls},
    };
    use std::{
        collections::BTreeMap,
        fs,
        path::Path,
        sync::{
            Arc, Mutex, PoisonError,
            atomic::{AtomicUsize, Ordering},
            mpsc::{Receiver, RecvTimeoutError},
        },
        time::{Duration, Instant, SystemTime},
    };
    use tempfile::TempDir;

    const BRANCH: &str = "wa/10-add-collection";
    const QUIET: Duration = Duration::from_millis(300);

    type BoardAnswer = Arc<Mutex<Result<String, String>>>;

    /// Real `git`, a fake board printing `board`, `gh` without pull requests.
    struct BoardOverGit {
        board: BoardAnswer,
        prs: String,
        git_runs: Arc<AtomicUsize>,
    }

    impl Runner for BoardOverGit {
        fn run_with_input(
            &self,
            program: &Path,
            args: &[&str],
            cwd: &Path,
            input: Option<&str>,
        ) -> Result<String, RunError> {
            if program == Path::new("git") && args.first() != Some(&"ls-remote") {
                self.git_runs.fetch_add(1, Ordering::SeqCst);
                return SystemRunner.run_with_input(program, args, cwd, input);
            }
            if program == Path::new("gh") {
                return Ok(self.prs.clone());
            }
            if !program.ends_with("github-board") {
                return Ok("[]".to_owned());
            }
            self.board
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
                .map_err(|stderr| RunError::Failed {
                    program: program.to_path_buf(),
                    stderr,
                })
        }
    }

    /// A GitHub-board project pushing to a bare `origin`, with task #10 claimed in a worktree
    /// on its task branch, added to the TUI.
    struct Delivery {
        home: TempDir,
        repo: GitRepo,
        origin: TempDir,
        worktree: PathBuf,
        _worktrees: TempDir,
        git_runs: Arc<AtomicUsize>,
    }

    impl Delivery {
        fn new() -> anyhow::Result<Self> {
            let home = tempfile::tempdir()?;
            let origin = tempfile::tempdir()?;
            testing::git(origin.path(), &["init", "-q", "--bare", "-b", "main"])?;
            let repo = GitRepo::new()?;
            repo.commit(".whackagent/config.md", "---\ntasks:\n  backend: github\n")?;
            repo.commit(TASK_FILE, "---\nissue: 10\nstatus: coding\n---\n")?;
            repo.git(&["remote", "add", "origin", &origin.path().to_string_lossy()])?;
            repo.git(&["push", "-q", "origin", "main"])?;
            fs::File::options()
                .write(true)
                .open(repo.path().join(TASK_FILE))?
                .set_modified(SystemTime::now() - Duration::from_secs(60))?;
            let worktrees = tempfile::tempdir()?;
            let worktree = worktrees.path().canonicalize()?.join("10-add-collection");
            repo.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                BRANCH,
                &worktree.to_string_lossy(),
            ])?;
            Ok(Self {
                home,
                repo,
                origin,
                worktree,
                _worktrees: worktrees,
                git_runs: Arc::default(),
            })
        }

        fn start(
            &self,
            board: &BoardAnswer,
            ttls: Ttls,
        ) -> anyhow::Result<(Worker, Receiver<Msg>)> {
            self.start_with_prs(board, "[]", ttls)
        }

        fn start_with_prs(
            &self,
            board: &BoardAnswer,
            prs: &str,
            ttls: Ttls,
        ) -> anyhow::Result<(Worker, Receiver<Msg>)> {
            let (sender, inbox) = mpsc::channel();
            let config = SyncConfig {
                projects: vec![self.repo.path().canonicalize()?],
                claude_home: self.home.path().join(".claude"),
                cache: Cache::in_home(self.home.path()),
                plugins: PluginRoots::new(
                    Some(PathBuf::from("/plugin")),
                    self.home.path().join(".claude"),
                ),
                runner: Arc::new(BoardOverGit {
                    board: Arc::clone(board),
                    prs: prs.to_owned(),
                    git_runs: Arc::clone(&self.git_runs),
                }),
                processes: Arc::new(AllAlive),
                journal: WorkspaceJournal::in_home(self.home.path()),
                machine: Machine::new("test-mbp"),
                ttls,
            };
            Ok((Worker::spawn(config, sender)?, inbox))
        }

        /// What the implementer does: `status` in the worktree's task file.
        fn write_status(&self, status: &str) -> anyhow::Result<()> {
            fs::write(
                self.worktree.join(TASK_FILE),
                format!("---\nissue: 10\nstatus: {status}\n---\n"),
            )?;
            Ok(())
        }

        /// What the end of an autopilot round does: commit, push, remove the worktree.
        fn push_and_remove(&self) -> anyhow::Result<()> {
            testing::git(&self.worktree, &["commit", "-q", "-am", "deliver"])?;
            testing::git(&self.worktree, &["push", "-q", "origin", BRANCH])?;
            self.repo
                .git(&["worktree", "remove", &self.worktree.to_string_lossy()])?;
            Ok(())
        }
    }

    fn answer(state: &str) -> BoardAnswer {
        Arc::new(Mutex::new(Ok(board_json(state))))
    }

    fn set(board: &BoardAnswer, state: &str) {
        *board.lock().unwrap_or_else(PoisonError::into_inner) = Ok(board_json(state));
    }

    /// The projects shown once the fetches `refresh` asked for answered and the sync went quiet,
    /// `shown` when nothing changed.
    fn after_refresh(
        worker: &Worker,
        inbox: &Receiver<Msg>,
        mut shown: Vec<Project>,
    ) -> anyhow::Result<Vec<Project>> {
        worker.refresh();
        let deadline = Instant::now() + WAIT;
        let mut settled = false;
        loop {
            let wait = if settled {
                QUIET
            } else {
                deadline.saturating_duration_since(Instant::now())
            };
            match inbox.recv_timeout(wait) {
                Ok(Msg::Projects(projects)) => shown = projects,
                Ok(Msg::Progress(None)) => settled = true,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if settled => return Ok(shown),
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn branch_of(projects: &[Project]) -> Option<&str> {
        projects
            .iter()
            .flat_map(|project| &project.tasks)
            .find(|task| task.id() == Some(TaskId(10)))
            .and_then(|task| task.branch.as_deref())
    }

    const TASK_FILE: &str = ".whackagent/tasks/10-add-collection.md";
    const WAIT: Duration = Duration::from_secs(3);
    const LONG: Duration = Duration::from_secs(600);

    /// A repo with one task file, added to the TUI.
    struct Fixture {
        home: TempDir,
        repo: PathBuf,
        _repo_dir: TempDir,
    }

    impl Fixture {
        fn new(backend: &str) -> anyhow::Result<Self> {
            let home = tempfile::tempdir()?;
            let repo_dir = tempfile::tempdir()?;
            let repo = repo_dir.path().canonicalize()?;
            fs::create_dir_all(repo.join(".whackagent/tasks"))?;
            fs::write(
                repo.join(".whackagent/config.md"),
                format!("---\ntasks:\n  backend: {backend}\n"),
            )?;
            let fixture = Self {
                home,
                repo,
                _repo_dir: repo_dir,
            };
            fixture.write_task("coding")?;
            Ok(fixture)
        }

        fn write_task(&self, status: &str) -> anyhow::Result<()> {
            fs::write(
                self.repo.join(TASK_FILE),
                format!("---\nissue: 10\nstatus: {status}\n---\n"),
            )?;
            Ok(())
        }

        fn cache(&self) -> Cache {
            Cache::in_home(self.home.path())
        }

        /// A runner playing `git` for this repo, `gh` without pull requests, and a board
        /// printing `board`.
        fn runner(&self, board: BoardAnswer) -> FakeRunner {
            self.runner_with_prs(board, Arc::new(Mutex::new(Ok("[]".to_owned()))))
        }

        /// A runner playing `git` for this repo, a board printing `board` and `gh` printing `prs`.
        fn runner_with_prs(&self, board: BoardAnswer, prs: BoardAnswer) -> FakeRunner {
            let repo = self.repo.clone();
            let answer = |answer: &BoardAnswer| {
                answer
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
                    .map_err(|stderr| RunError::Failed {
                        program: PathBuf::from("gh"),
                        stderr,
                    })
            };
            FakeRunner::with(move |command| {
                if command.starts_with("git rev-parse") {
                    Ok(format!("{}/.git\n", repo.display()))
                } else if command.starts_with("git worktree") {
                    Ok(format!(
                        "worktree {}\nbranch refs/heads/main\n",
                        repo.display()
                    ))
                } else if command.contains("-board list") {
                    answer(&board)
                } else if command.starts_with("gh pr list") {
                    answer(&prs)
                } else {
                    Ok("[]".to_owned())
                }
            })
        }

        fn start(&self, runner: FakeRunner, ttls: Ttls) -> anyhow::Result<(Worker, Receiver<Msg>)> {
            let (sender, inbox) = mpsc::channel();
            let config = SyncConfig {
                projects: vec![self.repo.clone()],
                claude_home: self.home.path().join(".claude"),
                cache: self.cache(),
                plugins: PluginRoots::new(
                    Some(PathBuf::from("/plugin")),
                    self.home.path().join(".claude"),
                ),
                runner: Arc::new(runner),
                processes: Arc::new(AllAlive),
                journal: WorkspaceJournal::in_home(self.home.path()),
                machine: Machine::new("test-mbp"),
                ttls,
            };
            Ok((Worker::spawn(config, sender)?, inbox))
        }
    }

    fn ttls(board: Duration) -> Ttls {
        Ttls {
            board,
            pull_requests: LONG,
            release: LONG,
        }
    }

    fn board_json(state: &str) -> String {
        format!(r#"[{{"number": 10, "title": "Add collection", "state": "{state}"}}]"#)
    }

    /// The first projects `inbox` sends that `wanted` accepts, within `WAIT`.
    fn wait_for(
        inbox: &Receiver<Msg>,
        wanted: impl Fn(&[Project]) -> bool,
    ) -> anyhow::Result<Vec<Project>> {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if let Msg::Projects(projects) = inbox.recv_timeout(left)?
                && wanted(&projects)
            {
                return Ok(projects);
            }
        }
    }

    fn state_of(projects: &[Project]) -> Option<TaskState> {
        projects
            .iter()
            .flat_map(|project| &project.tasks)
            .find(|task| task.id() == Some(TaskId(10)))
            .map(|task| task.state)
    }

    #[test]
    fn sends_the_cached_snapshot_first() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let mut cached = Project::new(&fixture.repo);
        cached.trouble = Some(SyncTrouble::Offline);
        fixture
            .cache()
            .save(std::slice::from_ref(&cached), &BTreeMap::new())?;
        let (_worker, inbox) = fixture.start(FakeRunner::answering("[]"), ttls(LONG))?;
        cached.trouble = None;
        assert_eq!(inbox.recv_timeout(WAIT)?, Msg::Projects(vec![cached]));
        Ok(())
    }

    #[test]
    fn only_the_added_projects_show_whatever_sessions_run() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let cached = Project::new("/cached/weathr");
        fixture.cache().save(&[cached], &BTreeMap::new())?;
        let sessions = fixture.home.path().join(".claude/sessions");
        fs::create_dir_all(&sessions)?;
        fs::write(
            sessions.join("1.json"),
            r#"{"pid":1,"sessionId":"s1","cwd":"/elsewhere","kind":"interactive"}"#,
        )?;
        let (worker, inbox) = fixture.start(fixture.runner(answer("coding")), ttls(LONG))?;
        let roots = |projects: &[Project]| -> Vec<PathBuf> {
            projects.iter().map(|project| project.root().to_path_buf()).collect()
        };
        assert_eq!(inbox.recv_timeout(WAIT)?, Msg::Projects(Vec::new()));
        let shown = wait_for(&inbox, |projects| !projects.is_empty())?;
        assert_eq!(roots(&shown), std::slice::from_ref(&fixture.repo));
        let added = tempfile::tempdir()?;
        let added = added.path().canonicalize()?;
        worker.track(vec![added.clone()]);
        let shown = wait_for(&inbox, |projects| !roots(projects).contains(&fixture.repo))?;
        assert_eq!(roots(&shown), [added]);
        Ok(())
    }

    #[test]
    fn an_added_linked_worktree_has_the_sessions_running_in_it() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let worktree = tempfile::tempdir()?;
        let worktree = worktree.path().canonicalize()?;
        // Git answers the main checkout's `.git` in the worktree too.
        fs::write(worktree.join(".git"), "gitdir: elsewhere")?;
        let sessions = fixture.home.path().join(".claude/sessions");
        fs::create_dir_all(&sessions)?;
        fs::write(
            sessions.join("1.json"),
            format!(
                r#"{{"pid":1,"sessionId":"s1","cwd":"{}","kind":"interactive"}}"#,
                worktree.display()
            ),
        )?;
        let (worker, inbox) = fixture.start(fixture.runner(answer("coding")), ttls(LONG))?;
        worker.track(vec![fixture.repo.clone(), worktree.clone()]);
        let shown = wait_for(&inbox, |projects| {
            projects.iter().any(|project| !project.sessions.is_empty() && project.root() == worktree)
        })?;
        let main = shown.iter().find(|project| project.root() == fixture.repo);
        assert!(main.is_some_and(|project| project.sessions.is_empty()));
        Ok(())
    }

    #[test]
    fn without_any_project_the_first_sync_still_ends() -> anyhow::Result<()> {
        let empty = tempfile::tempdir()?;
        let (sender, inbox) = mpsc::channel();
        let config = SyncConfig {
            projects: Vec::new(),
            claude_home: empty.path().join(".claude"),
            cache: Cache::in_home(empty.path()),
            plugins: PluginRoots::new(None, empty.path().join(".claude")),
            runner: Arc::new(FakeRunner::answering("")),
            processes: Arc::new(AllAlive),
            journal: WorkspaceJournal::in_home(empty.path()),
            machine: Machine::new("test-mbp"),
            ttls: ttls(LONG),
        };
        let _worker = Worker::spawn(config, sender)?;
        let mut sent = Vec::new();
        while !(sent.contains(&Msg::Progress(None)) && sent.contains(&Msg::Projects(Vec::new()))) {
            sent.push(inbox.recv_timeout(WAIT)?);
        }
        Ok(())
    }

    #[test]
    fn a_config_written_later_loads_the_board() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let whackagent = fixture.repo.join(".whackagent");
        fs::remove_dir_all(&whackagent)?;
        let (_worker, inbox) = fixture.start(fixture.runner(answer("coding")), ttls(LONG))?;
        wait_for(&inbox, |projects| {
            projects.first().is_some_and(|project| project.needs_setup)
        })?;
        fs::create_dir_all(whackagent.join("tasks"))?;
        thread::sleep(QUIET);
        fs::write(whackagent.join("config.md"), "---\ntasks:\n  backend: github\n")?;
        let shown = wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        assert!(!shown[0].needs_setup);
        assert_eq!(shown[0].backend, Backend::Github);
        Ok(())
    }

    #[test]
    fn a_snapshot_saved_stale_shows_no_trouble_while_sources_answer() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        let mut cached = Project::new(&fixture.repo);
        cached.backend = Backend::Github;
        fixture
            .cache()
            .save(std::slice::from_ref(&cached), &BTreeMap::new())?;
        let path = fixture.home.path().join(".cache/whackagent/snapshot.json");
        let saved = fs::read_to_string(&path)?.replace(r#""backend""#, r#""stale":true,"backend""#);
        fs::write(&path, saved)?;
        let board = Arc::new(Mutex::new(Ok(board_json("coding"))));
        let (_worker, inbox) = fixture.start(fixture.runner(board), ttls(LONG))?;
        let deadline = Instant::now() + WAIT;
        let mut answered = false;
        while !answered {
            let left = deadline.saturating_duration_since(Instant::now());
            if let Msg::Projects(projects) = inbox.recv_timeout(left)? {
                assert!(
                    projects.iter().all(|project| project.trouble.is_none()),
                    "{projects:?}"
                );
                answered = state_of(&projects) == Some(TaskState::Coding);
            }
        }
        while let Ok(msg) = inbox.recv_timeout(QUIET) {
            if let Msg::Projects(projects) = msg {
                assert!(projects.iter().all(|project| project.trouble.is_none()));
            }
        }
        Ok(())
    }

    #[test]
    fn a_worktree_status_change_shows_within_a_second() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let runner = fixture.runner(Arc::new(Mutex::new(Ok("[]".to_owned()))));
        let (_worker, inbox) = fixture.start(runner, ttls(LONG))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        let written = Instant::now();
        fixture.write_task("to-test")?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        assert!(
            written.elapsed() < Duration::from_secs(1),
            "shown after {:?}",
            written.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_journal_line_shows_within_a_second() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let runner = fixture.runner(answer("coding"));
        let (_worker, inbox) = fixture.start(runner, ttls(LONG))?;
        wait_for(&inbox, |projects| state_of(projects).is_some())?;
        let journal = fixture
            .home
            .path()
            .join(".cache/whackagent/workspaces.jsonl");
        let written = Instant::now();
        fs::write(
            journal,
            "{\"event\":\"launch\",\"ws\":\"W1\",\"kind\":\"Code\",\"project\":\"/p\",\"at\":1}\n",
        )?;
        loop {
            let left = WAIT.saturating_sub(written.elapsed());
            if let Msg::Workspaces(workspaces) = inbox.recv_timeout(left)? {
                assert_ne!(workspaces, Workspaces::default());
                break;
            }
        }
        assert!(
            written.elapsed() < Duration::from_secs(1),
            "shown after {:?}",
            written.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_task_folder_made_after_launch_shows_its_tasks() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        fs::remove_dir_all(fixture.repo.join(".whackagent/tasks"))?;
        let runner = fixture.runner(answer("coding"));
        let (_worker, inbox) = fixture.start(runner, ttls(LONG))?;
        wait_for(&inbox, |projects| !projects.is_empty())?;
        fs::create_dir_all(fixture.repo.join(".whackagent/tasks"))?;
        fixture.write_task("to-test")?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        Ok(())
    }

    #[test]
    fn a_board_move_shows_within_its_ttl() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        let board = Arc::new(Mutex::new(Ok(board_json("coding"))));
        let ttl = Duration::from_millis(200);
        let (_worker, inbox) =
            fixture.start(fixture.runner(Arc::clone(&board)), ttls(ttl))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        *board.lock().unwrap_or_else(PoisonError::into_inner) = Ok(board_json("to-close"));
        let moved = Instant::now();
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToClose)
        })?;
        assert!(
            moved.elapsed() < ttl * 2,
            "shown after {:?}",
            moved.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_merged_pull_request_shows_done_within_its_ttl_while_the_board_lags() -> anyhow::Result<()>
    {
        let fixture = Fixture::new("github")?;
        let board = answer("to-close");
        let prs: BoardAnswer = Arc::new(Mutex::new(Ok("[]".to_owned())));
        let ttl = Duration::from_millis(200);
        let fast_prs = Ttls {
            pull_requests: ttl,
            ..ttls(LONG)
        };
        let runner = || fixture.runner_with_prs(Arc::clone(&board), Arc::clone(&prs));
        let (worker, inbox) = fixture.start(runner(), fast_prs)?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToClose)
        })?;
        let merged_at = humantime::format_rfc3339_seconds(SystemTime::now() - QUIET);
        *prs.lock().unwrap_or_else(PoisonError::into_inner) = Ok(format!(
            r#"[{{"number": 30, "state": "MERGED", "isDraft": false, "headRefName": "{BRANCH}",
                "url": "u30", "mergedAt": "{merged_at}"}}]"#
        ));
        let merged = Instant::now();
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Done)
        })?;
        assert!(
            merged.elapsed() < ttl * 2,
            "shown after {:?}",
            merged.elapsed()
        );
        drop((worker, inbox));

        *prs.lock().unwrap_or_else(PoisonError::into_inner) = Err("offline".to_owned());
        let (worker, inbox) = fixture.start(runner(), ttls(LONG))?;
        let cached = wait_for(&inbox, |_| true)?;
        let restarted = after_refresh(&worker, &inbox, cached)?;
        assert_eq!(state_of(&restarted), Some(TaskState::Done));
        *board.lock().unwrap_or_else(PoisonError::into_inner) = Ok("[]".to_owned());
        let closed = after_refresh(&worker, &inbox, restarted)?;
        let done_at = closed
            .iter()
            .flat_map(|project| &project.tasks)
            .find(|task| task.id() == Some(TaskId(10)))
            .and_then(|task| task.done_at);
        assert_eq!(
            (state_of(&closed), done_at),
            (
                Some(TaskState::Done),
                Some(humantime::parse_rfc3339(&merged_at.to_string())?)
            )
        );
        Ok(())
    }

    #[test]
    fn an_offline_board_keeps_its_tasks_and_says_so() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        let mut cached = Project::new(&fixture.repo);
        cached.backend = Backend::Github;
        cached.tasks = vec![crate::domain::Task::new(
            TaskKey::Number(TaskId(12)),
            "Show the board",
            TaskState::Todo,
        )];
        fixture
            .cache()
            .save(std::slice::from_ref(&cached), &BTreeMap::new())?;
        let offline = Arc::new(Mutex::new(Err(
            "error connecting to api.github.com".to_owned()
        )));
        let (_worker, inbox) = fixture.start(fixture.runner(offline), ttls(LONG))?;
        let projects = wait_for(&inbox, |projects| {
            projects
                .iter()
                .any(|project| project.trouble == Some(SyncTrouble::Offline))
        })?;
        let titles: Vec<&str> = projects
            .iter()
            .flat_map(|project| &project.tasks)
            .map(|task| task.title.as_str())
            .collect();
        assert!(titles.contains(&"Show the board"), "tasks: {titles:?}");
        Ok(())
    }

    #[test]
    fn a_plane_project_says_its_backend_is_unsupported() -> anyhow::Result<()> {
        let fixture = Fixture::new("plane")?;
        let runner = Arc::new(fixture.runner(Arc::new(Mutex::new(Ok(board_json("to-test"))))));
        let (sender, inbox) = mpsc::channel();
        let config = SyncConfig {
            projects: vec![fixture.repo.clone()],
            claude_home: fixture.home.path().join(".claude"),
            cache: fixture.cache(),
            plugins: PluginRoots::new(
                Some(PathBuf::from("/plugin")),
                fixture.home.path().join(".claude"),
            ),
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            processes: Arc::new(AllAlive),
            journal: WorkspaceJournal::in_home(fixture.home.path()),
            machine: Machine::new("test-mbp"),
            ttls: ttls(LONG),
        };
        let _worker = Worker::spawn(config, sender)?;
        wait_for(&inbox, |projects| {
            projects
                .iter()
                .any(|project| project.trouble == Some(SyncTrouble::BackendUnsupported))
        })?;
        assert!(
            runner
                .calls()
                .iter()
                .all(|call| !call.contains("-board list"))
        );
        Ok(())
    }

    #[test]
    fn pull_requests_stay_shown_until_gh_answers() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        let mut cached = Project::new(&fixture.repo);
        cached.backend = Backend::Github;
        cached.tasks = vec![crate::domain::Task {
            pr: Some(PullRequest {
                number: 30,
                state: crate::domain::PrState::Open,
                url: "u30".to_owned(),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..crate::domain::Task::new(
                TaskKey::Number(TaskId(10)),
                "Add collection",
                TaskState::Coding,
            )
        }];
        fixture
            .cache()
            .save(std::slice::from_ref(&cached), &BTreeMap::new())?;
        let repo = fixture.repo.clone();
        let runner = FakeRunner::with(move |command| {
            if command.starts_with("git rev-parse") {
                Ok(format!("{}/.git\n", repo.display()))
            } else if command.starts_with("git worktree") {
                Ok(format!(
                    "worktree {}\nbranch refs/heads/main\n",
                    repo.display()
                ))
            } else if command.contains("-board list") {
                Ok(board_json("coding"))
            } else if command.starts_with("gh pr list") {
                thread::sleep(QUIET * 2);
                Ok(format!(
                    r#"[{{"number": 31, "state": "OPEN", "isDraft": false,
                        "headRefName": "{BRANCH}", "url": "u31", "mergedAt": null}}]"#
                ))
            } else {
                Ok("[]".to_owned())
            }
        });
        let (_worker, inbox) = fixture.start(runner, ttls(LONG))?;
        let pr_of = |projects: &[Project]| {
            projects
                .iter()
                .flat_map(|project| &project.tasks)
                .find(|task| task.id() == Some(TaskId(10)))
                .and_then(|task| task.pr.as_ref().map(|pr| pr.number))
        };
        let mut shown = Vec::new();
        let deadline = Instant::now() + WAIT;
        while shown.last() != Some(&Some(31)) {
            let left = deadline.saturating_duration_since(Instant::now());
            if let Msg::Projects(projects) = inbox.recv_timeout(left)? {
                shown.push(pr_of(&projects));
            }
        }
        assert!(
            shown.iter().all(Option::is_some),
            "pull requests shown: {shown:?}"
        );
        Ok(())
    }

    #[test]
    fn a_board_stamp_fetches_its_board_without_waiting_the_ttl() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        fs::create_dir_all(fixture.repo.join(".git/whackagent"))?;
        fs::write(
            fixture.repo.join(".git/whackagent/github-cache.json"),
            r#"{"owner": "bpisano", "project_number": 3}"#,
        )?;
        let runner = Arc::new(fixture.runner(answer("coding")));
        let (sender, inbox) = mpsc::channel();
        let config = SyncConfig {
            projects: vec![fixture.repo.clone()],
            claude_home: fixture.home.path().join(".claude"),
            cache: fixture.cache(),
            plugins: PluginRoots::new(
                Some(PathBuf::from("/plugin")),
                fixture.home.path().join(".claude"),
            ),
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            processes: Arc::new(AllAlive),
            journal: WorkspaceJournal::in_home(fixture.home.path()),
            machine: Machine::new("test-mbp"),
            ttls: ttls(LONG),
        };
        let _worker = Worker::spawn(config, sender)?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        let board_calls = || {
            runner
                .calls()
                .iter()
                .filter(|call| call.contains("github-board list"))
                .count()
        };
        let stamps = fixture.cache().board_stamps();
        fs::write(stamps.join("someone-9.stamp"), "claim")?;
        thread::sleep(Duration::from_secs(1));
        assert_eq!(board_calls(), 1, "another board's stamp fetched this one");
        let stamped = Instant::now();
        fs::write(stamps.join("bpisano-3.stamp"), "claim")?;
        while board_calls() < 2 && stamped.elapsed() < WAIT {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            board_calls() == 2 && stamped.elapsed() < Duration::from_secs(1),
            "fetched {} times after {:?}",
            board_calls(),
            stamped.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_quiet_repo_runs_no_git() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        let (_worker, inbox) = delivery.start(&answer("coding"), ttls(LONG))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        // The first fetch and the reads it causes.
        thread::sleep(QUIET * 4);
        let runs = delivery.git_runs.load(Ordering::SeqCst);
        thread::sleep(QUIET * 4);
        assert_eq!(delivery.git_runs.load(Ordering::SeqCst), runs);
        Ok(())
    }

    #[test]
    fn a_pushed_delivery_shows_at_once_and_survives_a_restart() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        let board = answer("coding");
        let (worker, inbox) = delivery.start(&board, ttls(LONG))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        let delivered = Instant::now();
        delivery.write_status("to-test")?;
        delivery.push_and_remove()?;
        let shown = wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        assert!(
            delivered.elapsed() < Duration::from_secs(1),
            "shown after {:?}",
            delivered.elapsed()
        );
        let lagging = after_refresh(&worker, &inbox, shown)?;
        assert_eq!(
            (state_of(&lagging), branch_of(&lagging)),
            (Some(TaskState::ToTest), Some(BRANCH))
        );
        drop((worker, inbox));

        let (worker, inbox) = delivery.start(&board, ttls(LONG))?;
        let cached = wait_for(&inbox, |_| true)?;
        let restarted = after_refresh(&worker, &inbox, cached)?;
        assert_eq!(state_of(&restarted), Some(TaskState::ToTest));
        set(&board, "to-test");
        let agreed = after_refresh(&worker, &inbox, restarted)?;
        assert_eq!(state_of(&agreed), Some(TaskState::ToTest));
        set(&board, "done");
        let closed = after_refresh(&worker, &inbox, agreed)?;
        assert_eq!(state_of(&closed), Some(TaskState::Done));
        Ok(())
    }

    #[test]
    fn a_delivery_pushed_while_closed_shows_from_its_branch() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        let board = answer("coding");
        let (worker, inbox) = delivery.start(&board, ttls(LONG))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        delivery.write_status("to-test")?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        drop((worker, inbox));
        delivery.push_and_remove()?;

        let (worker, inbox) = delivery.start(&board, ttls(LONG))?;
        let cached = wait_for(&inbox, |_| true)?;
        let restarted = after_refresh(&worker, &inbox, cached)?;
        assert_eq!(
            (state_of(&restarted), branch_of(&restarted)),
            (Some(TaskState::ToTest), Some(BRANCH))
        );
        Ok(())
    }

    #[test]
    fn stale_copies_in_a_sprint_test_worktree_change_no_task() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        delivery.write_status("to-test")?;
        testing::git(&delivery.worktree, &["commit", "-q", "-am", "deliver"])?;
        let sprint = delivery.worktree.with_file_name("sprint-test");
        delivery.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "sprint/x-test",
            &sprint.to_string_lossy(),
        ])?;
        let board: BoardAnswer = Arc::new(Mutex::new(Ok(r#"[
            {"number": 6, "title": "Add traits", "state": "done"},
            {"number": 10, "title": "Add collection", "state": "to-test"}]"#
            .to_owned())));
        let (worker, inbox) = delivery.start(&board, ttls(LONG))?;
        let shown = wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        for (file, number) in [(TASK_FILE, 10), (".whackagent/tasks/6-add-traits.md", 6)] {
            fs::write(
                sprint.join(file),
                format!("---\nissue: {number}\nstatus: to-close\n---\n"),
            )?;
        }
        let shown = after_refresh(&worker, &inbox, shown)?;
        let tasks: Vec<_> = shown
            .iter()
            .flat_map(|project| &project.tasks)
            .map(|task| (task.id(), task.state, task.branch.as_deref()))
            .collect();
        assert_eq!(
            tasks,
            vec![(Some(TaskId(10)), TaskState::ToTest, Some(BRANCH))]
        );
        Ok(())
    }

    #[test]
    fn sibling_branch_copies_and_a_merged_task_file_change_no_task() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        delivery.write_status("to-test")?;
        testing::git(&delivery.worktree, &["commit", "-q", "-am", "deliver"])?;
        let checkout = |name: &str| -> anyhow::Result<PathBuf> {
            let path = delivery.worktree.with_file_name(name);
            delivery.repo.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                &format!("wa/{name}"),
                &path.to_string_lossy(),
            ])?;
            Ok(path)
        };
        let (sibling, merged) = (checkout("12-add-panel")?, checkout("6-add-traits")?);
        let board: BoardAnswer = Arc::new(Mutex::new(Ok(r#"[
            {"number": 6, "title": "Add traits", "state": "done"},
            {"number": 10, "title": "Add collection", "state": "to-test"}]"#
            .to_owned())));
        // Merged an hour ago: a done task shows only while its merge is recent.
        let merged_at =
            humantime::format_rfc3339_seconds(SystemTime::now() - Duration::from_hours(1));
        let prs = format!(
            r#"[{{"number": 17, "state": "MERGED", "isDraft": false,
            "headRefName": "wa/6-add-traits", "url": "u17", "mergedAt": "{merged_at}"}}]"#
        );
        let (worker, inbox) = delivery.start_with_prs(&board, &prs, ttls(LONG))?;
        let shown = wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        thread::sleep(Duration::from_secs(1));
        testing::commit(
            &sibling,
            TASK_FILE,
            "---\nissue: 10\nstatus: todo\n---\n",
            None,
        )?;
        testing::commit(
            &merged,
            ".whackagent/tasks/6-add-traits.md",
            "---\nissue: 6\nstatus: to-close\n---\n",
            None,
        )?;
        let shown = after_refresh(&worker, &inbox, shown)?;
        let tasks: Vec<_> = shown
            .iter()
            .flat_map(|project| &project.tasks)
            .map(|task| (task.id(), task.state, task.branch.as_deref()))
            .collect();
        assert_eq!(
            tasks,
            vec![
                (Some(TaskId(10)), TaskState::ToTest, Some(BRANCH)),
                (Some(TaskId(6)), TaskState::Done, Some("wa/6-add-traits")),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_teammate_push_shows_after_the_next_fetch() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        let teammate = tempfile::tempdir()?;
        let clone = teammate.path().join("clone");
        testing::git(
            teammate.path(),
            &[
                "clone",
                "-q",
                &delivery.origin.path().to_string_lossy(),
                &clone.to_string_lossy(),
            ],
        )?;
        let board = answer("coding");
        let ttl = Duration::from_millis(300);
        let (_worker, inbox) = delivery.start(&board, ttls(ttl))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        thread::sleep(Duration::from_secs(1));
        testing::git(&clone, &["checkout", "-q", "-b", BRANCH])?;
        testing::commit(
            &clone,
            TASK_FILE,
            "---\nissue: 10\nstatus: to-test\n---\n",
            None,
        )?;
        testing::git(&clone, &["push", "-q", "origin", "HEAD"])?;
        let pushed = Instant::now();
        let shown = wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        assert!(
            pushed.elapsed() < ttl * 3,
            "shown after {:?}",
            pushed.elapsed()
        );
        assert_eq!(branch_of(&shown), Some(BRANCH));
        Ok(())
    }
}
