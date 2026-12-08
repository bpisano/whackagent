mod common;

use std::time::{Duration, UNIX_EPOCH};

use ratatui::layout::Size;
use whackagent::{
    actions::Action,
    app::{App, Focus, Msg, SyncProgress, update},
    domain::{
        AutopilotProgress, NextStep, Project, Session, SessionId, SessionStatus, SyncTrouble, Task,
        TaskId, TaskKey, TaskState, TitleSource,
    },
    render,
};

const TERMINAL: Size = Size::new(120, 30);
const NARROW: Size = Size::new(100, 12);

#[test]
fn empty_board_shows_the_nav_bar_and_toolbar() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&App::new(Vec::new()), TERMINAL)?);
    Ok(())
}

#[test]
fn empty_project_opens_its_tab() -> anyhow::Result<()> {
    let app = App::new(vec![Project::new("weathr"), Project::new("whackagent")]);
    insta::assert_snapshot!(render::to_text(&app, TERMINAL)?);
    Ok(())
}

#[test]
fn help_shows_the_legend_over_the_board() -> anyhow::Result<()> {
    let mut app = App::new(Vec::new());
    update(&mut app, Msg::ShowHelp);
    insta::assert_snapshot!(render::to_text(&app, TERMINAL)?);
    Ok(())
}

fn weathr_with_tasks() -> Project {
    let mut project = Project::new("/Users/me/Dev/weathr");
    project.tasks = vec![
        Task::new(
            TaskKey::Number(TaskId(12)),
            "Add Apple login",
            TaskState::ToTest,
        ),
        Task::new(
            TaskKey::Number(TaskId(13)),
            "Show the forecast",
            TaskState::Todo,
        ),
    ];
    project
}

/// Weathr with a draft, a task to do and two to test, ⇥ run on the tasks in `launched`.
fn weathr_launched(launched: &[TaskState]) -> anyhow::Result<App> {
    let mut project = Project::new("/Users/me/Dev/weathr");
    project.tasks = [
        (11, "Add dark mode", TaskState::Draft),
        (12, "Add Apple login", TaskState::ToTest),
        (13, "Show the forecast", TaskState::Todo),
        (14, "Add widgets", TaskState::ToTest),
    ]
    .into_iter()
    .map(|(number, title, state)| Task::new(TaskKey::Number(TaskId(number)), title, state))
    .collect();
    let step = NextStep::of(
        project
            .tasks
            .iter()
            .filter(|task| launched.contains(&task.state)),
        project.backend,
    )
    .ok_or_else(|| anyhow::anyhow!("no next step"))?;
    let mut app = App::new(vec![project]);
    update(&mut app, Msg::Progress(None));
    update(&mut app, Msg::Act(Action::Next(step)));
    Ok(app)
}

const LAUNCHED: Size = Size::new(100, 16);

#[test]
fn a_launched_task_to_do_spins_among_the_coded() -> anyhow::Result<()> {
    let app = weathr_launched(&[TaskState::Todo])?;
    insta::assert_snapshot!(render::to_text(&app, LAUNCHED)?);
    Ok(())
}

#[test]
fn a_launched_draft_spins_among_the_grilled() -> anyhow::Result<()> {
    let app = weathr_launched(&[TaskState::Draft])?;
    insta::assert_snapshot!(render::to_text(&app, LAUNCHED)?);
    Ok(())
}

#[test]
fn launched_tasks_to_test_spin_in_place() -> anyhow::Result<()> {
    let app = weathr_launched(&[TaskState::ToTest])?;
    insta::assert_snapshot!(render::to_text(&app, LAUNCHED)?);
    Ok(())
}

#[test]
fn loading_board_waits_for_the_first_projects() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&App::loading(), TERMINAL)?);
    Ok(())
}

#[test]
fn unreachable_project_offers_a_retry() -> anyhow::Result<()> {
    let mut project = Project::new("/Users/me/Dev/weathr");
    project.trouble = Some(SyncTrouble::Offline);
    insta::assert_snapshot!(render::to_text(&App::new(vec![project]), TERMINAL)?);
    Ok(())
}

#[test]
fn a_project_without_plugin_says_to_reinstall() -> anyhow::Result<()> {
    let mut project = Project::new("/Users/me/Dev/weathr");
    project.trouble = Some(SyncTrouble::PluginMissing);
    insta::assert_snapshot!(render::to_text(&App::new(vec![project]), TERMINAL)?);
    Ok(())
}

#[test]
fn stale_project_keeps_its_tasks_with_a_notice() -> anyhow::Result<()> {
    let mut project = weathr_with_tasks();
    project.trouble = Some(SyncTrouble::GhLoggedOut);
    let mut app = App::new(vec![project]);
    update(
        &mut app,
        Msg::Progress(Some(SyncProgress { done: 1, total: 3 })),
    );
    insta::assert_snapshot!(render::to_text(&app, TERMINAL)?);
    Ok(())
}

#[test]
fn proto_board_at_150_columns() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&common::proto_app(), Size::new(150, 40))?);
    Ok(())
}

#[test]
fn proto_board_at_120_columns() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&common::proto_app(), Size::new(120, 30))?);
    Ok(())
}

#[test]
fn proto_board_at_80_columns() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&common::proto_app(), Size::new(80, 24))?);
    Ok(())
}

fn session(id: &str, title: &str, status: SessionStatus, project: &str) -> Session {
    Session {
        id: SessionId(id.to_owned()),
        title: title.to_owned(),
        title_source: TitleSource::Conversation,
        status,
        pid: 1,
        project: project.into(),
        cwd: project.into(),
        autopilot: None,
        parent: None,
        last_active: None,
        job: None,
    }
}

fn projects_with_agents() -> Vec<Project> {
    let mut weathr = weathr_with_tasks();
    weathr.sessions = vec![
        Session {
            autopilot: Some(AutopilotProgress {
                done: 1,
                total: 3,
                since: UNIX_EPOCH,
            }),
            ..session(
                "w1",
                "autopilot 1.9",
                SessionStatus::Running,
                "/Users/me/Dev/weathr",
            )
        },
        session(
            "w2",
            "Ajouter le mode sombre",
            SessionStatus::Question,
            "/Users/me/Dev/weathr",
        ),
    ];
    let mut vue = Project::new("/Users/me/Dev/Vue");
    vue.sessions = vec![session(
        "v1",
        "Lire les vidéos HDR",
        SessionStatus::Blocked,
        "/Users/me/Dev/Vue",
    )];
    vec![weathr, vue]
}

#[test]
fn wide_screen_shows_every_agent_beside_the_board() -> anyhow::Result<()> {
    let mut app = App::new(projects_with_agents());
    update(&mut app, Msg::Resize(TERMINAL.width));
    update(&mut app, Msg::Focus(Focus::Sessions));
    insta::assert_snapshot!(render::to_text(&app, TERMINAL)?);
    Ok(())
}

#[test]
fn narrow_screen_hides_the_agents() -> anyhow::Result<()> {
    let app = App::new(projects_with_agents());
    insta::assert_snapshot!(render::to_text(&app, NARROW)?);
    Ok(())
}

fn done(number: u32, title: &str, sprint: Option<&str>, day: u64) -> Task {
    Task {
        sprint: sprint.map(str::to_owned),
        done_at: Some(UNIX_EPOCH + Duration::from_secs(day * 86_400)),
        ..Task::new(TaskKey::Number(TaskId(number)), title, TaskState::Done)
    }
}

#[test]
fn unfolded_done_tasks_go_by_sprint() -> anyhow::Result<()> {
    let mut project = Project::new("/Users/me/Dev/whackagent");
    project.tasks = vec![
        Task {
            sprint: Some("TUI".to_owned()),
            ..Task::new(
                TaskKey::Number(TaskId(13)),
                "Add multi-select actions",
                TaskState::ToTest,
            )
        },
        done(6, "Change conventions to traits", Some("Conventions"), 1),
        done(7, "Add rust language conventions", Some("Conventions"), 2),
        done(8, "Add ui trait conventions", Some("Conventions"), 3),
        done(4, "Fix the hook path", None, 4),
    ];
    let mut app = App::new(vec![project]);
    update(&mut app, Msg::ToggleDone);
    insta::assert_snapshot!(render::to_text(&app, Size::new(80, 24))?);
    Ok(())
}
