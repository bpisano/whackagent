use std::{
    collections::{BTreeMap, HashMap},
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
    roots::Roots,
};
use crate::{
    app::{Msg, ReleaseMsg, SyncProgress},
    domain::{Backend, Mark, Project, PullRequest, Session, TaskKey, Workspaces},
    sources::{
        Change, ConfigError, Git, GithubSource, InstalledPlugin, Listed, ProjectConfig,
        PullRequests, Releases, RunError, Runner, SessionsSource, SourceError, TaskSource, Watch,
        github_stamp, is_plan_file, is_plan_folder, plan_folder,
    },
};

const GIT_FOLDER: &str = ".git";
/// Where git keeps each worktree, inside `.git`.
const WORKTREES: &str = "worktrees";
/// What moves no branch in a worktree's folder: `git status` rewrites the index, re-reading on it
/// would loop on the sync's own; a fetch that brings nothing writes `FETCH_HEAD`.
const IDLE_FILES: [&str; 3] = ["index", "index.lock", "FETCH_HEAD"];
const WHACKAGENT_FOLDER: &str = ".whackagent";
/// Quiet time after a board stamp before the board is fetched: one write touches it in a burst.
const STAMP_DEBOUNCE: Duration = Duration::from_millis(300);
/// Shortest time between two snapshots of unchanged tasks: an agent at work changes its session
/// every few seconds.
const SNAPSHOT_EVERY: Duration = Duration::from_secs(10);
/// Watched with what they hold: branch tips, loose and logged.
const REF_FOLDERS: [&str; 2] = [".git/refs", ".git/logs/refs"];
/// What moves when git writes a ref, inside `.git`: a push, a fetch, a commit, a `pack-refs`, a
/// checkout. Not `FETCH_HEAD`: a fetch that brings nothing writes it too.
const REF_PATHS: [&str; 4] = ["refs", "logs/refs", "packed-refs", "HEAD"];

/// What the sync thread waits on.
#[derive(Debug)]
pub(super) enum Event {
    Board(PathBuf, Result<Option<Vec<Listed>>, SourceError>),
    PullRequests(PathBuf, Result<Vec<(TaskKey, PullRequest)>, SourceError>),
    Fetched(PathBuf, Result<(), RunError>),
    Release(Result<Option<String>, RunError>),
    Files(Change),
    /// Keep these projects up to date, and only them.
    Track(Vec<PathBuf>),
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
    pull_requests: PullRequests,
    releases: Releases,
    /// The whackagent installs, read again with every project.
    installed: InstalledPlugin,
    roots: Roots,
    projects: BTreeMap<PathBuf, ProjectSync>,
    cached: HashMap<PathBuf, (Project, Merge)>,
    sessions: Vec<Session>,
    /// The workspaces last sent.
    workspaces: Workspaces,
    /// Projects whose task files or refs changed since their last read: true when refs moved.
    touched: BTreeMap<PathBuf, bool>,
    /// The folder the board scripts stamp after each write, none when it can't be watched.
    stamps: Option<PathBuf>,
    /// Projects whose board was stamped, with when their board is fetched.
    stamped: BTreeMap<PathBuf, Instant>,
    progress: SyncProgress,
    /// Whether the next round tells the UI where its fetches stand: the first one, and those the
    /// user asked for.
    refreshing: bool,
    local_files: LocalFiles,
    reads: LocalReads,
    release_checked_at: Option<Instant>,
    changed: bool,
    saved_at: Option<Instant>,
    /// Whether the projects changed since the last snapshot.
    unsaved: bool,
}

impl Collector {
    pub(super) fn new(
        config: SyncConfig,
        out: Sender<Msg>,
        events: Sender<Event>,
        mut watch: Watch,
    ) -> Self {
        let stamps = watch_stamps(&mut watch, &config.cache.board_stamps());
        let local_files = LocalFiles::new(&config.claude_home, config.journal.path());
        local_files.watch(&mut watch);
        Self {
            stamps,
            stamped: BTreeMap::new(),
            git: Git::new(Arc::clone(&config.runner)),
            sessions_source: SessionsSource::new(
                &config.claude_home,
                Arc::clone(&config.processes),
            ),
            pull_requests: PullRequests::new(Arc::clone(&config.runner)),
            releases: Releases::new(Arc::clone(&config.runner)),
            installed: InstalledPlugin::default(),
            config,
            out,
            events,
            watch,
            roots: Roots::default(),
            projects: BTreeMap::new(),
            cached: HashMap::new(),
            sessions: Vec::new(),
            workspaces: Workspaces::default(),
            touched: BTreeMap::new(),
            progress: SyncProgress { done: 0, total: 0 },
            refreshing: true,
            local_files,
            reads: LocalReads::new(),
            release_checked_at: None,
            // The UI waits for the first projects, even when there is none.
            changed: true,
            saved_at: None,
            unsaved: false,
        }
    }

    pub(super) fn run(mut self, inbox: &Receiver<Event>) {
        // Before the snapshot: its projects show with their workspaces.
        self.read_workspaces();
        if !self.load_snapshot() {
            return;
        }
        loop {
            self.round();
            self.unsaved |= self.changed;
            self.save_snapshot();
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

    /// Sends the projects of the cached snapshot the user still has. False when the UI is gone.
    fn load_snapshot(&mut self) -> bool {
        // A snapshot from an older build can't be read: the next save replaces it.
        let Ok(Some(mut snapshot)) = self.config.cache.load() else {
            return true;
        };
        let added = &self.config.projects;
        snapshot
            .projects
            .retain(|project| added.iter().any(|root| root == project.root()));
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
            .chain(
                self.saved_at
                    .filter(|_| self.unsaved)
                    .map(|at| at + SNAPSHOT_EVERY),
            )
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
            self.read_workspaces();
        }
        match self.reads.take_sessions(ttls.pull_requests) {
            Some(SessionsRead::Everything) => self.rescan(),
            Some(SessionsRead::Sweep) => self.sweep(),
            Some(SessionsRead::Sessions) => self.read_sessions(),
            None => {}
        }
        self.reread_touched();
        if self.changed && self.has_finished() {
            self.read_workspaces();
        }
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

    /// Reads the sessions, then every project the user added.
    fn rescan(&mut self) {
        self.roots.retry_failed();
        self.installed = self.config.plugins.installed();
        self.local_files.watch(&mut self.watch);
        self.read_sessions();
        self.track_added();
        let roots: Vec<PathBuf> = self.projects.keys().cloned().collect();
        for root in roots {
            self.refresh_project(&root);
        }
        // Each project was just read.
        self.touched.clear();
    }

    /// Reads again what no watched file tells: a killed process, a change the watcher missed, a
    /// config written meanwhile, what a project shows aging.
    fn sweep(&mut self) {
        self.roots.retry_failed();
        self.local_files.watch(&mut self.watch);
        self.read_sessions();
        let without_config: Vec<PathBuf> = self
            .projects
            .iter()
            .filter(|(_, sync)| sync.project.needs_setup)
            .map(|(root, _)| root.clone())
            .collect();
        for root in without_config {
            if self.reconfigure(&root) {
                self.refresh_project(&root);
            }
        }
        self.reread_hanging();
        self.read_workspaces();
        // A claim ages, and a local state the board hasn't caught up on.
        for sync in self.projects.values_mut() {
            self.changed |= sync.rebuild(&self.sessions);
        }
        if !self.changed && self.shows_an_age() {
            // The loop notices a closed UI at its next publish.
            self.out.send(Msg::Aged).ok();
        }
    }

    /// Reads again the task files, the plans and the checkouts of each project whose `git fetch`
    /// hangs: the read after its answer is what catches a change the watcher missed.
    fn reread_hanging(&mut self) {
        let ttl = self.config.ttls.board;
        let hanging: Vec<PathBuf> = self
            .projects
            .iter()
            .filter(|(_, sync)| sync.git_fetch.hangs(ttl))
            .map(|(root, _)| root.clone())
            .collect();
        for root in hanging {
            self.refresh_checkouts(&root);
            self.reread(&root);
        }
    }

    /// Whether a task shows how long ago its holder claimed it.
    fn shows_an_age(&self) -> bool {
        self.projects
            .values()
            .flat_map(|sync| &sync.project.tasks)
            .any(|task| matches!(task.mark, Some(Mark::Held(_) | Mark::Orphan(_))))
    }

    fn refresh_project(&mut self, root: &Path) {
        self.reconfigure(root);
        self.repoint(root);
        if let Some(sync) = self.projects.get_mut(root) {
            sync.set_installed(self.installed.version_for(root));
        }
        self.refresh_checkouts(root);
        self.reread(root);
    }

    /// Keeps up to date the projects at `roots`, and only them. One taken out keeps what it
    /// showed: added again, it starts from there.
    fn track_only(&mut self, roots: Vec<PathBuf>) {
        self.config.projects = roots;
        let gone: Vec<PathBuf> = self
            .projects
            .keys()
            .filter(|root| !self.config.projects.contains(root))
            .cloned()
            .collect();
        for root in gone {
            if let Some(sync) = self.projects.remove(&root) {
                self.cached.insert(root, (sync.project, sync.merge));
                self.changed = true;
            }
        }
        let new = self.track_added();
        if !new.is_empty() {
            self.read_sessions();
        }
        for root in new {
            self.refresh_project(&root);
        }
    }

    /// Tracks the projects the user added not tracked yet: returns them.
    fn track_added(&mut self) -> Vec<PathBuf> {
        let mut new = Vec::new();
        for root in self.config.projects.clone() {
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
        sync.workspaces.clone_from(&self.workspaces);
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

    /// Tracks the project at `root` again when its config changed since it was tracked, from the
    /// tasks it shows: `/wa-setup` just wrote it, or it can be read at last. Whether it did.
    fn reconfigure(&mut self, root: &Path) -> bool {
        let config = ProjectConfig::read(root);
        let Some(sync) = self.projects.get(root) else {
            return false;
        };
        if !sync.is_reconfigured_by(&config) {
            return false;
        }
        if let Some(sync) = self.projects.remove(root) {
            self.cached
                .insert(root.to_path_buf(), (sync.project, sync.merge));
            self.track(root.to_path_buf(), config);
        }
        true
    }

    fn refresh_checkouts(&mut self, root: &Path) {
        let Some(sync) = self.projects.get_mut(root) else {
            return;
        };
        sync.read_checkouts(&self.git);
        sync.read_unpushed(&self.git);
        if sync.project.needs_setup {
            // Sees `.whackagent` made by a setup.
            self.watch.add_shallow(root, root).ok();
        }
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
        // Sees `packed-refs`, `HEAD` and the first worktree.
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
        let (git, roots, added) = (&self.git, &mut self.roots, &self.config.projects);
        let listed = self.sessions_source.list(|cwd| {
            let checkout = roots.of(git, cwd);
            // A linked worktree or a folder added inside a repo has the sessions running under it.
            added
                .iter()
                .filter(|root| cwd.starts_with(root) && roots.of(git, root) == checkout)
                .max_by_key(|root| root.components().count())
                .cloned()
                .unwrap_or(checkout)
        });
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

    /// Whether a project shows a workspace finished that the journal doesn't archive yet.
    fn has_finished(&self) -> bool {
        self.projects
            .values()
            .any(|sync| !self.workspaces.finished(&sync.project).is_empty())
    }

    /// Archives the workspaces the projects show finished, then sends the journal's
    /// workspaces when they changed.
    fn read_workspaces(&mut self) {
        // A journal that can't be written keeps its finished workspaces listed: the next read
        // tries again.
        self.config
            .journal
            .archive(|workspaces| {
                self.projects
                    .values()
                    .flat_map(|sync| workspaces.finished(&sync.project))
                    .collect()
            })
            .ok();
        // An unreadable journal keeps the workspaces last seen.
        let Ok(workspaces) = self.config.journal.read() else {
            return;
        };
        if workspaces != self.workspaces {
            self.workspaces.clone_from(&workspaces);
            for sync in self.projects.values_mut() {
                sync.workspaces.clone_from(&workspaces);
                self.changed |= sync.rebuild(&self.sessions);
            }
            // The loop notices a closed UI at its next publish.
            self.out.send(Msg::Workspaces(workspaces)).ok();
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
                        .send(Event::Board(root, remote.list_changed(&checkouts)))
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
                if let Some(sync) = self.projects.get_mut(&root)
                    && sync.board_answered(answer)
                {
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
                // Catches a ref the watcher missed; an unmoved one costs no `git status`.
                self.refresh_checkouts(&root);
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
            Event::Track(roots) => self.track_only(roots),
            Event::Files(Change::Unknown) => self.reads.ask_everything(),
            Event::Refresh => {
                self.refreshing = true;
                self.reads.ask_everything();
                for sync in self.projects.values_mut() {
                    sync.board.last = None;
                    sync.pull_requests.last = None;
                    sync.git_fetch.last = None;
                    sync.forget_unpushed();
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
            if self.reconfigure(&root) {
                self.refresh_project(&root);
                continue;
            }
            if refs_moved || self.shows_setup(&root) {
                self.refresh_checkouts(&root);
            }
            self.reread(&root);
        }
    }

    /// Whether the project at `root` has no config: its `.whackagent` may just have been made.
    fn shows_setup(&self, root: &Path) -> bool {
        self.projects
            .get(root)
            .is_some_and(|sync| sync.project.needs_setup)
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

    /// Sends the projects. False when the UI is gone.
    fn publish(&mut self) -> bool {
        self.changed = false;
        let projects: Vec<Project> = self
            .projects
            .values()
            .map(|sync| sync.project.clone())
            .collect();
        self.out.send(Msg::Projects(projects)).is_ok()
    }

    /// Saves the projects as the snapshot when they changed: at once when tasks did, a restart
    /// must find them, every [`SNAPSHOT_EVERY`] at most otherwise.
    fn save_snapshot(&mut self) {
        if !self.unsaved {
            return;
        }
        let mut tasks_changed = false;
        for sync in self.projects.values_mut() {
            tasks_changed |= sync.take_tasks_changed();
        }
        let recent = self
            .saved_at
            .is_some_and(|at| at.elapsed() < SNAPSHOT_EVERY);
        if recent && !tasks_changed {
            return;
        }
        self.saved_at = Some(Instant::now());
        self.unsaved = false;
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
        let idle = inside
            .file_name()
            .is_some_and(|name| IDLE_FILES.iter().any(|idle| name == *idle));
        return (!idle).then_some(Moved::Refs);
    }
    REF_PATHS
        .iter()
        .any(|refs| inside.starts_with(refs))
        .then_some(Moved::Refs)
}

/// Watches the board stamps `folder`, created when missing: its canonical path, none when it can't
/// be watched and boards refresh on their TTL alone.
fn watch_stamps(watch: &mut Watch, folder: &Path) -> Option<PathBuf> {
    fs::create_dir_all(folder).ok()?;
    let folder = folder.canonicalize().ok()?;
    watch.add_shallow(&folder, &folder).ok()?;
    Some(folder)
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{Machine, SyncTrouble, Task, TaskId, TaskState},
        sources::{
            PluginRoots, WorkspaceJournal,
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
                projects: vec![self.root.clone()],
                claude_home: self.claude_home(),
                cache: Cache::in_home(self.home.path()),
                plugins,
                runner,
                processes: Arc::new(AllAlive),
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
    fn a_workspace_with_every_task_done_and_idle_is_archived() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        fs::create_dir_all(repo.root.join(".whackagent/tasks"))?;
        fs::write(
            repo.root.join(TASK_FILE),
            "---\nissue: 10\nstatus: done\n---\n",
        )?;
        let journal = repo.home.path().join(".cache/whackagent/workspaces.jsonl");
        fs::create_dir_all(repo.home.path().join(".cache/whackagent"))?;
        fs::write(
            &journal,
            format!(
                "{{\"event\":\"launch\",\"ws\":\"W1\",\"project\":{:?}}}\n\
                 {{\"event\":\"claim\",\"ws\":\"W1\",\"task\":10}}\n",
                repo.root
            ),
        )?;
        let plugins = PluginRoots::new(None, repo.claude_home());
        let (mut collector, _inbox, msgs) =
            repo.collector_with(plugins, Arc::new(repo.runner()))?;
        collector.read_workspaces();
        let sent = msgs.try_iter().find_map(|msg| match msg {
            Msg::Workspaces(workspaces) => Some(workspaces),
            _ => None,
        });
        assert_eq!(
            sent.map(|workspaces| workspaces.iter().all(|workspace| workspace.archived)),
            Some(true)
        );
        assert!(fs::read_to_string(&journal)?.contains(r#""event":"archive""#));
        Ok(())
    }

    #[test]
    fn a_workspace_is_archived_when_its_last_task_is_done() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        repo.write_task()?;
        let journal = repo.home.path().join(".cache/whackagent/workspaces.jsonl");
        fs::create_dir_all(repo.home.path().join(".cache/whackagent"))?;
        fs::write(
            &journal,
            format!(
                "{{\"event\":\"launch\",\"ws\":\"W1\",\"project\":{:?}}}\n\
                 {{\"event\":\"claim\",\"ws\":\"W1\",\"task\":10}}\n",
                repo.root
            ),
        )?;
        let (mut collector, _inbox) = repo.collector()?;
        collector.round();
        assert!(!fs::read_to_string(&journal)?.contains(r#""event":"archive""#));
        fs::write(
            repo.root.join(TASK_FILE),
            "---\nissue: 10\nstatus: done\n---\n",
        )?;
        collector.path_changed(&repo.root.join(TASK_FILE));
        collector.round();
        assert!(fs::read_to_string(&journal)?.contains(r#""event":"archive""#));
        Ok(())
    }

    #[test]
    fn a_sweep_reads_the_task_files_while_git_fetch_hangs() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        repo.write_task()?;
        let (mut collector, _inbox) = repo.collector()?;
        collector.round();
        fs::write(
            repo.root.join(TASK_FILE),
            "---\nissue: 10\nstatus: to-test\n---\n",
        )?;
        let state = |collector: &Collector| -> anyhow::Result<Option<TaskState>> {
            let tasks = &project(collector, &repo)?.project.tasks;
            Ok(tasks.first().map(|task| task.state))
        };
        collector.sweep();
        assert_eq!(state(&collector)?, Some(TaskState::Coding), "its answer reads");
        collector.config.ttls.board = Duration::ZERO;
        collector.sweep();
        assert_eq!(state(&collector)?, Some(TaskState::ToTest));
        Ok(())
    }

    #[test]
    fn a_sweep_asks_git_again_for_a_repo_it_failed_on() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        repo.write_task()?;
        fs::create_dir_all(repo.root.join(".git"))?;
        let (mut collector, _inbox) = repo.collector()?;
        let failing = Git::new(Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("git"),
            stderr: String::new(),
        })));
        let inside = repo.root.join(".whackagent");
        assert_eq!(collector.roots.of(&failing, &inside), inside);
        collector.sweep();
        let git = collector.git.clone();
        assert_eq!(collector.roots.of(&git, &inside), repo.root);
        Ok(())
    }

    #[test]
    fn a_sweep_redraws_the_ages_on_screen() -> anyhow::Result<()> {
        const CLAIMED: &str = r#"[{"number": 10, "title": "Add collection", "state": "coding",
            "claims": [{"phase": "coding", "agent": "alice-mbp:/Users/alice/repo",
                        "since": "2026-12-02T10:30:00Z"}]}]"#;
        let repo = Repo::new("github")?;
        repo.write_task()?;
        let answers = repo.runner();
        let runner = FakeRunner::with(move |command| {
            if command.contains("-board list") {
                return Ok(CLAIMED.to_owned());
            }
            answers.run_with_input(Path::new(command), &[], Path::new("/"), None)
        });
        let plugins = PluginRoots::new(Some(PathBuf::from("/plugin")), repo.claude_home());
        let (mut collector, inbox, msgs) = repo.collector_with(plugins, Arc::new(runner))?;
        let aged = |collector: &mut Collector| {
            collector.changed = false;
            while msgs.try_recv().is_ok() {}
            collector.sweep();
            msgs.try_iter().any(|msg| msg == Msg::Aged)
        };
        assert!(!aged(&mut collector), "no task shows an age");
        collector.round();
        // The board, its pull requests and `git fetch`.
        for _ in 0..3 {
            collector.handle(inbox.recv_timeout(Duration::from_secs(3))?);
        }
        assert!(aged(&mut collector));
        Ok(())
    }

    #[test]
    fn a_snapshot_held_back_wakes_the_sync_to_be_written() -> anyhow::Result<()> {
        let repo = Repo::new("files")?;
        let (mut collector, _inbox) = repo.collector()?;
        collector.round();
        collector.unsaved = true;
        collector.save_snapshot();
        assert!(!collector.unsaved);
        collector.unsaved = true;
        collector.save_snapshot();
        assert!(collector.unsaved, "written twice in a row");
        assert!(collector.next_round() <= Instant::now() + SNAPSHOT_EVERY);
        Ok(())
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
        assert_eq!(sync.project.trouble, Some(SyncTrouble::BackendUnsupported));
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
            "/repo/.git/worktrees/10-add-collection/FETCH_HEAD",
        ]
        .map(|path| moved(Path::new(path)))
        .into();
        assert_eq!(
            moves,
            vec![
                Some(Moved::Files),
                Some(Moved::Refs),
                Some(Moved::Refs),
                None,
                Some(Moved::Refs),
                None,
                Some(Moved::Plan),
                Some(Moved::Plan),
                Some(Moved::Refs),
                Some(Moved::Refs),
                None,
                None,
            ]
        );
    }
}
