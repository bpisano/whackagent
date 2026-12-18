use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    Board, Merge, SyncConfig,
    local_files::LocalFiles,
    local_reads::{LocalReads, SessionsRead},
    project_sync::ProjectSync,
};
use crate::{
    app::{Msg, ReleaseMsg, SyncProgress},
    domain::{
        Backend, Project, PullRequest, Session, SessionLink, SessionStatus, TaskKey, Workspaces,
    },
    sources::{
        Change, ConfigError, Git, GithubSource, InstalledPlugin, Listed, PlaneSource,
        ProjectConfig, ProjectFinder, PullRequests, Releases, RunError, Runner, SessionsSource,
        SourceError, TaskSource, Watch, github_stamp, is_plan_file, is_plan_folder, plan_folder,
    },
};

const GIT_FOLDER: &str = ".git";
/// Where git keeps each worktree, inside `.git`.
const WORKTREES: &str = "worktrees";
/// What `git status` rewrites: re-reading on it would loop on the sync's own `git status`.
const INDEX_FILES: [&str; 2] = ["index", "index.lock"];
const WHACKAGENT_FOLDER: &str = ".whackagent";
/// Quiet time after a board stamp before the board is fetched: one write touches it in a burst.
const STAMP_DEBOUNCE: Duration = Duration::from_millis(300);
/// Watched with what they hold: branch tips, loose and logged.
const REF_FOLDERS: [&str; 2] = [".git/refs", ".git/logs/refs"];
/// What moves when git writes a ref, inside `.git`: a push, a fetch, a commit, a `pack-refs`.
const REF_PATHS: [&str; 5] = ["refs", "logs/refs", "packed-refs", "FETCH_HEAD", "HEAD"];

/// What the sync thread waits on.
#[derive(Debug)]
pub(super) enum Event {
    Board(PathBuf, Result<Vec<Listed>, SourceError>),
    PullRequests(PathBuf, Result<Vec<(TaskKey, PullRequest)>, SourceError>),
    Fetched(PathBuf, Result<(), RunError>),
    Release(Result<Option<String>, RunError>),
    Files(Change),
    Refresh,
}

/// The sync thread's state.
pub(super) struct Collector {
    config: SyncConfig,
    out: Sender<Msg>,
    events: Sender<Event>,
    watch: Watch,
    git: Git,
    sessions_source: SessionsSource,
    finder: ProjectFinder,
    pull_requests: PullRequests,
    releases: Releases,
    /// The whackagent installs, read again at each discovery.
    installed: InstalledPlugin,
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
    /// Whether the user asked for a refresh the next round runs.
    refreshing: bool,
    local_files: LocalFiles,
    reads: LocalReads,
    /// The workspaces last sent.
    workspaces: Workspaces,
    release_checked_at: Option<Instant>,
    changed: bool,
}

impl Collector {
    pub(super) fn new(
        config: SyncConfig,
        out: Sender<Msg>,
        events: Sender<Event>,
        mut watch: Watch,
    ) -> Self {
        let stamps = watch_stamps(&mut watch, &config.cache.board_stamps());
        let local_files = LocalFiles::new(
            &config.claude_home,
            config.journal.path(),
            config.links.path(),
        );
        local_files.watch(&mut watch);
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
            releases: Releases::new(Arc::clone(&config.runner)),
            installed: InstalledPlugin::default(),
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
            refreshing: false,
            local_files,
            reads: LocalReads::new(),
            workspaces: Workspaces::new(),
            release_checked_at: None,
            changed: false,
        }
    }

    pub(super) fn run(mut self, inbox: &Receiver<Event>) {
        if !self.load_snapshot() {
            return;
        }
        loop {
            self.round();
            if self.changed && !self.publish() {
                return;
            }
            let wait = self.next_round().saturating_duration_since(Instant::now());
            match inbox.recv_timeout(wait) {
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            while let Ok(event) = inbox.try_recv() {
                self.handle(event);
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

    /// When the next round has work without any event.
    fn next_round(&self) -> Instant {
        let ttls = self.config.ttls;
        self.stamped
            .values()
            .copied()
            .chain(
                self.projects
                    .values()
                    .filter_map(|sync| sync.next_fetch(ttls)),
            )
            .chain(self.release_checked_at.map(|at| at + ttls.release))
            .fold(self.reads.sessions_due(ttls.pull_requests), Instant::min)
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
        if self.reads.take_journal() {
            self.read_journal();
        }
        match self.reads.take_sessions(ttls.pull_requests) {
            Some(SessionsRead::Everything) => self.rescan(),
            Some(SessionsRead::Sessions) => self.look_again(),
            None => {}
        }
        self.reread_touched();
        if self
            .release_checked_at
            .is_none_or(|at| at.elapsed() >= ttls.release)
        {
            self.release_checked_at = Some(Instant::now());
            self.check_release();
        }
        self.start_fetches();
        if std::mem::take(&mut self.refreshing) {
            // The UI shows the progress after this, until it ends: with nothing to fetch, now.
            self.out.send(Msg::RefreshStarted).ok();
            self.send_progress();
        }
    }

    /// Discovers every project and reads each one again.
    fn rescan(&mut self) {
        self.roots.clear();
        self.installed = self.config.plugins.installed();
        self.local_files.watch(&mut self.watch);
        self.discover();
        let roots: Vec<PathBuf> = self.projects.keys().cloned().collect();
        for root in roots {
            self.refresh_project(&root);
        }
        self.read_links();
        // Each project was just read.
        self.touched.clear();
    }

    /// Reads the sessions and their links again, tracking the projects they are new in.
    fn look_again(&mut self) {
        self.local_files.watch(&mut self.watch);
        for root in self.discover() {
            self.refresh_project(&root);
        }
        self.read_links();
        // Catches a journal line the watcher missed.
        self.read_journal();
        // What a project shows also ages: a claim, a local state the board hasn't caught up on.
        for sync in self.projects.values_mut() {
            self.changed |= sync.rebuild(&self.sessions);
        }
    }

    fn refresh_project(&mut self, root: &Path) {
        self.repoint(root);
        if let Some(sync) = self.projects.get_mut(root) {
            sync.set_installed(self.installed.version_for(root));
        }
        self.refresh_checkouts(root);
        self.reread(root);
    }

    /// Sends the workspaces when the journal tells of new ones.
    fn read_journal(&mut self) {
        // An unreadable journal keeps the workspaces last sent.
        let Ok(workspaces) = self.config.journal.read() else {
            return;
        };
        if workspaces == self.workspaces {
            return;
        }
        self.workspaces.clone_from(&workspaces);
        // The loop notices a closed UI at its next publish.
        self.out.send(Msg::Workspaces(workspaces)).ok();
    }

    /// Tracks the projects of the sessions and of the recent transcripts: returns the new ones.
    fn discover(&mut self) -> Vec<PathBuf> {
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
        let mut new = Vec::new();
        for root in roots {
            if !self.projects.contains_key(&root) {
                let config = ProjectConfig::read(&root);
                self.track(root.clone(), config);
                new.push(root);
            }
        }
        new
    }

    fn track(&mut self, root: PathBuf, config: Result<Option<ProjectConfig>, ConfigError>) {
        let runner = Arc::clone(&self.config.runner);
        let mut sync = ProjectSync::new(
            &root,
            config,
            self.config.plugins.root_in(&self.installed, &root),
            |backend, plugin_root| remote_for(backend, runner, plugin_root),
            &self.git,
            self.cached.remove(&root),
        );
        sync.links = self.links.get(&root).cloned().unwrap_or_default();
        sync.machine = Some(self.config.machine.clone());
        self.projects.insert(root, sync);
        self.changed = true;
    }

    /// Takes the board script of the project at `root` from its plugin folder among the installs
    /// read last: a plugin update moves it.
    fn repoint(&mut self, root: &Path) {
        let plugin_root = self.config.plugins.root_in(&self.installed, root);
        let Some(sync) = self.projects.get_mut(root) else {
            return;
        };
        if sync.plugin_root() == plugin_root.as_deref() {
            return;
        }
        let runner = Arc::clone(&self.config.runner);
        sync.repoint(plugin_root, |backend, plugin_root| {
            remote_for(backend, runner, plugin_root)
        });
        self.changed = true;
    }

    /// Tracks again each project whose config couldn't be read and now can, from the tasks it
    /// shows.
    fn retry_configs(&mut self) {
        let failed: Vec<PathBuf> = self
            .projects
            .iter()
            .filter(|(_, sync)| sync.config_failed())
            .map(|(root, _)| root.clone())
            .collect();
        for root in failed {
            let config = ProjectConfig::read(&root);
            if config.is_err() {
                continue;
            }
            if let Some(sync) = self.projects.remove(&root) {
                self.cached.insert(root.clone(), (sync.project, sync.merge));
                self.track(root, config);
            }
        }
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
        // Sees a task folder made after its checkout was read, and the config rewritten.
        let worktrees = sync.checkouts.worktrees.iter();
        for checkout in std::iter::once(root).chain(worktrees.map(|tree| tree.path.as_path())) {
            self.watch
                .add_shallow(&checkout.join(WHACKAGENT_FOLDER), root)
                .ok();
        }
        let mut folders: Vec<PathBuf> = sync
            .local
            .iter()
            .flat_map(|local| local.folders(&sync.checkouts).map(|(folder, _)| folder))
            .collect();
        folders.extend(REF_FOLDERS.map(|refs| root.join(refs)));
        folders.push(root.join(GIT_FOLDER).join(WORKTREES));
        for folder in folders {
            // An unwatchable folder is still re-read after each `git fetch`.
            self.watch.add(&folder, root).ok();
        }
        // Sees `packed-refs`, `FETCH_HEAD`, `HEAD` and the first worktree.
        self.watch.add_shallow(&root.join(GIT_FOLDER), root).ok();
        // A missing folder is watched once the shallow `.git` watch sees the first `wa-plan` write
        // make it.
        self.watch.add_shallow(&plan_folder(root), root).ok();
    }

    fn reread(&mut self, root: &Path) {
        let Some(sync) = self.projects.get_mut(root) else {
            return;
        };
        sync.read_stamp();
        sync.read_local();
        sync.read_plans();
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
        // A session starting, stopping or going idle may have left work not pushed: nothing
        // watched tells of an edited file.
        let (before, after) = (activity(&self.sessions), activity(&sessions));
        for (root, ..) in before.symmetric_difference(&after) {
            if self.projects.contains_key(*root) {
                self.touched.insert(root.to_path_buf(), true);
            }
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

    /// Looks for a whackagent release newer than this TUI on its own thread: `git ls-remote`
    /// waits on the network.
    fn check_release(&self) {
        let (events, releases) = (self.events.clone(), self.releases.clone());
        thread::spawn(move || {
            let answer = releases.newer(env!("CARGO_PKG_VERSION"));
            // A stopped sync drops the answer.
            events.send(Event::Release(answer)).ok();
        });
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
            Event::Release(answer) => {
                // Offline or unreachable: there is no release to offer, and nothing to warn about.
                if let Ok(Some(tag)) = answer {
                    // The loop notices a closed UI at its next publish.
                    self.out.send(Msg::Release(ReleaseMsg::Found(tag))).ok();
                }
            }
            Event::Files(Change::Paths(paths)) => {
                for path in &paths {
                    self.path_changed(path);
                }
            }
            Event::Files(Change::Unknown) => self.reads.ask_everything(),
            Event::Refresh => {
                self.refreshing = true;
                self.retry_configs();
                self.reads.ask_everything();
                for sync in self.projects.values_mut() {
                    sync.board.last = None;
                    sync.pull_requests.last = None;
                    sync.git_fetch.last = None;
                }
            }
        }
    }

    /// Notes what the change of `path` asks the next round to read.
    fn path_changed(&mut self, path: &Path) {
        if let Some(stamp) = self.stamp_of(path) {
            self.board_stamped(&stamp);
            return;
        }
        if let Some(change) = self.local_files.change(path) {
            self.reads.note(change);
            return;
        }
        let (Some(root), Some(moved)) = (self.watch.project_of(path), moved(path)) else {
            return;
        };
        let root = root.to_path_buf();
        let Some(sync) = self.projects.get(&root) else {
            return;
        };
        // A task folder just made is not watched yet.
        let new_folder = sync.local.as_ref().is_some_and(|local| {
            local
                .folders(&sync.checkouts)
                .any(|(folder, _)| folder == path)
        });
        if is_plan_folder(path) {
            // The re-read catches a plan written before the watch is up.
            self.watch.add_shallow(path, &root).ok();
        }
        *self.touched.entry(root).or_default() |= new_folder || moved == Moved::Refs;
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
    /// A plan `wa-plan` wrote.
    Plan,
}

/// What changing `path` moved, none for the rest of `.git`: its index, its objects.
fn moved(path: &Path) -> Option<Moved> {
    let mut parts = path.components();
    if !parts.any(|part| part.as_os_str() == GIT_FOLDER) {
        return Some(Moved::Files);
    }
    if is_plan_file(path) || is_plan_folder(path) {
        return Some(Moved::Plan);
    }
    let inside = parts.as_path();
    if inside.starts_with(WORKTREES) {
        let index = inside
            .file_name()
            .is_some_and(|name| INDEX_FILES.iter().any(|index| name == *index));
        return (!index).then_some(Moved::Refs);
    }
    REF_PATHS
        .iter()
        .any(|refs| inside.starts_with(refs))
        .then_some(Moved::Refs)
}

/// What tells whether each session works, the agents it runs left out.
fn activity(sessions: &[Session]) -> BTreeSet<(&Path, &str, bool, bool)> {
    sessions
        .iter()
        .filter(|session| session.parent.is_none())
        .map(|session| {
            (
                session.project.as_path(),
                session.id.0.as_str(),
                session.status == SessionStatus::Idle,
                session.ended,
            )
        })
        .collect()
}

/// Watches the board stamps `folder`, created when missing: its canonical path, none when it can't
/// be watched and boards refresh on their TTL alone.
fn watch_stamps(watch: &mut Watch, folder: &Path) -> Option<PathBuf> {
    fs::create_dir_all(folder).ok()?;
    let folder = folder.canonicalize().ok()?;
    watch.add_shallow(&folder, &folder).ok()?;
    Some(folder)
}

/// The main checkout of the repo `cwd` is in, asked to `git` once per discovery; `cwd` itself
/// outside git.
fn resolve_root(roots: &mut HashMap<PathBuf, PathBuf>, git: &Git, cwd: &Path) -> PathBuf {
    roots
        .entry(cwd.to_path_buf())
        .or_insert_with(|| git.root_of(cwd).unwrap_or_else(|_| cwd.to_path_buf()))
        .clone()
}

/// The board source `backend` asks for, through the scripts of the plugin at `plugin_root`; none
/// for task files alone.
fn remote_for(
    backend: Backend,
    runner: Arc<dyn Runner>,
    plugin_root: &Path,
) -> Option<Arc<dyn TaskSource>> {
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
        domain::{Machine, SyncTrouble, Task, TaskId},
        sources::{
            LinksSource, PluginRoots, WorkspaceJournal,
            testing::{AllAlive, FakeRunner, plugin_folder},
        },
        sync::{Cache, Ttls},
    };
    use std::sync::mpsc;
    use tempfile::TempDir;

    const TASK_FILE: &str = ".whackagent/tasks/10-add-collection.md";

    /// A repo outside any worktree whose board lists task #10, with its sync not started.
    struct Repo {
        root: PathBuf,
        home: TempDir,
        _dir: TempDir,
    }

    impl Repo {
        fn new(backend: &str) -> anyhow::Result<Self> {
            let dir = tempfile::tempdir()?;
            let repo = Self {
                root: dir.path().canonicalize()?,
                home: tempfile::tempdir()?,
                _dir: dir,
            };
            repo.write_config(backend)?;
            Ok(repo)
        }

        fn write_config(&self, backend: &str) -> anyhow::Result<()> {
            fs::create_dir_all(self.root.join(".whackagent"))?;
            fs::write(
                self.root.join(".whackagent/config.md"),
                format!("---\ntasks:\n  backend: {backend}\n"),
            )?;
            Ok(())
        }

        fn write_task(&self) -> anyhow::Result<()> {
            fs::create_dir_all(self.root.join(".whackagent/tasks"))?;
            fs::write(
                self.root.join(TASK_FILE),
                "---\nissue: 10\nstatus: coding\n---\n",
            )?;
            Ok(())
        }

        /// A runner answering for this repo, its board listing task #10.
        fn runner(&self) -> FakeRunner {
            let root = self.root.clone();
            FakeRunner::with(move |command| {
                if command.starts_with("git rev-parse") {
                    Ok(format!("{}/.git\n", root.display()))
                } else if command.starts_with("git worktree") {
                    Ok(format!(
                        "worktree {}\nbranch refs/heads/main\n",
                        root.display()
                    ))
                } else if command.contains("-board list") {
                    Ok(
                        r#"[{"number": 10, "title": "Add collection", "state": "coding"}]"#
                            .to_owned(),
                    )
                } else {
                    Ok("[]".to_owned())
                }
            })
        }

        fn claude_home(&self) -> PathBuf {
            self.home.path().join(".claude")
        }

        /// The sync of this repo, tracking it, with the inbox its fetches answer to.
        fn collector(&self) -> anyhow::Result<(Collector, Receiver<Event>)> {
            let plugins = PluginRoots::new(Some(PathBuf::from("/plugin")), self.claude_home());
            let (collector, inbox, _) = self.collector_with(plugins, Arc::new(self.runner()))?;
            Ok((collector, inbox))
        }

        /// The sync of this repo with `plugins` and `runner`, tracking it, with the inbox its
        /// fetches answer to and what it sends the UI.
        fn collector_with(
            &self,
            plugins: PluginRoots,
            runner: Arc<FakeRunner>,
        ) -> anyhow::Result<(Collector, Receiver<Event>, Receiver<Msg>)> {
            let config = SyncConfig {
                claude_home: self.claude_home(),
                cache: Cache::in_home(self.home.path()),
                plugins,
                runner,
                processes: Arc::new(AllAlive),
                links: LinksSource::in_home(self.home.path()),
                journal: WorkspaceJournal::in_home(self.home.path()),
                machine: Machine::new("test-mbp"),
                ttls: Ttls::default(),
            };
            let (out, msgs) = mpsc::channel();
            let (events, inbox) = mpsc::channel();
            let mut collector = Collector::new(config, out, events, Watch::new(|_| {})?);
            collector.installed = collector.config.plugins.installed();
            // Checked by its own tests: an answer among the fetches' would take one's place.
            collector.release_checked_at = Some(Instant::now());
            collector.track(self.root.clone(), ProjectConfig::read(&self.root));
            collector.reread(&self.root);
            Ok((collector, inbox, msgs))
        }

        /// Lists the user's whackagent install at `path` in Claude's home.
        fn install_at(&self, path: &Path) -> anyhow::Result<()> {
            fs::create_dir_all(self.claude_home().join("plugins"))?;
            fs::write(
                self.claude_home().join("plugins/installed_plugins.json"),
                format!(
                    r#"{{"plugins": {{"whackagent@whackagent": [{{ "installPath": "{}", "version": "1.0.0" }}]}}}}"#,
                    path.display()
                ),
            )?;
            Ok(())
        }
    }

    fn project<'a>(collector: &'a Collector, repo: &Repo) -> anyhow::Result<&'a ProjectSync> {
        collector
            .projects
            .get(&repo.root)
            .ok_or_else(|| anyhow::anyhow!("{} not tracked", repo.root.display()))
    }

    #[test]
    fn refresh_reads_task_files_that_failed_again() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        let (mut collector, _inbox) = repo.collector()?;
        assert_eq!(
            project(&collector, &repo)?.project.trouble,
            Some(SyncTrouble::TasksUnreadable)
        );
        repo.write_task()?;
        collector.handle(Event::Refresh);
        collector.round();
        assert_eq!(project(&collector, &repo)?.project.trouble, None);
        Ok(())
    }

    #[test]
    fn refresh_reads_a_fixed_config_and_fetches_its_board() -> anyhow::Result<()> {
        let repo = Repo::new("nope")?;
        repo.write_task()?;
        let (mut collector, inbox) = repo.collector()?;
        let sync = project(&collector, &repo)?;
        assert_eq!(sync.project.trouble, Some(SyncTrouble::ConfigUnreadable));
        assert!(sync.remote.is_none());
        repo.write_config("github")?;
        collector.handle(Event::Refresh);
        collector.round();
        // The board, its pull requests and `git fetch`.
        for _ in 0..3 {
            collector.handle(inbox.recv_timeout(Duration::from_secs(3))?);
        }
        let sync = project(&collector, &repo)?;
        assert!(sync.remote.is_some());
        assert_eq!(sync.project.trouble, None);
        assert_eq!(sync.project.backend, Backend::Github);
        assert_eq!(
            sync.project.tasks.iter().map(Task::id).collect::<Vec<_>>(),
            vec![Some(TaskId(10))]
        );
        Ok(())
    }

    #[test]
    fn a_plugin_update_moves_the_board_script_at_the_next_discovery() -> anyhow::Result<()> {
        let repo = Repo::new("github")?;
        repo.write_task()?;
        let (old, new) = (plugin_folder()?, plugin_folder()?);
        repo.install_at(old.path())?;
        let runner = Arc::new(repo.runner());
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (mut collector, inbox, _) = repo.collector_with(plugins, Arc::clone(&runner))?;
        assert_eq!(project(&collector, &repo)?.plugin_root(), Some(old.path()));
        repo.install_at(new.path())?;
        collector.reads.ask_everything();
        collector.round();
        // The board, its pull requests and `git fetch`.
        for _ in 0..3 {
            collector.handle(inbox.recv_timeout(Duration::from_secs(3))?);
        }
        let sync = project(&collector, &repo)?;
        assert_eq!(sync.plugin_root(), Some(new.path()));
        assert_eq!(sync.project.trouble, None);
        let listed = format!("{} list", new.path().join("scripts/github-board").display());
        assert!(runner.calls().iter().any(|call| call.starts_with(&listed)));
        Ok(())
    }

    #[test]
    fn a_board_without_installed_plugin_says_so() -> anyhow::Result<()> {
        let repo = Repo::new("github")?;
        let empty = tempfile::tempdir()?;
        repo.install_at(empty.path())?;
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (collector, _inbox, _) = repo.collector_with(plugins, Arc::new(repo.runner()))?;
        let sync = project(&collector, &repo)?;
        assert!(sync.plugin_missing());
        assert_eq!(sync.project.trouble, Some(SyncTrouble::PluginMissing));
        Ok(())
    }

    #[test]
    fn a_refresh_with_nothing_to_fetch_still_ends_its_progress() -> anyhow::Result<()> {
        // No config read: no board, no pull requests.
        let repo = Repo::new("nope")?;
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (mut collector, _inbox, msgs) =
            repo.collector_with(plugins, Arc::new(repo.runner()))?;
        collector.round();
        while msgs.try_recv().is_ok() {}
        collector.handle(Event::Refresh);
        collector.round();
        let sent: Vec<Msg> = msgs
            .try_iter()
            .filter(|msg| matches!(msg, Msg::RefreshStarted | Msg::Progress(_)))
            .collect();
        assert_eq!(sent, vec![Msg::RefreshStarted, Msg::Progress(None)]);
        Ok(())
    }

    #[test]
    fn a_refresh_ends_its_progress_once_its_fetches_answer() -> anyhow::Result<()> {
        let repo = Repo::new("github")?;
        repo.write_task()?;
        let plugin = plugin_folder()?;
        repo.install_at(plugin.path())?;
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (mut collector, inbox, msgs) = repo.collector_with(plugins, Arc::new(repo.runner()))?;
        collector.handle(Event::Refresh);
        collector.round();
        let started: Vec<Msg> = msgs
            .try_iter()
            .filter(|msg| matches!(msg, Msg::RefreshStarted | Msg::Progress(_)))
            .collect();
        assert_eq!(
            started.get(started.len().saturating_sub(2)),
            Some(&Msg::RefreshStarted)
        );
        assert!(matches!(started.last(), Some(Msg::Progress(Some(_)))));
        // The board, its pull requests and `git fetch`.
        for _ in 0..3 {
            collector.handle(inbox.recv_timeout(Duration::from_secs(3))?);
        }
        let ended: Vec<Msg> = msgs
            .try_iter()
            .filter(|msg| matches!(msg, Msg::Progress(_)))
            .collect();
        assert_eq!(ended.last(), Some(&Msg::Progress(None)));
        Ok(())
    }

    /// The sync of a project without config, `git ls-remote` answering `answer`, checking
    /// for a release: what it sends the UI.
    fn release_check(answer: Result<String, RunError>) -> anyhow::Result<Vec<Msg>> {
        let repo = Repo::new("nope")?;
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (mut collector, inbox, msgs) = repo.collector_with(plugins, Arc::new(repo.runner()))?;
        let answer = std::sync::Mutex::new(Some(answer));
        collector.releases = Releases::new(Arc::new(FakeRunner::with(move |_| {
            answer
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take()
                .unwrap_or_else(|| Ok(String::new()))
        })));
        while msgs.try_recv().is_ok() {}
        collector.check_release();
        collector.handle(inbox.recv_timeout(Duration::from_secs(3))?);
        Ok(msgs.try_iter().collect())
    }

    #[test]
    fn a_newer_release_reaches_the_ui() -> anyhow::Result<()> {
        let sent = release_check(Ok("a1\trefs/tags/v999.0.0\n".to_owned()))?;
        assert_eq!(
            sent,
            vec![Msg::Release(ReleaseMsg::Found("v999.0.0".to_owned()))]
        );
        Ok(())
    }

    #[test]
    fn the_current_release_or_an_unreachable_repo_says_nothing() -> anyhow::Result<()> {
        let current = format!("a1\trefs/tags/v{}\n", env!("CARGO_PKG_VERSION"));
        assert_eq!(release_check(Ok(current))?, vec![]);
        let offline = Err(RunError::Failed {
            program: PathBuf::from("git"),
            stderr: "Could not resolve host: github.com".to_owned(),
        });
        assert_eq!(release_check(offline)?, vec![]);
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
            "/repo/.git/whackagent/plan-68-show-plan.json",
            "/repo/.git/whackagent",
            "/repo/.git/HEAD",
            "/repo/.git/worktrees/10-add-collection/locked",
            "/repo/.git/worktrees/10-add-collection/index",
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
                Some(Moved::Plan),
                Some(Moved::Plan),
                Some(Moved::Refs),
                Some(Moved::Refs),
                None,
            ]
        );
    }
}
