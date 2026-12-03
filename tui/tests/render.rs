mod common;

use ratatui::layout::Size;
use whackagent::{
    app::{App, Msg, SyncProgress, update},
    domain::{Project, Task, TaskId, TaskKey, TaskState},
    render,
};

const TERMINAL: Size = Size::new(120, 30);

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

#[test]
fn loading_board_waits_for_the_first_projects() -> anyhow::Result<()> {
    insta::assert_snapshot!(render::to_text(&App::loading(), TERMINAL)?);
    Ok(())
}

#[test]
fn unreachable_project_offers_a_retry() -> anyhow::Result<()> {
    let mut project = Project::new("/Users/me/Dev/weathr");
    project.stale = true;
    insta::assert_snapshot!(render::to_text(&App::new(vec![project]), TERMINAL)?);
    Ok(())
}

#[test]
fn stale_project_keeps_its_tasks_with_a_notice() -> anyhow::Result<()> {
    let mut project = weathr_with_tasks();
    project.stale = true;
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
