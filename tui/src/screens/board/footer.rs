use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::Span,
    widgets::Widget,
};

use crate::{
    app::{App, Msg, Purpose, UpdateProgress},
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
const RELEASE: Shortcut = Shortcut::new("R", "libérer");
const OPEN: Shortcut = Shortcut::new(glyphs::ENTER, "conversation");
const UPDATE: Shortcut = Shortcut::new(glyphs::ENTER, "mettre à jour");
const REPLY: Shortcut = Shortcut::new(glyphs::ENTER, "répondre");
const SHORTCUTS: [(Shortcut, Needs); 10] = [
    (OPEN, Needs::Nothing),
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
    releasable: bool,
    on_update: bool,
}

impl<'a> Footer<'a> {
    /// The footer of `app`, offering `R` when the cursor's lock is `releasable`.
    pub(super) const fn new(app: &'a App, releasable: bool) -> Self {
        Self {
            app,
            releasable,
            on_update: false,
        }
    }

    /// The same footer, ↵ updating whackagent when `on_update`: the cursor is on its row. No ↵
    /// while that update runs, ↵ replying while it asks.
    pub(super) const fn on_update(self, on_update: bool) -> Self {
        Self { on_update, ..self }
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
        let mut offered: Vec<Shortcut<'static>> = shortcuts
            .iter()
            .filter(|(_, needs)| has_board || *needs == Needs::Nothing)
            .filter_map(|&(shortcut, _)| {
                if self.on_update && shortcut == OPEN {
                    match self.app.update_progress() {
                        None => Some(UPDATE),
                        Some(UpdateProgress::Running) => None,
                        Some(UpdateProgress::Asking(_)) => Some(REPLY),
                    }
                } else {
                    Some(shortcut)
                }
            })
            .collect();
        if self.releasable {
            let after_cancel = offered
                .iter()
                .position(|&shortcut| shortcut == CANCEL.0)
                .map_or(offered.len(), |cancel| cancel + 1);
            offered.insert(after_cancel, RELEASE);
        }
        offered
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
        Toolbar::new(&FIELD_SHORTCUTS).render(keys, buf);
        if field.purpose().is_confirm() {
            Span::styled(label(field.purpose()), Tone::Strong).render(field_area, buf);
            return;
        }
        let typed = field.input().value().chars().count();
        let rest: Option<String> = self
            .app
            .completion()
            .map(|sprint| sprint.chars().skip(typed).collect());
        let label = label(field.purpose());
        let mut text_field = TextField::new(&label, field.input());
        if let Some(rest) = &rest {
            text_field = text_field.with_completion(rest, COMPLETE);
        }
        text_field.render(field_area, buf);
    }
}

/// What the field asks: `Sprint`, `Libérer #12 ?`.
fn label(purpose: &Purpose) -> Cow<'static, str> {
    match purpose {
        Purpose::Sprint(_) => Cow::Borrowed("Sprint"),
        Purpose::Cancel(_) => Cow::Borrowed("Raison"),
        Purpose::Idea => Cow::Borrowed("Idée"),
        Purpose::Release { task, .. } => Cow::Owned(format!("Libérer {task} ?")),
    }
}

/// `1 sélectionnée`, `3 sélectionnées`.
fn picked(count: usize) -> String {
    let plural = if count > 1 { "s" } else { "" };
    format!("{count} sélectionnée{plural}")
}
