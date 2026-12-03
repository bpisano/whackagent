mod common;

use whackagent::{
    app::{App, Flow, Msg, Side, update},
    domain::Project,
    preferences::Preferences,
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
