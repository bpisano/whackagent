//! The TUI on invented projects, for the README screenshot (`scripts/readme-shot`): no sync, no
//! session or board of this machine. `q` or `Esc` quits, like the app.

use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result};
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyEventKind},
};
use whackagent::{
    app::{App, Flow, Msg, update},
    domain::{
        AgentId, AutopilotProgress, Backend, LinkEvent, LockPhase, PrState, Project, PullRequest,
        Session, SessionId, SessionKind, SessionLink, SessionStatus, Tabs, Task, TaskId, TaskKey,
        TaskState, TitleSource,
    },
    screens::{ActiveScreen, ScreenState},
};

/// Longest wait for a key before the next frame.
const FRAME: Duration = Duration::from_millis(30);
/// Time between two frames of the animations.
const TICK: Duration = Duration::from_millis(100);

fn main() -> Result<()> {
    let mut app = App::loading().with_tabs(Tabs {
        open: Some(root("acme-shop")),
        ..Tabs::default()
    });
    update(&mut app, Msg::Projects(projects(SystemTime::now())));
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, app);
    ratatui::restore();
    result
}

/// Draws `app` and feeds it the keys until it quits. Whatever would reach a session, the
/// board or the sync is dropped: there is none behind the demo.
fn run(terminal: &mut DefaultTerminal, mut app: App) -> Result<()> {
    let width = terminal.size().context("reading the terminal size")?.width;
    update(&mut app, Msg::Resize(width));
    let mut screen_state = ScreenState::default();
    let mut last_tick = Instant::now();
    loop {
        terminal
            .draw(|frame| {
                frame.render_stateful_widget(
                    ActiveScreen::new(&app),
                    frame.area(),
                    &mut screen_state,
                );
            })
            .context("drawing the frame")?;
        let mut msgs = Vec::new();
        if app.is_animating() && last_tick.elapsed() >= TICK {
            msgs.push(Msg::Tick);
            last_tick = Instant::now();
        }
        if event::poll(FRAME).context("waiting for a key")? {
            match event::read().context("reading a key")? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    msgs.extend(ActiveScreen::new(&app).on_key(key));
                }
                Event::Resize(width, _) => msgs.push(Msg::Resize(width)),
                _ => {}
            }
        }
        for msg in msgs {
            if update(&mut app, msg) == Flow::Quit {
                return Ok(());
            }
        }
    }
}

fn root(name: &str) -> PathBuf {
    PathBuf::from("/demo").join(name)
}

fn task(number: u32, title: &str, state: TaskState) -> Task {
    Task::new(TaskKey::Number(TaskId(number)), title, state)
}

fn in_sprint(name: &str, task: Task) -> Task {
    Task {
        sprint: Some(name.to_owned()),
        ..task
    }
}

fn with_pr(task: Task, number: u32, state: PrState) -> Task {
    Task {
        pr: Some(PullRequest {
            number,
            state,
            url: format!("https://github.com/acme/acme-shop/pull/{number}"),
            merged_at: None,
            head: String::new(),
            base: String::new(),
        }),
        ..task
    }
}

fn session(id: &str, title: &str, status: SessionStatus, project: &str) -> Session {
    Session {
        id: SessionId(id.to_owned()),
        title: title.to_owned(),
        title_source: TitleSource::Conversation,
        status,
        pid: 1,
        project: root(project),
        cwd: root(project),
        job: None,
        autopilot: None,
        parent: None,
        last_active: None,
        kind: SessionKind::Request,
        command: None,
        request: None,
        asked: Vec::new(),
        last_message: None,
        question: None,
        ended: false,
        named_tasks: Vec::new(),
    }
}

/// The autopilot `session` runs: its agent `agent` took task `number`'s lock at `at`.
fn claim(session: &str, agent: &str, number: u32, at: SystemTime) -> SessionLink {
    SessionLink {
        task: TaskKey::Number(TaskId(number)),
        session: SessionId(session.to_owned()),
        agent: Some(AgentId(agent.to_owned())),
        phase: LockPhase::Coding,
        event: LinkEvent::Claim,
        change: None,
        cwd: root("acme-shop"),
        at,
        running: None,
    }
}

fn project(name: &str, tasks: Vec<Task>, sessions: Vec<Session>) -> Project {
    let mut project = Project::new(root(name));
    project.tasks = tasks;
    project.sessions = sessions;
    project
}

/// The open project: a sprint coded by an autopilot, a PR ready, ideas for later.
fn acme_shop(now: SystemTime) -> Project {
    let sprint = "Checkout";
    let mut acme = project(
        "acme-shop",
        vec![
            in_sprint(sprint, task(42, "Add Apple Pay", TaskState::Coding)),
            in_sprint(sprint, task(43, "Show payment errors", TaskState::Coding)),
            in_sprint(
                sprint,
                with_pr(
                    task(41, "Save the address", TaskState::ToTest),
                    57,
                    PrState::Draft,
                ),
            ),
            with_pr(
                task(38, "Add a dark mode", TaskState::ToClose),
                55,
                PrState::Open,
            ),
            task(44, "Send an order receipt", TaskState::Todo),
            task(45, "Add gift cards", TaskState::Draft),
            task(36, "Fix the cart total", TaskState::Done),
        ],
        vec![
            Session {
                autopilot: Some(AutopilotProgress {
                    done: 1,
                    total: 3,
                    since: now - Duration::from_mins(20),
                }),
                ..session("s1", "Autopilot", SessionStatus::Running, "acme-shop")
            },
            session(
                "s2",
                "Add a dark mode",
                SessionStatus::Question,
                "acme-shop",
            ),
        ],
    );
    acme.backend = Backend::Github;
    acme.links = vec![
        claim("s1", "a41", 41, now - Duration::from_mins(18)),
        claim("s1", "a42", 42, now - Duration::from_mins(10)),
        claim("s1", "a43", 43, now - Duration::from_mins(9)),
    ];
    acme
}

/// Every project of the demo, the way the sync would send them.
fn projects(now: SystemTime) -> Vec<Project> {
    vec![
        acme_shop(now),
        project(
            "notes-app",
            vec![task(12, "Sync notes", TaskState::Coding)],
            vec![session(
                "s3",
                "Sync notes",
                SessionStatus::Running,
                "notes-app",
            )],
        ),
        project(
            "trail-map",
            vec![task(7, "Show the elevation", TaskState::Todo)],
            Vec::new(),
        ),
    ]
}
