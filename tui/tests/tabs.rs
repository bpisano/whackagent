mod common;

use whackagent::{
    app::{App, Flow, Msg, Side, update},
    domain::Project,
    preferences::Preferences,
    theme::ProjectHue,
};

#[test]
fn a_moved_tab_keeps_its_slot_after_a_relaunch() -> anyhow::Result<()> {
    let home = tempfile::tempdir()?;
    let preferences = Preferences::in_home(home.path());
    let mut app = common::proto_app();
    assert_eq!(update(&mut app, Msg::MoveTab(Side::Right)), Flow::SaveTabs);
    preferences.save(&app.tabs())?;

    let mut relaunched = App::loading().with_tabs(preferences.load()?.unwrap_or_default());
    update(&mut relaunched, Msg::Projects(common::projects()));

    let names: Vec<&str> = relaunched.projects().iter().map(Project::name).collect();
    assert_eq!(
        names,
        [
            "Courriel",
            "french-map",
            "MacSnow",
            "Vue",
            "RPN-Calculator",
            "whackagent",
            "weathr"
        ]
    );
    assert_eq!(relaunched.open_project().map(Project::name), Some("weathr"));
    Ok(())
}

#[test]
fn a_picked_hue_stays_after_a_relaunch_and_others_keep_their_name_hue() -> anyhow::Result<()> {
    let home = tempfile::tempdir()?;
    let preferences = Preferences::in_home(home.path());
    let mut app = common::proto_app();
    let open = app.open_project().cloned();
    let picked = open.as_ref().map(|project| app.hue(project).shifted(1));
    assert_eq!(update(&mut app, Msg::ShiftHue(Side::Right)), Flow::SaveTabs);
    preferences.save(&app.tabs())?;

    let mut relaunched = App::loading().with_tabs(preferences.load()?.unwrap_or_default());
    update(&mut relaunched, Msg::Projects(common::projects()));

    assert_eq!(open.as_ref().map(|project| relaunched.hue(project)), picked);
    for project in relaunched.projects() {
        if Some(project.root()) != open.as_ref().map(Project::root) {
            assert_eq!(
                relaunched.hue(project),
                ProjectHue::for_name(project.name())
            );
        }
    }
    Ok(())
}
