use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{Board, Cache, Merge, project_sync::ProjectSync};
use crate::{
    app::{Msg, SyncProgress},
    domain::{Backend, Machine, Project, PullRequest, Session, SessionLink, TaskKey},
    sources::{
        Change, Git, GithubSource, LinksSource, Listed, PlaneSource, Processes, ProjectConfig,
        ProjectFinder, PullRequests, RunError, Runner, SessionsSource, SourceError, TaskSource,
        Watch, WatchError, github_stamp,
    },
};

const GIT_FOLDER: &str = ".git";
/// Quiet time after a board stamp before the board is fetched: one write touches it in a burst.
const STAMP_DEBOUNCE: Duration = Duration::from_millis(300);
/// Watched with what they hold: branch tips, loose and logged.
const REF_FOLDERS: [&str; 2] = [".git/refs", ".git/logs/refs"];
/// What moves when git writes a ref, inside `.git`: a push, a fetch, a commit, a `pack-refs`.
const REF_PATHS: [&str; 4] = ["refs", "logs/refs", "packed-refs", "FETCH_HEAD"];

/// How often each source runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ttls {
    /// Remote boards: `github-board list`, `plane-board list`; `git fetch` too.
    pub board: Duration,
    /// `gh pr list`.
    pub pull_requests: Duration,
    /// Worktrees and the projects found from transcripts.
    pub git: Duration,
    /// Claude sessions and their transcripts.
    pub sessions: Duration,
}

impl Default for Ttls {
    fn default() -> Self {
        Self {
            board: Duration::from_secs(30),
            pull_requests: Duration::from_secs(20),
            git: Duration::from_secs(10),
            sessions: Duration::from_secs(2),
        }
    }
}

/// Where the sync reads and what it runs with.
pub struct SyncConfig {
    /// Claude's folder, `~/.claude`.
    pub claude_home: PathBuf,
    /// The snapshot shown at launch.
    pub cache: Cache,
    /// The plugin folder holding `scripts/`, none when it can't be found: boards go stale.
    pub plugin_root: Option<PathBuf>,
    /// Runs `git`, `gh` and the board scripts.
    pub runner: Arc<dyn Runner>,
    /// Tells which Claude processes still run.
    pub processes: Arc<dyn Processes>,
    /// The sessions of this machine linked to tasks.
    pub links: LinksSource,
    /// This machine, as board claims name it.
    pub machine: Machine,
    /// How often each source runs.
    pub ttls: Ttls,
}

/// What the sync thread waits on.
#[derive(Debug)]
enum Event {
    Board(PathBuf, Result<Vec<Listed>, SourceError>),
    PullRequests(PathBuf, Result<Vec<(TaskKey, PullRequest)>, SourceError>),
    Fetched(PathBuf, Result<(), RunError>),
    Files(Change),
    Refresh,
}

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

    /// Asks every source to run now.
    pub fn refresh(&self) {
        // A stopped sync has nothing to refresh.
        self.events.send(Event::Refresh).ok();
    }
}

/// The sync thread's state.
struct Collector {
    config: SyncConfig,
    out: Sender<Msg>,
    events: Sender<Event>,
    watch: Watch,
    git: Git,
    sessions_source: SessionsSource,
    finder: ProjectFinder,
    pull_requests: PullRequests,
    roots: HashMap<PathBuf, PathBuf>,
    projects: BTreeMap<PathBuf, ProjectSync>,
    cached: HashMap<PathBuf, (Project, Merge)>,
    sessions: Vec<Session>,
    links: BTreeMap<PathBuf, Vec<SessionLink>>,
    /// Projects whose task files or refs changed since their last read: true when refs moved.
    touched: BTreeMap<PathBuf, bool>,
    /// The folder the board scripts stamp after each write, none when it can't be watched.
    stamps: Option<PathBuf>,
    /// Projects whose board was stamped, with when their board is fetched.
    stamped: BTreeMap<PathBuf, Instant>,
    progress: SyncProgress,
    discovered_at: Option<Instant>,
    sessions_at: Option<Instant>,
    changed: bool,
}

impl Collector {
    fn new(config: SyncConfig, out: Sender<Msg>, events: Sender<Event>, mut watch: Watch) -> Self {
        let stamps = watch_stamps(&mut watch, &config.cache.board_stamps());
        Self {
            stamps,
            stamped: BTreeMap::new(),
            git: Git::new(Arc::clone(&config.runner)),
            sessions_source: SessionsSource::new(
                &config.claude_home,
                Arc::clone(&config.processes),
            ),
            finder: ProjectFinder::new(&config.claude_home),
            pull_requests: PullRequests::new(Arc::clone(&config.runner)),
            config,
            out,
            events,
            watch,
            roots: HashMap::new(),
            projects: BTreeMap::new(),
            cached: HashMap::new(),
            sessions: Vec::new(),
            links: BTreeMap::new(),
            touched: BTreeMap::new(),
            progress: SyncProgress { done: 0, total: 0 },
            discovered_at: None,
            sessions_at: None,
            changed: false,
        }
    }

    fn run(mut self, inbox: &Receiver<Event>) {
        if !self.load_snapshot() {
            return;
        }
        let tick = self.tick();
        loop {
            self.round();
            let wait = self.stamped.values().min().map_or(tick, |at| {
                at.saturating_duration_since(Instant::now()).min(tick)
            });
            match inbox.recv_timeout(wait) {
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            while let Ok(event) = inbox.try_recv() {
                self.handle(event);
            }
            self.reread_touched();
            if self.changed && !self.publish() {
                return;
            }
        }
    }

    /// Sends the cached snapshot. False when the UI is gone.
    fn load_snapshot(&mut self) -> bool {
        // A snapshot from an older build can't be read: the next save replaces it.
        let Ok(Some(mut snapshot)) = self.config.cache.load() else {
            return true;
        };
        let saved_at = snapshot.saved_at;
        self.cached = snapshot
            .projects
            .iter()
            .map(|project| {
                let merge = snapshot
                    .merges
                    .remove(project.root())
                    .unwrap_or_else(|| Merge::from(Board::new(project.tasks.clone(), saved_at)));
                (project.root().to_path_buf(), (project.clone(), merge))
            })
            .collect();
        self.out.send(Msg::Projects(snapshot.projects)).is_ok()
    }

    fn tick(&self) -> Duration {
        self.config.ttls.sessions.min(self.config.ttls.git)
    }

    fn round(&mut self) {
        let ttls = self.config.ttls;
        let now = Instant::now();
        let (due, waiting) = std::mem::take(&mut self.stamped)
            .into_iter()
            .partition(|(_, at)| *at <= now);
        self.stamped = waiting;
        for (root, _) in due {
            if let Some(sync) = self.projects.get_mut(&root) {
                sync.board.last = None;
            }
        }
        if self.discovered_at.is_none_or(|at| at.elapsed() >= ttls.git) {
            self.discovered_at = Some(Instant::now());
            self.roots.clear();
            self.discover();
            let roots: Vec<PathBuf> = self.projects.keys().cloned().collect();
            for root in roots {
                self.refresh_checkouts(&root);
                self.reread(&root);
            }
        }
        if self
            .sessions_at
            .is_none_or(|at| at.elapsed() >= ttls.sessions)
        {
            self.sessions_at = Some(Instant::now());
            self.read_sessions();
            self.read_links();
        }
        self.start_fetches();
    }

    fn discover(&mut self) {
        self.read_sessions();
        let mut roots: Vec<PathBuf> = self
            .sessions
            .iter()
            .map(|session| session.project.clone())
            .collect();
        // A transcripts folder that can't be listed leaves the projects found from sessions.
        if let Ok(recent) = self.finder.recent() {
            let (git, known) = (&self.git, &mut self.roots);
            roots.extend(recent.iter().map(|cwd| resolve_root(known, git, cwd)));
        }
        for root in roots {
            if !self.projects.contains_key(&root) {
                self.track(root);
            }
        }
    }

    fn track(&mut self, root: PathBuf) {
        let runner = Arc::clone(&self.config.runner);
        let plugin_root = self.config.plugin_root.clone();
        let mut sync = ProjectSync::new(
            &root,
            ProjectConfig::read(&root),
            |config| remote_for(config.backend, runner, plugin_root.as_deref()),
            &self.git,
            self.cached.remove(&root),
        );
        sync.links = self.links.get(&root).cloned().unwrap_or_default();
        sync.machine = Some(self.config.machine.clone());
        self.projects.insert(root, sync);
        self.changed = true;
    }

    fn refresh_checkouts(&mut self, root: &Path) {
        let checkouts = self.git.checkouts(root);
        let Some(sync) = self.projects.get_mut(root) else {
            return;
        };
        // Outside git, the main checkout alone holds the task files.
        if let Ok(checkouts) = checkouts {
            sync.checkouts = checkouts;
        }
        sync.unpushed = sync
            .checkouts
            .worktrees
            .iter()
            // A worktree git can't read shows no mark: its work is unknown, not unpushed.
            .filter(|worktree| self.git.unpushed(&worktree.path).unwrap_or(false))
            .filter_map(|worktree| worktree.branch.clone())
            .collect();
        let mut folders: Vec<PathBuf> = sync
            .local
            .iter()
            .flat_map(|local| local.folders(&sync.checkouts).map(|(folder, _)| folder))
            .collect();
        folders.extend(REF_FOLDERS.map(|refs| root.join(refs)));
        for folder in folders {
            // An unwatchable folder still refreshes on its TTL.
            self.watch.add(&folder, root).ok();
        }
        // Unwatchable, `packed-refs` and `FETCH_HEAD` are still re-read on the git TTL.
        self.watch.add_shallow(&root.join(GIT_FOLDER), root).ok();
    }

    fn reread(&mut self, root: &Path) {
        let Some(sync) = self.projects.get_mut(root) else {
            return;
        };
        sync.read_local();
        self.changed |= sync.rebuild(&self.sessions);
    }

    fn read_sessions(&mut self) {
        let (git, roots) = (&self.git, &mut self.roots);
        let listed = self
            .sessions_source
            .list(|cwd| resolve_root(roots, git, cwd));
        // Unreadable session files keep the sessions last seen.
        let Ok(sessions) = listed else {
            return;
        };
        if sessions == self.sessions {
            return;
        }
        self.sessions = sessions;
        for sync in self.projects.values_mut() {
            self.changed |= sync.rebuild(&self.sessions);
        }
    }

    /// Links each project to the sessions of this machine that took its tasks' locks.
    fn read_links(&mut self) {
        // Unreadable session files or links keep the links last seen.
        let Ok(running) = self.sessions_source.running() else {
            return;
        };
        let Ok(links) = self.config.links.list(&running) else {
            return;
        };
        if links == self.links {
            return;
        }
        self.links = links;
        for (root, sync) in &mut self.projects {
            let links = self.links.get(root).cloned().unwrap_or_default();
            if links != sync.links {
                sync.links = links;
                self.changed |= sync.rebuild(&self.sessions);
            }
        }
    }

    fn start_fetches(&mut self) {
        let ttls = self.config.ttls;
        let mut started = 0;
        for (root, sync) in &mut self.projects {
            if let Some(remote) = sync
                .remote
                .clone()
                .filter(|_| sync.board.is_due(ttls.board))
            {
                sync.board.start();
                started += 1;
                let (events, root, checkouts) =
                    (self.events.clone(), root.clone(), sync.checkouts.clone());
                thread::spawn(move || {
                    // A stopped sync drops the answer.
                    events
                        .send(Event::Board(root, remote.list(&checkouts)))
                        .ok();
                });
            }
            if sync.local.is_some() && sync.git_fetch.is_due(ttls.board) {
                sync.git_fetch.start();
                let (events, root, git) = (self.events.clone(), root.clone(), self.git.clone());
                thread::spawn(move || {
                    let answer = git.fetch(&root);
                    // A stopped sync drops the answer.
                    events.send(Event::Fetched(root, answer)).ok();
                });
            }
            if let Some(prefix) = sync
                .local
                .as_ref()
                .map(|local| local.prefix().to_owned())
                .filter(|_| sync.pull_requests.is_due(ttls.pull_requests))
            {
                sync.pull_requests.start();
                started += 1;
                let (events, root, prs) = (
                    self.events.clone(),
                    root.clone(),
                    self.pull_requests.clone(),
                );
                thread::spawn(move || {
                    let answer = prs.list(&root, &prefix);
                    // A stopped sync drops the answer.
                    events.send(Event::PullRequests(root, answer)).ok();
                });
            }
        }
        if started > 0 {
            self.progress.total += started;
            self.send_progress();
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Board(root, answer) => {
                if let Some(sync) = self.projects.get_mut(&root) {
                    sync.board_answered(answer);
                    self.changed |= sync.rebuild(&self.sessions);
                }
                self.fetch_done();
            }
            Event::PullRequests(root, answer) => {
                if let Some(sync) = self.projects.get_mut(&root) {
                    sync.pull_requests_answered(answer);
                    self.changed |= sync.rebuild(&self.sessions);
                }
                self.fetch_done();
            }
            Event::Fetched(root, answer) => {
                if let Some(sync) = self.projects.get_mut(&root) {
                    // No origin or no network: remote branches show through the board alone.
                    sync.git_fetch.finish(answer.is_err());
                }
                self.reread(&root);
            }
            Event::Files(Change::Paths(paths)) => {
                for path in &paths {
                    if let Some(stamp) = self.stamp_of(path) {
                        self.board_stamped(&stamp);
                        continue;
                    }
                    let (Some(root), Some(moved)) = (self.watch.project_of(path), moved(path))
                    else {
                        continue;
                    };
                    *self.touched.entry(root.to_path_buf()).or_default() |= moved == Moved::Refs;
                }
            }
            Event::Files(Change::Unknown) => {
                for root in self.projects.keys() {
                    self.touched.entry(root.clone()).or_default();
                }
            }
            Event::Refresh => {
                self.discovered_at = None;
                self.sessions_at = None;
                for sync in self.projects.values_mut() {
                    sync.board.last = None;
                    sync.pull_requests.last = None;
                    sync.git_fetch.last = None;
                }
            }
        }
    }

    /// The board stamp `path` is, none when it is no stamp.
    fn stamp_of(&self, path: &Path) -> Option<String> {
        let stamps = self.stamps.as_deref()?;
        (path.parent()? == stamps).then(|| path.file_name()?.to_str().map(str::to_owned))?
    }

    /// Fetches the board of each GitHub project whose board is `stamp`, once the burst is over.
    fn board_stamped(&mut self, stamp: &str) {
        let at = Instant::now() + STAMP_DEBOUNCE;
        for (root, sync) in &self.projects {
            if sync.project.backend == Backend::Github
                && github_stamp(root).as_deref() == Some(stamp)
            {
                self.stamped.insert(root.clone(), at);
            }
        }
    }

    /// Re-reads each project touched since the last call, once: a push writes a burst of refs.
    fn reread_touched(&mut self) {
        for (root, refs_moved) in std::mem::take(&mut self.touched) {
            if refs_moved {
                self.refresh_checkouts(&root);
            }
            self.reread(&root);
        }
    }

    fn fetch_done(&mut self) {
        self.progress.done += 1;
        self.send_progress();
    }

    fn send_progress(&mut self) {
        let progress = self.progress;
        if progress.done >= progress.total {
            self.progress = SyncProgress { done: 0, total: 0 };
            // The loop notices a closed UI at its next publish.
            self.out.send(Msg::Progress(None)).ok();
        } else {
            self.out.send(Msg::Progress(Some(progress))).ok();
        }
    }

    /// Sends the projects and saves them as the snapshot. False when the UI is gone.
    fn publish(&mut self) -> bool {
        self.changed = false;
        let projects: Vec<Project> = self
            .projects
            .values()
            .map(|sync| sync.project.clone())
            .collect();
        let merges = self
            .projects
            .iter()
            .map(|(root, sync)| (root.as_path(), &sync.merge))
            .collect();
        // A snapshot that can't be written only costs the next launch its head start and the
        // local states the board doesn't show yet.
        self.config.cache.save(&projects, &merges).ok();
        self.out.send(Msg::Projects(projects)).is_ok()
    }
}

/// What a changed path moved in its project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moved {
    /// A task file.
    Files,
    /// A branch tip: a commit, a push, a fetch.
    Refs,
}

/// What changing `path` moved, none for the rest of `.git`: its index, its objects.
fn moved(path: &Path) -> Option<Moved> {
    let mut parts = path.components();
    if !parts.any(|part| part.as_os_str() == GIT_FOLDER) {
        return Some(Moved::Files);
    }
    let inside = parts.as_path();
    REF_PATHS
        .iter()
        .any(|refs| inside.starts_with(refs))
        .then_some(Moved::Refs)
}

/// The main checkout of the repo `cwd` is in, asked to `git` once per discovery; `cwd` itself
/// outside git.
/// Watches the board stamps `folder`, created when missing: its canonical path, none when it can't
/// be watched and boards refresh on their TTL alone.
fn watch_stamps(watch: &mut Watch, folder: &Path) -> Option<PathBuf> {
    fs::create_dir_all(folder).ok()?;
    let folder = folder.canonicalize().ok()?;
    watch.add_shallow(&folder, &folder).ok()?;
    Some(folder)
}

fn resolve_root(roots: &mut HashMap<PathBuf, PathBuf>, git: &Git, cwd: &Path) -> PathBuf {
    roots
        .entry(cwd.to_path_buf())
        .or_insert_with(|| git.root_of(cwd).unwrap_or_else(|_| cwd.to_path_buf()))
        .clone()
}

/// The board source `backend` asks for, none for task files alone or without the plugin's scripts.
fn remote_for(
    backend: Backend,
    runner: Arc<dyn Runner>,
    plugin_root: Option<&Path>,
) -> Option<Arc<dyn TaskSource>> {
    let plugin_root = plugin_root?;
    match backend {
        Backend::Files => None,
        Backend::Github => Some(Arc::new(GithubSource::new(runner, plugin_root))),
        Backend::Plane => Some(Arc::new(PlaneSource::new(runner, plugin_root))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{TaskId, TaskState},
        sources::{
            SystemRunner,
            testing::{self, AllAlive, FakeRunner, GitRepo},
        },
    };
    use std::{
        fs,
        sync::{Mutex, PoisonError},
        time::SystemTime,
    };
    use tempfile::TempDir;

    const BRANCH: &str = "wa/10-add-collection";
    const QUIET: Duration = Duration::from_millis(300);

    type BoardAnswer = Arc<Mutex<Result<String, String>>>;

    /// Real `git`, a fake board printing `board`, `gh` without pull requests.
    struct BoardOverGit {
        board: BoardAnswer,
        prs: String,
    }

    impl Runner for BoardOverGit {
        fn run_with_input(
            &self,
            program: &Path,
            args: &[&str],
            cwd: &Path,
            input: Option<&str>,
        ) -> Result<String, RunError> {
            if program == Path::new("git") {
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
    /// on its task branch, found from a Claude transcript.
    struct Delivery {
        home: TempDir,
        repo: GitRepo,
        origin: TempDir,
        worktree: PathBuf,
        _worktrees: TempDir,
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
            let transcripts = home.path().join(".claude/projects/-repo");
            fs::create_dir_all(&transcripts)?;
            fs::write(
                transcripts.join("s1.jsonl"),
                format!("{{\"cwd\":{:?}}}\n", repo.path()),
            )?;
            Ok(Self {
                home,
                repo,
                origin,
                worktree,
                _worktrees: worktrees,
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
                claude_home: self.home.path().join(".claude"),
                cache: Cache::in_home(self.home.path()),
                plugin_root: Some(PathBuf::from("/plugin")),
                runner: Arc::new(BoardOverGit {
                    board: Arc::clone(board),
                    prs: prs.to_owned(),
                }),
                processes: Arc::new(AllAlive),
                links: LinksSource::in_home(self.home.path()),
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

    /// A repo with one task file, found from a Claude transcript.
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
            let transcripts = fixture.home.path().join(".claude/projects/-repo");
            fs::create_dir_all(&transcripts)?;
            fs::write(
                transcripts.join("s1.jsonl"),
                format!("{{\"cwd\":{:?}}}\n", fixture.repo),
            )?;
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
                claude_home: self.home.path().join(".claude"),
                cache: self.cache(),
                plugin_root: Some(PathBuf::from("/plugin")),
                runner: Arc::new(runner),
                processes: Arc::new(AllAlive),
                links: LinksSource::in_home(self.home.path()),
                machine: Machine::new("test-mbp"),
                ttls,
            };
            Ok((Worker::spawn(config, sender)?, inbox))
        }
    }

    fn ttls(board: Duration, git: Duration) -> Ttls {
        Ttls {
            board,
            pull_requests: LONG,
            git,
            sessions: Duration::from_millis(50),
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
        let mut cached = Project::new("/cached/weathr");
        cached.stale = true;
        fixture
            .cache()
            .save(std::slice::from_ref(&cached), &BTreeMap::new())?;
        let (_worker, inbox) = fixture.start(FakeRunner::answering("[]"), ttls(LONG, LONG))?;
        assert_eq!(inbox.recv_timeout(WAIT)?, Msg::Projects(vec![cached]));
        Ok(())
    }

    #[test]
    fn a_worktree_status_change_shows_within_a_second() -> anyhow::Result<()> {
        let fixture = Fixture::new("files")?;
        let runner = fixture.runner(Arc::new(Mutex::new(Ok("[]".to_owned()))));
        let (_worker, inbox) = fixture.start(runner, ttls(LONG, LONG))?;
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
    fn a_board_move_shows_within_its_ttl() -> anyhow::Result<()> {
        let fixture = Fixture::new("github")?;
        let board = Arc::new(Mutex::new(Ok(board_json("coding"))));
        let ttl = Duration::from_millis(200);
        let (_worker, inbox) =
            fixture.start(fixture.runner(Arc::clone(&board)), ttls(ttl, LONG))?;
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
            ..ttls(LONG, LONG)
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
        let (worker, inbox) = fixture.start(runner(), ttls(LONG, LONG))?;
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
    fn an_offline_board_keeps_its_tasks_and_goes_stale() -> anyhow::Result<()> {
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
        let (_worker, inbox) = fixture.start(fixture.runner(offline), ttls(LONG, LONG))?;
        let projects = wait_for(&inbox, |projects| {
            projects.iter().any(|project| project.stale)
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
    fn a_plane_project_lists_its_tasks_like_a_github_one() -> anyhow::Result<()> {
        let fixture = Fixture::new("plane")?;
        let runner = Arc::new(fixture.runner(Arc::new(Mutex::new(Ok(board_json("to-test"))))));
        let (sender, inbox) = mpsc::channel();
        let config = SyncConfig {
            claude_home: fixture.home.path().join(".claude"),
            cache: fixture.cache(),
            plugin_root: Some(PathBuf::from("/plugin")),
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            processes: Arc::new(AllAlive),
            links: LinksSource::in_home(fixture.home.path()),
            machine: Machine::new("test-mbp"),
            ttls: ttls(LONG, LONG),
        };
        let _worker = Worker::spawn(config, sender)?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        assert!(
            runner
                .calls()
                .iter()
                .any(|call| call.starts_with("/plugin/scripts/plane-board list"))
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
        let (_worker, inbox) = fixture.start(runner, ttls(LONG, LONG))?;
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
            claude_home: fixture.home.path().join(".claude"),
            cache: fixture.cache(),
            plugin_root: Some(PathBuf::from("/plugin")),
            runner: Arc::clone(&runner) as Arc<dyn Runner>,
            processes: Arc::new(AllAlive),
            links: LinksSource::in_home(fixture.home.path()),
            machine: Machine::new("test-mbp"),
            ttls: ttls(LONG, LONG),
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
    fn a_pushed_delivery_shows_at_once_and_survives_a_restart() -> anyhow::Result<()> {
        let delivery = Delivery::new()?;
        let board = answer("coding");
        let (worker, inbox) = delivery.start(&board, ttls(LONG, LONG))?;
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

        let (worker, inbox) = delivery.start(&board, ttls(LONG, LONG))?;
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
        let (worker, inbox) = delivery.start(&board, ttls(LONG, LONG))?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::Coding)
        })?;
        delivery.write_status("to-test")?;
        wait_for(&inbox, |projects| {
            state_of(projects) == Some(TaskState::ToTest)
        })?;
        drop((worker, inbox));
        delivery.push_and_remove()?;

        let (worker, inbox) = delivery.start(&board, ttls(LONG, LONG))?;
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
        let (worker, inbox) = delivery.start(&board, ttls(LONG, LONG))?;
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
        let prs = r#"[{"number": 17, "state": "MERGED", "isDraft": false,
            "headRefName": "wa/6-add-traits", "url": "u17", "mergedAt": "2026-12-01T10:00:00Z"}]"#;
        let (worker, inbox) = delivery.start_with_prs(&board, prs, ttls(LONG, LONG))?;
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
        let (_worker, inbox) = delivery.start(&board, ttls(ttl, LONG))?;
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

    #[test]
    fn only_ref_changes_count_inside_git() {
        let moves: Vec<Option<Moved>> = [
            "/repo/.whackagent/tasks/10-add-collection.md",
            "/repo/.git/refs/remotes/origin/wa/10-add-collection",
            "/repo/.git/packed-refs",
            "/repo/.git/FETCH_HEAD",
            "/repo/.git/logs/refs/heads/main",
            "/repo/.git/index",
        ]
        .map(|path| moved(Path::new(path)))
        .into();
        assert_eq!(
            moves,
            vec![
                Some(Moved::Files),
                Some(Moved::Refs),
                Some(Moved::Refs),
                Some(Moved::Refs),
                Some(Moved::Refs),
                None,
            ]
        );
    }
}
