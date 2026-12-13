//! Entry point: terminal setup and teardown, event loop, the embedded conversation, sync
//! wiring, action and install threads, the relaunch after an install, saved tabs, hidden
//! sessions and thread events, `--render` and `--version` dispatch.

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
    actions::{self, Action, Actions, JobLink, JobLinker, ReleaseInstaller, Request},
    app::{App, Flow, Mode, Msg, ReleaseMsg, update},
    cli::{self, Command},
    domain::{HiddenSessions, JobId, Machine, Project, SessionTarget, Tabs, TaskKey, ThreadEvents},
    hidden_sessions::HiddenSessionsFile,
    hyperlinks,
    preferences::Preferences,
    render,
    saved_file::SavedFileError,
    screens::{ActiveScreen, ScreenState},
    sources::{LinksSource, PluginRoots, SessionsSource, SystemProcesses, SystemRunner},
    sync::{Cache, SyncConfig, Ttls, Worker},
    terminal::{MouseCapture, OuterModes, Output, PtyError, PtySession},
    thread_events::ThreadEventsFile,
};

/// Time between two frames of the animations: at most 10 redraws a second.
const TICK: Duration = Duration::from_millis(100);
/// Longest wait for every project's first answer in `--render --live`.
const LIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// Quiet time after the first answers: the projects they rebuilt still have to land.
const SETTLE: Duration = Duration::from_millis(500);
/// Where the board scripts and `scripts/board-hook` write the links, in tests.
const LINKS_VAR: &str = "WA_LINKS_FILE";
const CLAUDE_HOME: &str = ".claude";

fn main() -> Result<()> {
    match cli::parse(env::args().skip(1)).context("reading arguments")? {
        Command::Run => {
            let home = home()?;
            let preferences = Preferences::in_home(&home);
            let hidden = HiddenSessionsFile::in_home(&home);
            let thread_events = ThreadEventsFile::in_home(&home);
            let app = App::loading()
                .with_tabs(saved_tabs(&preferences)?)
                .with_hidden(saved_hidden(&hidden)?)
                .with_thread_events(saved_thread_events(&thread_events)?);
            let (sender, msgs) = mpsc::channel();
            let (wake, wakes) = mpsc::channel();
            forward(msgs, wake.clone());
            let plugins = PluginRoots::find(home.join(CLAUDE_HOME));
            let actions = Actions::new(Arc::new(SystemRunner), plugins.clone());
            let installer = ReleaseInstaller::in_home(Arc::new(SystemRunner), &home);
            let worker = Worker::spawn(sync_config(&home, plugins), sender.clone())
                .context("starting the sync")?;
            let linker = JobLinker::new(
                SessionsSource::new(home.join(CLAUDE_HOME), Arc::new(SystemProcesses)),
                links_source(&home),
            );
            let mut terminal = ratatui::init();
            restore_modes_on_panic();
            read_terminal(wake.clone());
            let loop_io = LoopIo {
                worker: &worker,
                wakes: &wakes,
                wake: &wake,
                preferences: &preferences,
                hidden: &hidden,
                thread_events: &thread_events,
                actions: &actions,
                installer: &installer,
                linker: &linker,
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
/// passed. Tabs as the user left them, only `project` kept when given.
fn synced_app(project: Option<&str>) -> Result<App> {
    let home = home()?;
    let (sender, inbox) = mpsc::channel();
    let _worker = Worker::spawn(
        sync_config(&home, PluginRoots::find(home.join(CLAUDE_HOME))),
        sender,
    )
    .context("starting the sync")?;
    let deadline = Instant::now() + LIVE_TIMEOUT;
    let mut app = App::loading().with_tabs(saved_tabs(&Preferences::in_home(&home))?);
    let mut settled = false;
    loop {
        let wait = if settled {
            SETTLE
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        let msg = match inbox.recv_timeout(wait) {
            Ok(Msg::Projects(projects)) => Msg::Projects(
                projects
                    .into_iter()
                    .filter(|shown| project.is_none_or(|name| shown.name() == name))
                    .collect(),
            ),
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

fn sync_config(home: &Path, plugins: PluginRoots) -> SyncConfig {
    SyncConfig {
        claude_home: home.join(CLAUDE_HOME),
        cache: Cache::in_home(home),
        plugins,
        runner: Arc::new(SystemRunner),
        processes: Arc::new(SystemProcesses),
        links: links_source(home),
        machine: Machine::new(&rustix::system::uname().nodename().to_string_lossy()),
        ttls: Ttls::default(),
    }
}

fn links_source(home: &Path) -> LinksSource {
    env::var_os(LINKS_VAR).map_or_else(|| LinksSource::in_home(home), LinksSource::new)
}

/// The tabs as the user left them; none from a file an older build wrote.
fn saved_tabs(preferences: &Preferences) -> Result<Tabs> {
    match preferences.load() {
        Ok(tabs) => Ok(tabs.unwrap_or_default()),
        Err(SavedFileError::Format(_)) => Ok(Tabs::default()),
        Err(error) => Err(error).context("reading the saved tabs"),
    }
}

/// The sessions the user hid; none from a file an older build wrote.
fn saved_hidden(file: &HiddenSessionsFile) -> Result<HiddenSessions> {
    match file.load() {
        Ok(hidden) => Ok(hidden.unwrap_or_default()),
        Err(SavedFileError::Format(_)) => Ok(HiddenSessions::default()),
        Err(error) => Err(error).context("reading the hidden sessions"),
    }
}

/// What the threads were told; none from a file an older build wrote.
fn saved_thread_events(file: &ThreadEventsFile) -> Result<ThreadEvents> {
    match file.load() {
        Ok(events) => Ok(events.unwrap_or_default()),
        Err(SavedFileError::Format(_)) => Ok(ThreadEvents::default()),
        Err(error) => Err(error).context("reading the thread events"),
    }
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
    hidden: &'a HiddenSessionsFile,
    thread_events: &'a ThreadEventsFile,
    actions: &'a Actions,
    installer: &'a ReleaseInstaller,
    linker: &'a JobLinker,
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
                Some(Ok(Output::Ended(0))) => msgs.push(Msg::Detach),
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
        preferences,
        hidden,
        thread_events,
        actions,
        installer,
        linker,
        outbox,
        ..
    } = io;
    for msg in msgs.drain(..) {
        *stale_frame |= !matches!(msg, Msg::Input(_) | Msg::Paste(_) | Msg::Mouse(_));
        match update(app, msg) {
            Flow::Continue => {}
            Flow::Refresh => worker.refresh(),
            Flow::SaveTabs => save_tabs(app, preferences),
            Flow::SaveHidden => save_hidden(app, hidden),
            Flow::SaveThreadEvents => save_thread_events(app, thread_events),
            Flow::Quit => return Ok(Some(Exit::Quit)),
            Flow::Relaunch => return Ok(Some(Exit::Relaunch)),
            Flow::Open(target) => open(app, target, thread_events, linker, outbox),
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
            Flow::Act(request) => act(actions, request, (*outbox).clone()),
            Flow::Install(tag) => install(installer, tag, (*outbox).clone()),
            Flow::Detach => detach(app, conversation),
            Flow::DetachThen(request) => {
                detach(app, conversation);
                act(actions, request, (*outbox).clone());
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

/// Takes the user to `target`, what its thread was told saved as seen first.
fn open(
    app: &mut App,
    target: SessionTarget,
    thread_events: &ThreadEventsFile,
    linker: &JobLinker,
    outbox: &Sender<Msg>,
) {
    if app.take_seen_thread_events() {
        save_thread_events(app, thread_events);
    }
    start(app, target, linker, outbox);
}

/// Takes the user to `target` on its own thread, never blocking a frame: `claude --bg` waits
/// for its session to start. The job comes back as [`Msg::Attached`], a failure as
/// [`Msg::OpenFailed`]. A job just started for a task is then linked to it: Claude writes its
/// session file a moment after `claude --bg` returns.
fn start(app: &App, target: SessionTarget, linker: &JobLinker, outbox: &Sender<Msg>) {
    let job_link = job_link(app, &target);
    let (linker, outbox) = (linker.clone(), outbox.clone());
    thread::spawn(move || {
        // The inbox only closes once the user quits: nobody is left to tell.
        let job = match actions::background_job(&target, &SystemRunner) {
            Ok(Some(job)) => job,
            Ok(None) => return,
            Err(error) => {
                outbox.send(Msg::OpenFailed(error.to_string())).ok();
                return;
            }
        };
        outbox
            .send(Msg::Attached {
                target,
                job: job.clone(),
            })
            .ok();
        if let Some(Err(error)) = job_link.map(|job_link| linker.link(&job_link(job))) {
            outbox.send(Msg::ActionFailed(error.to_string())).ok();
        }
    });
}

/// How to link the job `target` starts for a task of the open project: none when it runs a
/// session that was already running.
fn job_link(
    app: &App,
    target: &SessionTarget,
) -> Option<impl FnOnce(JobId) -> JobLink + Send + 'static> {
    let cwd = match target {
        SessionTarget::Start { cwd, .. } | SessionTarget::Resume { cwd, .. } => cwd.clone(),
        SessionTarget::Focus { .. } | SessionTarget::Attach { .. } | SessionTarget::Unknown => {
            return None;
        }
    };
    let TaskKey::Number(task) = app.conversation_task()? else {
        return None;
    };
    let (project, task) = (app.open_project()?.root().to_path_buf(), *task);
    Some(move |job| JobLink {
        project,
        task,
        job,
        cwd,
    })
}

/// Runs `request` on its own thread, never blocking a frame. A failure comes back as a message;
/// a board change asks for a fresh fetch, failed or not: what ran before the failure stays; an
/// update, the job it started.
fn act(actions: &Actions, request: Request, outbox: Sender<Msg>) {
    let actions = actions.clone();
    thread::spawn(move || {
        let ran = actions.run(&request);
        let started = (request.action == Action::Update).then(|| Msg::UpdateStarted {
            root: request.root.clone(),
            job: ran.as_ref().ok().cloned().flatten(),
        });
        let failure = ran.err().map(|error| match &request.action {
            Action::Next(step) => Msg::StepFailed {
                root: request.root.clone(),
                step: step.clone(),
                why: error.notes(),
            },
            _ => Msg::ActionFailed(error.to_string()),
        });
        let refresh = request.action.changes_board().then_some(Msg::Refresh);
        for msg in started.into_iter().chain(failure).chain(refresh) {
            // The inbox only closes once the user quits: nobody is left to tell.
            outbox.send(msg).ok();
        }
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

/// Saves the tabs of `app`: a failure shows as a notice, the TUI keeps running.
fn save_tabs(app: &mut App, preferences: &Preferences) {
    if let Err(error) = preferences.save(&app.tabs()) {
        update(
            app,
            Msg::ActionFailed(format!("onglets non enregistrés : {error}")),
        );
    }
}

/// Saves the sessions `app` hides: a failure shows as a notice, the TUI keeps running.
fn save_hidden(app: &mut App, file: &HiddenSessionsFile) {
    if let Err(error) = file.save(app.hidden()) {
        update(
            app,
            Msg::ActionFailed(format!("agents masqués non enregistrés : {error}")),
        );
    }
}

/// Saves what the threads were told: a failure shows as a notice, the TUI keeps running.
fn save_thread_events(app: &mut App, file: &ThreadEventsFile) {
    if let Err(error) = file.save(app.thread_events()) {
        update(
            app,
            Msg::ActionFailed(format!("événements des fils non enregistrés : {error}")),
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

/// Fits the conversation's terminal to where it shows now: the window, less the thread's tasks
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
