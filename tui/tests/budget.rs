//! A frame of a big board is drawn within its time budget, in the dev build.

mod common;

use std::time::{Duration, Instant};

use ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::{Buffer, Cell},
    crossterm::event::{KeyCode, KeyEvent},
    layout::Size,
};
use whackagent::{
    app::{App, Msg, update},
    domain::{
        PrState, PullRequest, Session, SessionId, SessionStatus, Task, TaskId, TaskKey, TaskState,
    },
    screens::{ActiveScreen, ScreenState},
};

const SIZE: Size = Size::new(200, 60);
const BUDGET: Duration = Duration::from_millis(16);
const SPRINTS: u32 = 20;
const SPRINT_TASKS: u32 = 25;
const SESSIONS: usize = 50;

/// The prototype's board grown big: 500 tasks in weathr's sprints, 50 sessions over five
/// projects.
fn big_app() -> App {
    const STATES: [TaskState; 6] = [
        TaskState::Draft,
        TaskState::Todo,
        TaskState::Coding,
        TaskState::ToTest,
        TaskState::ToClose,
        TaskState::Done,
    ];
    const STATUSES: [SessionStatus; 4] = [
        SessionStatus::Running,
        SessionStatus::Question,
        SessionStatus::Idle,
        SessionStatus::Blocked,
    ];
    const PROJECTS: [&str; 5] = ["weathr", "Courriel", "french-map", "MacSnow", "Vue"];

    let mut projects = common::projects();
    let template: Option<Session> = projects
        .iter()
        .find_map(|project| project.sessions.first().cloned());
    let tasks: Vec<Task> = (0..SPRINTS * SPRINT_TASKS)
        .zip(STATES.into_iter().cycle())
        .map(|(number, state)| Task {
            sprint: Some(format!("Sprint {}", number / SPRINT_TASKS)),
            pr: (number % 10 == 0).then(|| PullRequest {
                number: 1_000 + number,
                state: PrState::Open,
                url: format!("https://github.com/acme/weathr/pull/{number}"),
                merged_at: None,
                head: format!("wa/{number}-x"),
                base: "main".to_owned(),
            }),
            ..Task::new(
                TaskKey::Number(TaskId(number)),
                format!("Ajouter la tâche {number}"),
                state,
            )
        })
        .collect();
    for project in &mut projects {
        project.sessions.clear();
        if project.name() == "weathr" {
            project.tasks.clone_from(&tasks);
        }
    }
    let sessions = (0..SESSIONS)
        .zip(STATUSES.into_iter().cycle())
        .zip(PROJECTS.into_iter().cycle());
    for ((number, status), name) in sessions {
        let root = common::root(name);
        let session = template.clone().map(|template| Session {
            id: SessionId(format!("thread-{number}")),
            title: format!("Thread {number}"),
            status,
            project: root.clone(),
            cwd: root,
            ..template
        });
        if let Some(project) = projects.iter_mut().find(|project| project.name() == name) {
            project.sessions.extend(session);
        }
    }

    let mut app = common::proto_app();
    update(&mut app, Msg::Workspaces(common::workspaces(&projects)));
    update(&mut app, Msg::Projects(projects));
    update(&mut app, Msg::Resize(SIZE.width));
    app
}

/// Draws `app` once: how long it took, and what it drew.
fn draw(
    app: &App,
    terminal: &mut Terminal<TestBackend>,
    state: &mut ScreenState,
) -> (Duration, Buffer) {
    let started = Instant::now();
    // The test backend can't fail: its error type has no value.
    let Ok(_) = terminal.draw(|frame| {
        frame.render_stateful_widget(ActiveScreen::new(app), frame.area(), state);
    });
    (started.elapsed(), terminal.backend().buffer().clone())
}

/// The middle one of `times`: a test running beside others gets a slow draw now and then.
fn median(mut times: Vec<Duration>) -> Duration {
    times.sort_unstable();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

fn text(buffer: &Buffer) -> String {
    buffer.content().iter().map(Cell::symbol).collect()
}

#[test]
fn a_500_task_board_renders_within_a_frame() {
    let app = big_app();
    let Ok(mut terminal) = Terminal::new(TestBackend::new(SIZE.width, SIZE.height));
    let mut state = ScreenState::default();
    let (_, shown) = draw(&app, &mut terminal, &mut state);
    assert!(text(&shown).contains("Ajouter la tâche"));
    assert!(text(&shown).contains("Thread "));
    let times = (0..10)
        .map(|_| draw(&app, &mut terminal, &mut state).0)
        .collect();
    let median = median(times);
    assert!(median < BUDGET, "median draw took {median:?}");
}

#[test]
fn scrolling_a_500_task_board_stays_within_a_frame() {
    let mut app = big_app();
    let Ok(mut terminal) = Terminal::new(TestBackend::new(SIZE.width, SIZE.height));
    let mut state = ScreenState::default();
    let (_, first) = draw(&app, &mut terminal, &mut state);
    let mut last = first.clone();
    let mut times = Vec::new();
    for _ in 0..50 {
        if let Some(msg) = ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Char('}'))) {
            update(&mut app, msg);
        }
        let (time, shown) = draw(&app, &mut terminal, &mut state);
        times.push(time);
        last = shown;
    }
    assert_ne!(first, last, "the cursor did not move");
    let median = median(times);
    assert!(median < BUDGET, "median draw took {median:?}");
}
