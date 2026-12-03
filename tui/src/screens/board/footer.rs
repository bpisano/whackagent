use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use crate::{
    app::{App, Msg, Purpose},
    components::{Badge, Edit, Shortcut, TextField, Toolbar},
    theme::{Tone, glyphs},
};

/// What a shortcut needs to be offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    Nothing,
    Board,
}

const GRILL: (Shortcut, Needs) = (Shortcut::new("g", "griller"), Needs::Nothing);
const AUTOPILOT: (Shortcut, Needs) = (Shortcut::new("a", "autopilot"), Needs::Nothing);
const SPRINT: (Shortcut, Needs) = (Shortcut::new("s", "sprint"), Needs::Board);
const CLOSE: (Shortcut, Needs) = (Shortcut::new("c", "close"), Needs::Nothing);
const CANCEL: (Shortcut, Needs) = (Shortcut::new("x", "annuler"), Needs::Board);
const SHORTCUTS: [(Shortcut, Needs); 10] = [
    (Shortcut::new(glyphs::ENTER, "conversation"), Needs::Nothing),
    (Shortcut::new("n", "idée"), Needs::Nothing),
    GRILL,
    AUTOPILOT,
    SPRINT,
    CLOSE,
    CANCEL,
    (Shortcut::new("espace", "sélection"), Needs::Nothing),
    (Shortcut::new("{ }", "section"), Needs::Nothing),
    (Shortcut::new("1-9 [ ]", "projets"), Needs::Nothing),
];
const HELP: Shortcut = Shortcut::new("?", "aide");
const SELECTION_SHORTCUTS: [(Shortcut, Needs); 6] = [
    SPRINT,
    AUTOPILOT,
    GRILL,
    CLOSE,
    CANCEL,
    (Shortcut::new("esc", "vider"), Needs::Nothing),
];
const FIELD_SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new("esc", "annuler"),
    Shortcut::new(glyphs::ENTER, "valider"),
];
const COMPLETE: Shortcut = Shortcut::new(glyphs::TAB, "compléter");

/// Bottom of the board: the open text field over its keys, else the toolbar, after how many
/// tasks are picked.
pub(super) struct Footer<'a> {
    app: &'a App,
}

impl<'a> Footer<'a> {
    pub(super) const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for while a text field is open: every key goes to it.
    pub(super) fn on_field_key(key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Esc => Some(Msg::CloseField),
            KeyCode::Enter => Some(Msg::SubmitField),
            KeyCode::Tab => Some(Msg::CompleteField),
            _ => Edit::from_key(key).map(Msg::EditField),
        }
    }

    /// Lines it takes: the field and its keys, else the toolbar.
    pub(super) fn height(&self) -> u16 {
        if self.app.field().is_some() { 2 } else { 1 }
    }

    fn shortcuts(&self) -> Vec<Shortcut<'static>> {
        let has_board = self
            .app
            .open_project()
            .is_some_and(|project| project.backend.has_board());
        let shortcuts: &[(Shortcut, Needs)] = if self.app.selection().is_some() {
            &SELECTION_SHORTCUTS
        } else {
            &SHORTCUTS
        };
        shortcuts
            .iter()
            .filter(|(_, needs)| has_board || *needs == Needs::Nothing)
            .map(|&(shortcut, _)| shortcut)
            .collect()
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(field) = self.app.field() else {
            let shortcuts = self.shortcuts();
            let picked = self
                .app
                .selection()
                .map(|selection| picked(selection.len()));
            let toolbar = Toolbar::new(&shortcuts).with_pinned(HELP);
            let toolbar = match &picked {
                Some(picked) => toolbar.with_status(Badge::new(picked, Tone::Mark)),
                None => toolbar,
            };
            toolbar.render(area, buf);
            return;
        };
        let [field_area, keys] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        let typed = field.input().value().chars().count();
        let rest: Option<String> = self
            .app
            .completion()
            .map(|sprint| sprint.chars().skip(typed).collect());
        let mut text_field = TextField::new(label(field.purpose()), field.input());
        if let Some(rest) = &rest {
            text_field = text_field.with_completion(rest, COMPLETE);
        }
        text_field.render(field_area, buf);
        Toolbar::new(&FIELD_SHORTCUTS).render(keys, buf);
    }
}

const fn label(purpose: &Purpose) -> &'static str {
    match purpose {
        Purpose::Sprint(_) => "Sprint",
        Purpose::Cancel(_) => "Raison",
        Purpose::Idea => "Idée",
    }
}

/// `1 sélectionnée`, `3 sélectionnées`.
fn picked(count: usize) -> String {
    let plural = if count > 1 { "s" } else { "" };
    format!("{count} sélectionnée{plural}")
}
