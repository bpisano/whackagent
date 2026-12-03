use ratatui::layout::Size;
use whackagent::{
    app::{App, Msg, update},
    domain::Project,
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
