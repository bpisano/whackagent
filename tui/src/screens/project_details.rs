use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use crate::{
    app::{App, Msg, Side},
    components::{Dialog, Shortcut, Toolbar, gap, width_of},
    domain::{PluginVersions, Project},
    theme::{ProjectHue, Tone, glyphs, spacing, styles},
};

const PATH_LABEL: &str = "Chemin";
const TASKS_LABEL: &str = "Tâches";
const VERSION_LABEL: &str = "Version";
const SYNC_LABEL: &str = "Sync";
const HUE_LABEL: &str = "Couleur";

const NO_CONFIG: &str = "pas de config whackagent";
const INSTALLED: &str = "installée";
const SYNCED: &str = "ok";
const SEPARATOR: &str = " · ";

const SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new("← →", "couleur"),
    Shortcut::new("esc", "fermer"),
];

/// Cells from the start of a label to its value.
const LABEL_WIDTH: u16 = 10;

/// The open project's details over the board: its path, tasks, version and sync, then its hue
/// to cycle with ←/→.
#[derive(Debug, Clone, Copy)]
pub struct ProjectDetails<'a> {
    app: &'a App,
}

impl<'a> ProjectDetails<'a> {
    /// The details of the open project of `app`.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on the details: ←/→ or h/l cycle the hue, esc or p close.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Left | KeyCode::Char('h') => Some(Msg::ShiftHue(Side::Left)),
            KeyCode::Right | KeyCode::Char('l') => Some(Msg::ShiftHue(Side::Right)),
            KeyCode::Esc | KeyCode::Char('p') => Some(Msg::HideProjectDetails),
            KeyCode::Char('q') => Some(Msg::Quit),
            _ => None,
        }
    }
}

impl Widget for ProjectDetails<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(project) = self.app.open_project() else {
            return;
        };
        let hue = self.app.hue(project);
        let details: Vec<Line> = [
            Some(detail(
                PATH_LABEL,
                Line::from(project.root().display().to_string()),
            )),
            Some(detail(TASKS_LABEL, Line::from(tasks(project)))),
            version(project.versions.as_ref()).map(|version| detail(VERSION_LABEL, version)),
            Some(detail(SYNC_LABEL, sync(project))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let details_height = u16::try_from(details.len()).unwrap_or(u16::MAX);
        let content_height = details_height.saturating_add(2 * spacing::SECTION_GAP + 2);
        let dialog = Dialog::area(area, content_height);
        Dialog::new(project.name())
            .with_title_style(styles::project_title(hue.color()))
            .render(dialog, buf);

        let [details_area, _, hue_area, _, keys] = Layout::vertical([
            Constraint::Length(details_height),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ])
        .areas(Dialog::inner(dialog));
        details_area
            .rows()
            .zip(details)
            .for_each(|(slot, line)| line.render(slot, buf));
        detail(HUE_LABEL, picker(hue)).render(hue_area, buf);
        Toolbar::new(&SHORTCUTS).render(keys, buf);
    }
}

/// `label` dim in its column, then `value`.
fn detail<'a>(label: &'a str, value: Line<'a>) -> Line<'a> {
    let mut line = Line::from(Span::styled(label, Tone::Dim));
    line.spans
        .push(gap(LABEL_WIDTH.saturating_sub(width_of(&line))));
    line.spans.extend(value.spans);
    line
}

/// Where its task states live: `github · bpisano/11`, `files`.
fn tasks(project: &Project) -> String {
    let backend = project.backend.name();
    project.board.as_deref().map_or_else(
        || backend.to_owned(),
        |board| format!("{backend}{SEPARATOR}{board}"),
    )
}

/// The version it is on, then the one installed when ahead: `1.1.0 · installée 1.2.0`. None
/// when neither is known.
fn version(versions: Option<&PluginVersions>) -> Option<Line<'static>> {
    let Some(versions) = versions else {
        return Some(Line::from(Span::styled(NO_CONFIG, Tone::Dim)));
    };
    let stamp = versions.stamp.clone().map(Span::raw);
    let installed = versions
        .behind()
        .map(|installed| Span::styled(format!("{INSTALLED} {installed}"), Tone::Warning));
    let separator = (stamp.is_some() && installed.is_some()).then_some(Span::raw(SEPARATOR));
    let spans: Vec<Span> = [stamp, separator, installed]
        .into_iter()
        .flatten()
        .collect();
    (!spans.is_empty()).then(|| Line::from(spans))
}

/// `ok`, or why its last sync failed.
fn sync(project: &Project) -> Line<'static> {
    project.trouble.map_or_else(
        || Line::from(Span::styled(SYNCED, Tone::Success)),
        |trouble| Line::from(Span::styled(trouble.cause(), Tone::Warning)),
    )
}

/// `‹ ● Cyan ›`: the hue between the keys that cycle it.
fn picker(hue: ProjectHue) -> Line<'static> {
    Line::from(vec![
        Span::styled(glyphs::CHEVRON_LEFT, Tone::Dim),
        gap(spacing::WORD_GAP),
        Span::styled(glyphs::SWATCH, styles::project_name(hue.color())),
        gap(spacing::WORD_GAP),
        Span::styled(hue.name(), Tone::Normal),
        gap(spacing::WORD_GAP),
        Span::styled(glyphs::CHEVRON_RIGHT, Tone::Dim),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        domain::{Backend, SyncTrouble},
    };
    use ratatui::crossterm::event::KeyModifiers;

    fn weathr() -> Project {
        let mut project = Project::new("/repo/weathr");
        project.backend = Backend::Github;
        project.board = Some("bpisano/11".to_owned());
        project.versions = Some(PluginVersions {
            stamp: Some("1.1.0".to_owned()),
            installed: Some("1.2.0".to_owned()),
        });
        project
    }

    fn press(app: &App, code: KeyCode) -> Option<Msg> {
        ProjectDetails::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn text(app: &App) -> anyhow::Result<String> {
        let backend = draw(ProjectDetails::new(app), 60, 16)?;
        Ok(backend
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect())
    }

    #[test]
    fn arrows_and_h_l_cycle_the_hue() {
        let app = App::new(vec![weathr()]);
        for (code, side) in [
            (KeyCode::Right, Side::Right),
            (KeyCode::Char('l'), Side::Right),
            (KeyCode::Left, Side::Left),
            (KeyCode::Char('h'), Side::Left),
        ] {
            assert_eq!(press(&app, code), Some(Msg::ShiftHue(side)));
        }
    }

    #[test]
    fn escape_closes() {
        let app = App::new(vec![weathr()]);
        assert_eq!(press(&app, KeyCode::Esc), Some(Msg::HideProjectDetails));
    }

    #[test]
    fn shows_every_detail_and_the_hue_titled_in_it() -> anyhow::Result<()> {
        let app = App::new(vec![weathr()]);
        let backend = draw(ProjectDetails::new(&app), 60, 16)?;
        insta::assert_snapshot!(backend);
        let hue = app.hue(&app.projects()[0]).color();
        let title = Dialog::area(backend.buffer().area, 0);
        assert!(styled(
            &backend.buffer()[(title.x + 2, title.y + 1)],
            styles::project_title(hue)
        ));
        Ok(())
    }

    #[test]
    fn the_title_takes_the_hue_picked() -> anyhow::Result<()> {
        let mut app = App::new(vec![weathr()]);
        crate::app::update(&mut app, Msg::ShiftHue(Side::Right));
        let hue = app.hue(&app.projects()[0]);
        let backend = draw(ProjectDetails::new(&app), 60, 16)?;
        let title = Dialog::area(backend.buffer().area, 0);
        assert!(styled(
            &backend.buffer()[(title.x + 2, title.y + 1)],
            styles::project_title(hue.color())
        ));
        assert!(text(&app)?.contains(hue.name()));
        Ok(())
    }

    #[test]
    fn an_up_to_date_project_shows_its_version_alone() -> anyhow::Result<()> {
        let mut project = weathr();
        project.versions = Some(PluginVersions {
            stamp: Some("1.2.0".to_owned()),
            installed: Some("1.2.0".to_owned()),
        });
        let text = text(&App::new(vec![project]))?;
        assert!(text.contains("Version   1.2.0 "));
        assert!(!text.contains(INSTALLED));
        Ok(())
    }

    #[test]
    fn a_files_project_without_config_says_so() -> anyhow::Result<()> {
        let text = text(&App::new(vec![Project::new("/repo/notes")]))?;
        assert!(text.contains("Tâches    files "));
        assert!(text.contains(NO_CONFIG));
        Ok(())
    }

    #[test]
    fn a_failed_sync_shows_its_cause() -> anyhow::Result<()> {
        let mut project = weathr();
        project.trouble = Some(SyncTrouble::Offline);
        let text = text(&App::new(vec![project]))?;
        assert!(text.contains("Sync      hors ligne"));
        Ok(())
    }
}
