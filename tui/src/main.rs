//! Entry point: terminal setup and teardown, event loop, the embedded conversation, sync
//! wiring, action and install threads, the relaunch after an install, saved tabs, `--render`
//! and `--version` dispatch.

use std::{
    collections::VecDeque,
    env,
    fmt::Display,
    io::{self, Write},
    mem,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    layout::{Position, Rect, Size},
};
use whackagent::{
    actions::{
        self, Action, Actions, Answer, BoardQueue, Change, ReleaseInstaller, Request,
        WorkspaceLauncher,
    },
    app::{App, Flow, ImportMsg, Mode, Msg, ReleaseMsg, update},
    cli::{self, Command},
    domain::{
        Machine, Project, Reversible, SessionTarget, Tabs, TaskKey, WorkspaceId,
    },
    hyperlinks,
    preferences::Preferences,
    render,
    saved_file::SavedFileError,
    screens::{ActiveScreen, ScreenState},
    sources::{self, PluginRoots, SystemProcesses, SystemRunner, WorkspaceJournal},
    sync::{Cache, SyncConfig, Ttls, Worker},
    terminal::{MouseCapture, OuterModes, Output, PtyError, PtySession},
};

/// Time between two frames of the animations: at most 10 redraws a second.
const TICK: Duration = Duration::from_millis(100);
/// Longest wait for every project's first answer in `--render --live`.
const LIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// Quiet time after the first answers: the projects they rebuilt still have to land.
const SETTLE: Duration = Duration::from_millis(500);
/// Where the board scripts and `scripts/board-hook` write the workspace journal, in tests.
const JOURNAL_VAR: &str = "WA_WORKSPACES_FILE";
const CLAUDE_HOME: &str = ".claude";

fn main() -> Result<()> {
    match cli::parse(env::args().skip(1)).context("reading arguments")? {
        Command::Run => {
            let home = home()?;
            let preferences = Preferences::in_home(&home);
            let tabs = saved_tabs(&preferences)?;
            let config = sync_config(&home, PluginRoots::find(home.join(CLAUDE_HOME)), &tabs);
            let plugins = config.plugins.clone();
            let app = App::loading().with_tabs(tabs);
            let (sender, msgs) = mpsc::channel();
            let (wake, wakes) = mpsc::channel();
            forward(msgs, wake.clone());
            let journal = journal_source(&home);
            let launcher = WorkspaceLauncher::new(journal.clone(), home.join(CLAUDE_HOME));
            let actions =
                Actions::new(Arc::new(SystemRunner), plugins).with_launcher(launcher);
            let answers = sender.clone();
            let boards = BoardQueue::new(move |answer| tell_answer(answer, &answers));
            let installer = ReleaseInstaller::in_home(Arc::new(SystemRunner), &home);
            let worker = Worker::spawn(config, sender.clone()).context("starting the sync")?;
            let mut terminal = ratatui::init();
            restore_modes_on_panic();
            read_terminal(wake.clone());
            let loop_io = LoopIo {
                worker: &worker,
                wakes: &wakes,
                wake: &wake,
                preferences: &preferences,
                journal: &journal,
                actions: &actions,
                boards: &boards,
                installer: &installer,
                outbox: &sender,
            };
            let result = OuterModes::ask(&mut io::stdout())
                .context("asking the terminal's modes")
                .and_then(|()| run(&mut terminal, app, &loop_io));
            let restored = restore_modes(&mut io::stdout());
            ratatui::restore();
            let exit = result.and_then(|exit| {
                restored.context("restoring the terminal's modes")?;
                Ok(exit)
            })?;
            match exit {
                Exit::Quit => Ok(()),
                Exit::Relaunch => relaunch(),
            }
        }
        Command::Render {
            size,
            project,
            live,
        } => {
            let app = if live {
                synced_app(project.as_deref())?
            } else {
                App::new(project.map(Project::new).into_iter().collect())
            };
            let text = render::to_text(&app, size);
            io::stdout()
                .write_all(text.as_bytes())
                .context("printing the screen")
        }
        Command::Version => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

/// The app after the first sync: every project answered once or failed, or `LIVE_TIMEOUT`
/// passed. Tabs as the user left them, only the one of the project named `project` when given.
fn synced_app(project: Option<&str>) -> Result<App> {
    let home = home()?;
    let mut tabs = saved_tabs(&Preferences::in_home(&home))?;
    // The sync reads every project: the snapshot it saves is the one the next launch shows.
    let config = sync_config(&home, PluginRoots::find(home.join(CLAUDE_HOME)), &tabs);
    tabs.order
        .retain(|root| project.is_none_or(|name| Project::new(root).name() == name));
    let (sender, inbox) = mpsc::channel();
    let _worker = Worker::spawn(config, sender).context("starting the sync")?;
    let deadline = Instant::now() + LIVE_TIMEOUT;
    let mut app = App::loading().with_tabs(tabs);
    let mut settled = false;
    loop {
        let wait = if settled {
            SETTLE
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        let msg = match inbox.recv_timeout(wait) {
            Ok(msg) => msg,
            Err(RecvTimeoutError::Timeout) => return Ok(app),
            Err(RecvTimeoutError::Disconnected) => bail!("the sync stopped"),
        };
        settled |= msg == Msg::Progress(None);
        update(&mut app, msg);
    }
}

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("HOME").context("reading HOME")?))
}

/// What the sync reads and how often, for the projects of `tabs`.
fn sync_config(home: &Path, plugins: PluginRoots, tabs: &Tabs) -> SyncConfig {
    SyncConfig {
        projects: tabs.order.clone(),
        claude_home: home.join(CLAUDE_HOME),
        cache: Cache::in_home(home),
        plugins,
        runner: Arc::new(SystemRunner),
        processes: Arc::new(SystemProcesses),
        journal: journal_source(home),
        machine: Machine::new(&rustix::system::uname().nodename().to_string_lossy()),
        ttls: Ttls::default(),
    }
}

fn journal_source(home: &Path) -> WorkspaceJournal {
    env::var_os(JOURNAL_VAR).map_or_else(|| WorkspaceJournal::in_home(home), WorkspaceJournal::new)
}

/// The tabs as the user left them; none from a file that can't be read as tabs. Those of an
/// older build are saved again at once, as the user's own: they are sorted out only once.
fn saved_tabs(preferences: &Preferences) -> Result<Tabs> {
    let saved = match preferences.load() {
        Ok(tabs) => tabs.unwrap_or_default(),
        Err(SavedFileError::Format(_)) => Tabs::default(),
        Err(error) => return Err(error).context("reading the saved tabs"),
    };
    if saved.chosen {
        return Ok(saved);
    }
    let tabs = saved.into_chosen(sources::is_configured);
    preferences.save(&tabs).context("saving the tabs")?;
    Ok(tabs)
}

/// Everything that can wake the event loop.
enum Wake {
    /// What the sync and the action threads report.
    Msg(Msg),
    /// What the terminal told, or why it can't be read.
    Terminal(io::Result<Event>),
    /// The conversation printed, or ended.
    Output,
}

/// Passes what comes in `msgs` on to the loop, on its own thread.
fn forward(msgs: Receiver<Msg>, wake: Sender<Wake>) {
    thread::spawn(move || {
        for msg in msgs {
            if wake.send(Wake::Msg(msg)).is_err() {
                break;
            }
        }
    });
}

/// Reads the terminal's events for the loop, on its own thread, until one can't be read.
fn read_terminal(wake: Sender<Wake>) {
    thread::spawn(move || {
        loop {
            let event = event::read();
            let failed = event.is_err();
            if wake.send(Wake::Terminal(event)).is_err() || failed {
                break;
            }
        }
    });
}

/// What the event loop talks to besides the terminal.
struct LoopIo<'a> {
    worker: &'a Worker,
    wakes: &'a Receiver<Wake>,
    /// Into `wakes`: what the conversation's reader reports.
    wake: &'a Sender<Wake>,
    preferences: &'a Preferences,
    journal: &'a WorkspaceJournal,
    actions: &'a Actions,
    /// Where the changes of task states wait for their turn.
    boards: &'a BoardQueue,
    installer: &'a ReleaseInstaller,
    /// Back into the inbox: what the action threads report.
    outbox: &'a Sender<Msg>,
}

/// How the event loop ended.
enum Exit {
    /// The user quit.
    Quit,
    /// A newer release was installed: the TUI starts again on it.
    Relaunch,
}

fn run(terminal: &mut DefaultTerminal, mut app: App, io: &LoopIo) -> Result<Exit> {
    let width = terminal.size().context("reading the terminal size")?.width;
    update(&mut app, Msg::Resize(width));
    let mut conversation: Option<PtySession> = None;
    let mut stale_frame = true;
    let mut last_tick = Instant::now();
    let mut screen_state = ScreenState::default();
    let mut mouse = MouseCapture::default();
    let mut msgs = Vec::new();
    let mut printed = false;
    loop {
        if mem::take(&mut printed) {
            match conversation.as_mut().map(PtySession::pump) {
                None | Some(Ok(Output::Quiet)) => {}
                Some(Ok(Output::Changed)) => stale_frame = true,
                Some(Ok(Output::Ended(0))) => msgs.push(Msg::AttachClosed),
                Some(Ok(Output::Ended(code))) => msgs.push(Msg::AttachFailed(code)),
                Some(Err(error)) => {
                    fail(&mut app, &mut conversation, error);
                    stale_frame = true;
                }
            }
        }
        if let Some(exit) = apply(
            &mut msgs,
            &mut app,
            &mut conversation,
            terminal,
            io,
            &mut stale_frame,
        )? {
            return Ok(exit);
        }
        mouse
            .follow(
                &mut io::stdout(),
                conversation.as_ref().map(PtySession::screen),
            )
            .context("following the conversation's mouse")?;
        if stale_frame {
            fit(terminal, &mut app, &mut conversation)?;
            draw(terminal, &app, conversation.as_ref(), &mut screen_state)?;
            stale_frame = false;
        }
        let next_frame = app
            .is_animating()
            .then(|| TICK.saturating_sub(last_tick.elapsed()));
        let first = sleep_until_woken(io.wakes, next_frame)?;
        if app.is_animating() && last_tick.elapsed() >= TICK {
            msgs.push(Msg::Tick);
            last_tick = Instant::now();
        }
        for wake in first.into_iter().chain(io.wakes.try_iter()) {
            match wake {
                Wake::Msg(msg) => msgs.push(msg),
                Wake::Output => printed = true,
                Wake::Terminal(event) => {
                    let mut next = Some(event.context("reading a key")?);
                    // Keys a paste outside the conversation stands for, typed one by one as
                    // before pastes came as one event.
                    let mut typed: VecDeque<KeyEvent> = VecDeque::new();
                    while let Some(event) = next {
                        // Each event is read against the app its predecessors left: a key typed
                        // right after one that opens the conversation goes to it.
                        if let Some(exit) = apply(
                            &mut msgs,
                            &mut app,
                            &mut conversation,
                            terminal,
                            io,
                            &mut stale_frame,
                        )? {
                            return Ok(exit);
                        }
                        stale_frame |= read_event(event, &app, &mut msgs, &mut typed);
                        next = typed.pop_front().map(Event::Key);
                    }
                }
            }
        }
    }
}

/// The wake that ends the thread's sleep, none when `next_frame` passes first. Without a frame
/// to come, only a wake ends it.
fn sleep_until_woken(wakes: &Receiver<Wake>, next_frame: Option<Duration>) -> Result<Option<Wake>> {
    let Some(wait) = next_frame else {
        return wakes.recv().map(Some).context("waiting for a wake");
    };
    match wakes.recv_timeout(wait) {
        Ok(wake) => Ok(Some(wake)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => bail!("nothing left to wake the loop"),
    }
}

/// Updates `app` with each of `msgs` and does what it asks in return. How the loop ends, when
/// one of them ends it.
fn apply(
    msgs: &mut Vec<Msg>,
    app: &mut App,
    conversation: &mut Option<PtySession>,
    terminal: &mut DefaultTerminal,
    io: &LoopIo,
    stale_frame: &mut bool,
) -> Result<Option<Exit>> {
    let LoopIo {
        worker,
        wake,
        actions,
        installer,
        outbox,
        ..
    } = io;
    for msg in msgs.drain(..) {
        *stale_frame |= !matches!(msg, Msg::Input(_) | Msg::Paste(_) | Msg::Mouse(_));
        match update(app, msg) {
            Flow::Continue => {}
            Flow::Refresh => worker.refresh(),
            flow @ (Flow::SaveTabs | Flow::Archive(_) | Flow::Journal(_)) => {
                persist(app, &flow, io);
            }
            Flow::Quit => return Ok(Some(Exit::Quit)),
            Flow::Relaunch => return Ok(Some(Exit::Relaunch)),
            Flow::Open(target) => {
                hang_up_replaced(app, conversation);
                open(app, target, actions, outbox);
            }
            Flow::Attach(job) => {
                let size = conversation_size(terminal, app)?;
                let wake = (*wake).clone();
                let printed = move || {
                    // A closed loop has nobody to wake.
                    wake.send(Wake::Output).ok();
                };
                match actions::attach(&job, size, printed) {
                    Ok(session) => *conversation = Some(session),
                    Err(error) => fail(app, conversation, error),
                }
            }
            Flow::Resize => fit(terminal, app, conversation)?,
            Flow::Input(key) => drive(app, conversation, |session| session.press(key)),
            Flow::Paste(text) => drive(app, conversation, |session| session.paste(&text)),
            Flow::Mouse(event) => {
                let area = conversation_area(terminal, app)?;
                drive(app, conversation, |session| session.point(event, area));
            }
            Flow::Act(request) => act(actions, app, request, (*outbox).clone()),
            Flow::Acts(changes) => change(app, changes, io),
            Flow::ScanFolders => scan_home((*outbox).clone()),
            Flow::Install(tag) => install(installer, tag, (*outbox).clone()),
            Flow::Detach => detach(app, conversation),
            Flow::DetachThen(request) => {
                detach(app, conversation);
                act(actions, app, request, (*outbox).clone());
            }
        }
    }
    Ok(None)
}

/// Adds to `msgs` what `event` asks of `app`, to `typed` the keys a paste outside the
/// conversation stands for. Whether the frame must be drawn again for it.
fn read_event(
    event: Event,
    app: &App,
    msgs: &mut Vec<Msg>,
    typed: &mut VecDeque<KeyEvent>,
) -> bool {
    match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => {
            msgs.extend(ActiveScreen::new(app).on_key(key));
        }
        Event::Key(_) => {}
        Event::Resize(width, _) => msgs.push(Msg::Resize(width)),
        Event::Mouse(event) => msgs.push(Msg::Mouse(event)),
        Event::Paste(text) if app.mode() == Mode::Conversation => msgs.push(Msg::Paste(text)),
        Event::Paste(text) => typed.extend(typed_keys(&text)),
        Event::FocusGained | Event::FocusLost => return true,
    }
    false
}

/// The keys a terminal types for `text` when it can't paste it as one event.
fn typed_keys(text: &str) -> impl Iterator<Item = KeyEvent> + '_ {
    text.chars().map(|letter| {
        KeyEvent::from(match letter {
            '\r' | '\n' => KeyCode::Enter,
            '\t' => KeyCode::Tab,
            letter => KeyCode::Char(letter),
        })
    })
}

/// Hangs up the conversation left on screen while another one starts: it would take the keys
/// meant for that one, and its end would close it.
fn hang_up_replaced(app: &App, conversation: &mut Option<PtySession>) {
    if app.is_starting() {
        *conversation = None;
    }
}

/// Takes the user to `target`.
fn open(app: &App, target: SessionTarget, actions: &Actions, outbox: &Sender<Msg>) {
    let launcher = actions.launcher().seeing(app.conversations());
    start(app, target, launcher, outbox);
}

/// Takes the user to `target` on its own thread, never blocking a frame: `claude --bg` waits
/// for its session to start. The job comes back as [`Msg::Attached`], a failure as
/// [`Msg::OpenFailed`].
fn start(app: &App, target: SessionTarget, launcher: WorkspaceLauncher, outbox: &Sender<Msg>) {
    let tasks: Vec<TaskKey> = app.conversation_task().cloned().into_iter().collect();
    let outbox = outbox.clone();
    thread::spawn(move || {
        // The inbox only closes once the user quits: nobody is left to tell.
        let job = match actions::background_job(&target, &tasks, &launcher, &SystemRunner) {
            Ok(Some(job)) => job,
            Ok(None) => return,
            Err(error) => {
                outbox.send(Msg::OpenFailed(error.to_string())).ok();
                return;
            }
        };
        outbox.send(Msg::Attached { target, job }).ok();
    });
}

/// Hands `changes` to the boards, the journal told first of the tasks asked back: the sync must
/// not archive their workspaces meanwhile. A journal that refuses shows as a notice, the changes
/// still go.
fn change(app: &mut App, changes: Vec<Change>, io: &LoopIo) {
    let actions = io.actions.seeing(app.conversations());
    for change in changes {
        if let Action::Restore { tasks } = &change.request.action {
            let tasks: Vec<TaskKey> = tasks.iter().map(|(task, _)| task.clone()).collect();
            if let Err(error) = io.journal.restoring(&change.request.root, &tasks) {
                let why = format!("journal des workspaces : {error}");
                update(app, Msg::ActionFailed(why));
            }
        }
        io.boards.push(actions.clone(), change);
    }
}

/// Reports how a change of task states ended, then asks for a fresh fetch once the last one
/// waiting ended, failed or not: what ran before the failure stays.
fn tell_answer(answer: Answer, outbox: &Sender<Msg>) {
    let Change { id, request } = answer.change;
    let settled = Msg::Settled {
        change: id,
        root: request.root,
        tasks: request.action.shown_ahead().unwrap_or_default(),
        failure: answer.failure,
    };
    for msg in [Some(settled), answer.last.then_some(Msg::Refresh)].into_iter().flatten() {
        // The inbox only closes once the user quits: nobody is left to tell.
        outbox.send(msg).ok();
    }
}

/// Runs `request` on its own thread, never blocking a frame. A failure comes back as a message; a
/// board change asks for a fresh fetch, failed or not: what ran before the failure stays; an
/// update or a next step, the job it started.
fn act(actions: &Actions, app: &App, request: Request, outbox: Sender<Msg>) {
    let actions = actions.seeing(app.conversations());
    thread::spawn(move || {
        let ran = actions.run(&request);
        let started = (request.action == Action::Update).then(|| Msg::UpdateStarted {
            root: request.root.clone(),
            job: ran.as_ref().ok().cloned().flatten(),
        });
        let ended = match &request.action {
            Action::Next(step) => Some(Msg::StepEnded {
                root: request.root.clone(),
                step: step.clone(),
                job: ran.as_ref().ok().cloned().flatten(),
            }),
            _ => None,
        };
        let failure = ran.err().map(|error| match &request.action {
            Action::Next(step) => Msg::StepFailed {
                root: request.root.clone(),
                step: step.clone(),
                why: error.notes(),
            },
            _ => Msg::ActionFailed(error.to_string()),
        });
        let refresh = request.action.changes_board().then_some(Msg::Refresh);
        for msg in [started, failure, ended, refresh].into_iter().flatten() {
            // The inbox only closes once the user quits: nobody is left to tell.
            outbox.send(msg).ok();
        }
    });
}

/// Reads the folders of the home on its own thread, never blocking a frame: they come back as
/// [`ImportMsg::Listed`], a few at a time, then [`ImportMsg::Scanned`].
fn scan_home(outbox: Sender<Msg>) {
    thread::spawn(move || {
        let tell = |msg| outbox.send(Msg::Import(msg)).is_ok();
        // Sessions name their project by its real path. Without a home there is nothing to list.
        if let Some(home) = home().ok().and_then(|home| home.canonicalize().ok()) {
            sources::scan_folders(&home, |found| tell(ImportMsg::Listed(found)));
        }
        // The inbox only closes once the user quits: nobody is left to tell.
        tell(ImportMsg::Scanned);
    });
}

/// Installs the release tagged `tag` on its own thread, never blocking a frame: each step comes
/// back as [`ReleaseMsg::Step`], the end as [`ReleaseMsg::Installed`] or [`ReleaseMsg::Failed`].
fn install(installer: &ReleaseInstaller, tag: String, outbox: Sender<Msg>) {
    let installer = installer.clone();
    thread::spawn(move || {
        // The inbox only closes once the user quits: nobody is left to tell.
        let ran = installer.install(&tag, |step| {
            outbox.send(Msg::Release(ReleaseMsg::Step(step))).ok();
        });
        let end = ran.map_or_else(
            |error| Msg::Release(ReleaseMsg::Failed(error.to_string())),
            |()| Msg::Release(ReleaseMsg::Installed),
        );
        outbox.send(end).ok();
    });
}

/// Replaces this process with the TUI just installed, with the same arguments, once the
/// terminal is restored. Returns only when it can't.
fn relaunch() -> Result<()> {
    let exe = env::current_exe().context("finding the TUI")?;
    let error = process::Command::new(installed_path(exe))
        .args(env::args_os().skip(1))
        .exec();
    Err(error).context("relaunching the TUI")
}

/// Where the install put the TUI that ran from `exe`. Linux names a replaced binary
/// `<path> (deleted)`, and the new one sits at `<path>`.
fn installed_path(exe: PathBuf) -> PathBuf {
    match exe
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
    {
        Some(path) => PathBuf::from(path),
        None => exe,
    }
}

/// Draws `app`, `conversation` attached if any, then makes its PR links clickable.
fn draw(
    terminal: &mut DefaultTerminal,
    app: &App,
    conversation: Option<&PtySession>,
    screen_state: &mut ScreenState,
) -> Result<()> {
    screen_state.links.clear();
    let frame = terminal
        .draw(|frame| {
            let screen = ActiveScreen::new(app);
            let screen = match conversation {
                Some(session) => screen.with_terminal(session.screen()),
                None => screen,
            };
            frame.render_stateful_widget(screen, frame.area(), screen_state);
        })
        .context("drawing the frame")?;
    hyperlinks::print(&mut io::stdout(), &screen_state.links, frame.buffer)
        .context("printing the links")
}

/// Writes to disk what `flow` says `app` changed, nothing for a flow that changed nothing.
fn persist(app: &mut App, flow: &Flow, io: &LoopIo) {
    match flow {
        Flow::SaveTabs => save_tabs(app, io),
        Flow::Archive(ids) => archive(app, io.journal, ids),
        Flow::Journal(action) => journal(app, io.journal, action),
        _ => {}
    }
}

/// Saves the tabs of `app` and has the sync keep up to date their projects: a failure shows as a
/// notice, the TUI keeps running.
fn save_tabs(app: &mut App, io: &LoopIo) {
    let tabs = app.tabs();
    let saved = io.preferences.save(&tabs);
    io.worker.track(tabs.order);
    if let Err(error) = saved {
        update(
            app,
            Msg::ActionFailed(format!("onglets non enregistrés : {error}")),
        );
    }
}

/// Writes the workspaces `ids` as archived: a failure shows as a notice, the TUI keeps
/// running.
fn archive(app: &mut App, journal: &WorkspaceJournal, ids: &[WorkspaceId]) {
    if let Err(error) = journal.archive(|_| ids.to_vec()) {
        update(
            app,
            Msg::ActionFailed(format!("workspaces non archivés : {error}")),
        );
    }
}

/// Writes the lines telling `action`, already shown: a failure takes it back and shows as a
/// notice, the TUI keeps running.
fn journal(app: &mut App, journal: &WorkspaceJournal, action: &Reversible) {
    if let Err(error) = journal.record(action) {
        update(
            app,
            Msg::JournalFailed(action.clone(), format!("journal des workspaces : {error}")),
        );
    }
}

/// Runs `step` on the conversation, if any; hangs it up when it fails.
fn drive(
    app: &mut App,
    conversation: &mut Option<PtySession>,
    step: impl FnOnce(&mut PtySession) -> Result<(), PtyError>,
) {
    if let Some(Err(error)) = conversation.as_mut().map(step) {
        fail(app, conversation, error);
    }
}

/// Closes the conversation's `claude attach`, saying why when it can't.
fn detach(app: &mut App, conversation: &mut Option<PtySession>) {
    if let Some(Err(error)) = conversation.take().map(PtySession::close) {
        update(app, Msg::OpenFailed(error.to_string()));
    }
}

/// Shows why the conversation failed and hangs it up; its job keeps running.
fn fail(app: &mut App, conversation: &mut Option<PtySession>, error: impl Display) {
    update(app, Msg::OpenFailed(error.to_string()));
    *conversation = None;
}

/// Gives the terminal back the modes the TUI changed: the mouse capture and [`OuterModes`].
fn restore_modes(out: &mut impl Write) -> io::Result<()> {
    let released = MouseCapture::release(out);
    OuterModes::restore(out).and(released)
}

/// Restores the terminal's modes before the panic is told, like `ratatui::init` restores the
/// screen: still in the alternate screen, where the keyboard modes were asked.
fn restore_modes_on_panic() {
    let told = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // Stdout may be gone mid-panic, and ratatui's hook comes next: nobody to tell.
        restore_modes(&mut io::stdout()).ok();
        told(panic);
    }));
}

/// Where the conversation's terminal is in the window as it is now.
fn conversation_area(terminal: &DefaultTerminal, app: &App) -> Result<Rect> {
    let window = terminal.size().context("reading the window size")?;
    Ok(ActiveScreen::new(app).conversation_area(Rect::from((Position::ORIGIN, window))))
}

/// The conversation's terminal size in the window as it is now.
fn conversation_size(terminal: &DefaultTerminal, app: &App) -> Result<Size> {
    let window = terminal.size().context("reading the window size")?;
    Ok(ActiveScreen::new(app).conversation_size(window))
}

/// Fits the conversation's terminal to where it shows now: the window, less the workspace's tasks
/// when they appear or go.
fn fit(
    terminal: &DefaultTerminal,
    app: &mut App,
    conversation: &mut Option<PtySession>,
) -> Result<()> {
    let size = conversation_size(terminal, app)?;
    drive(app, conversation, |session| session.resize(size));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use whackagent::domain::{Task, TaskId, TaskState};

    fn sleeping() -> Result<PtySession, PtyError> {
        PtySession::spawn("sleep", &["5"], Size::new(20, 5), || {})
    }

    #[test]
    fn the_conversation_left_hangs_up_while_another_starts() -> Result<()> {
        let mut project = Project::new("/repo");
        let key = TaskKey::Number(TaskId(14));
        let mut task = Task::new(key.clone(), "Link sessions", TaskState::Todo);
        task.target = Some(SessionTarget::Start {
            cwd: "/repo".into(),
            prompt: None,
        });
        project.tasks = vec![task];
        let mut app = App::new(vec![project]);
        let mut conversation = Some(sleeping()?);
        hang_up_replaced(&app, &mut conversation);
        assert!(conversation.is_some(), "nothing starts");
        update(&mut app, Msg::Open(key));
        hang_up_replaced(&app, &mut conversation);
        assert!(conversation.is_none());
        Ok(())
    }
}
