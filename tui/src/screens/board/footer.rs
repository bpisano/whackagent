use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::{Line, Text},
    widgets::Widget,
};

use crate::{
    app::{App, BoardRow, Field, Focus, Msg, PanelRow, Purpose, JobProgress},
    components::{Badge, Edit, Shortcut, TextField, Toolbar},
    domain::{NextStep, Selection},
    screens::prompt::Prompt,
    theme::{Tone, glyphs},
};

/// A place in the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// Always offered.
    Key(Shortcut<'static>),
    /// ⇥ with what it runs on the target, offered only when it runs something.
    Next,
    /// [`PLAN`], offered only while the cursor's task has a plan.
    Plan,
}

/// `s`: files the targets under a sprint.
pub(in crate::screens) const SPRINT: Shortcut = Shortcut::new("s", "sprint");
/// `x`: cancels the targets.
pub(in crate::screens) const CANCEL: Shortcut = Shortcut::new("x", "annuler");
/// `x` on a workspace of the inbox: hides the picked ones, else the cursor's. Takes the place
/// of [`CANCEL`] there.
pub(in crate::screens) const HIDE: Shortcut = Shortcut::new("x", "archiver");
/// `R`: releases the cursor's lock.
pub(in crate::screens) const RELEASE: Shortcut = Shortcut::new("R", "libérer");
/// ↵: opens the cursor's conversation.
pub(in crate::screens) const OPEN: Shortcut = Shortcut::new(glyphs::ENTER, "conversation");
/// `n`: starts a conversation on the open project.
pub(in crate::screens) const NEW_CONVERSATION: Shortcut = Shortcut::new("n", "nouvelle demande");
/// `p`: shows the open project's details and hue. Not offered on the inbox.
pub(in crate::screens) const PROJECT: Shortcut = Shortcut::new("p", "projet");
/// `+`: opens the view adding a project. Not offered on the inbox.
pub(in crate::screens) const ADD_PROJECT: Shortcut = Shortcut::new("+", "ajouter un projet");
/// `o`: shows the done steps of the cursor's plan, or hides them.
pub(in crate::screens) const PLAN: Shortcut = Shortcut::new("o", "plan");
/// `espace`: picks the cursor's task, or puts it back.
pub(in crate::screens) const PICK: Shortcut = Shortcut::new("espace", "sélectionner");
/// `esc`: empties the selection.
pub(in crate::screens) const CLEAR_SELECTION: Shortcut = Shortcut::new("esc", "vider");
const UPDATE: Shortcut = Shortcut::new(glyphs::ENTER, "mettre à jour");
const SET_UP: Shortcut = Shortcut::new(glyphs::ENTER, "configurer");
const REPLY: Shortcut = Shortcut::new(glyphs::ENTER, "répondre");
const SHORTCUTS: [Slot; 8] = [
    Slot::Key(OPEN),
    Slot::Next,
    Slot::Plan,
    Slot::Key(NEW_CONVERSATION),
    Slot::Key(SPRINT),
    Slot::Key(CANCEL),
    Slot::Key(ADD_PROJECT),
    Slot::Key(PROJECT),
];
/// While the project tabs have the keys.
const TABS_SHORTCUTS: [Shortcut; 4] = [
    Shortcut::new("← →", "projet"),
    Shortcut::new("x", "retirer"),
    ADD_PROJECT,
    Shortcut::new("u", "annuler"),
];
const HELP: Shortcut = Shortcut::new("?", "aide");
const SELECTION_SHORTCUTS: [Slot; 4] = [
    Slot::Next,
    Slot::Key(SPRINT),
    Slot::Key(CANCEL),
    Slot::Key(CLEAR_SELECTION),
];
const FIELD_SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new("esc", "annuler"),
    Shortcut::new(glyphs::ENTER, "valider"),
];
const MERGE_SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new(glyphs::ENTER, "merger"),
    Shortcut::new("esc", "annuler"),
];
/// `↵` and `esc` while typing a search's query.
pub(in crate::screens) const SEARCH_SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new(glyphs::ENTER, "parcourir"),
    Shortcut::new("esc", "effacer"),
];
/// `n` and `b` while walking a search's matches.
pub(in crate::screens) const BROWSE_SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new("n", "suivant"),
    Shortcut::new("b", "précédent"),
];
/// `esc` while walking a search's matches: back to typing its query.
pub(in crate::screens) const TYPE_AGAIN: Shortcut = Shortcut::new("esc", "search");
const COMPLETE: Shortcut = Shortcut::new(glyphs::TAB, "compléter");

/// Bottom of the board: the open text field over its keys, else the hint bar, after why the
/// last action failed, else how many tasks are picked, under the toolbar while something waits on
/// the user.
pub(super) struct Footer<'a> {
    app: &'a App,
    releasable: bool,
    board_row: Option<BoardRow>,
    inbox_row: Option<PanelRow>,
    next: Option<&'a NextStep>,
    planned: bool,
    prompt: Option<Prompt<'a>>,
}

impl<'a> Footer<'a> {
    /// The footer of `app`, offering `R` when the cursor's lock is `releasable`.
    pub(super) const fn new(app: &'a App, releasable: bool) -> Self {
        Self {
            app,
            releasable,
            board_row: None,
            inbox_row: None,
            next: None,
            planned: false,
            prompt: None,
        }
    }

    /// The same footer, `prompt` in the toolbar over the hint bar.
    pub(super) fn with_prompt(self, prompt: Option<Prompt<'a>>) -> Self {
        Self { prompt, ..self }
    }

    /// The same footer, the board's cursor on `row`: ↵ sets whackagent up or updates it on their
    /// rows. Once asked, ↵ replies while it asks; until then it opens the setup, never the
    /// update.
    pub(super) fn on_board(self, row: Option<BoardRow>) -> Self {
        Self {
            board_row: row,
            ..self
        }
    }

    /// The same footer, the inbox's cursor on `row`.
    pub(super) fn on_inbox(self, row: Option<PanelRow>) -> Self {
        Self {
            inbox_row: row,
            ..self
        }
    }

    /// The same footer, offering ⇥ to run `next`.
    pub(super) fn with_next(self, next: Option<&'a NextStep>) -> Self {
        Self { next, ..self }
    }

    /// The same footer, offering `o` while `planned`: the cursor's task has a plan.
    pub(super) fn with_plan(self, planned: bool) -> Self {
        Self { planned, ..self }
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

    /// Lines it takes: the field, or every line of its confirm, and its keys, else the hint
    /// bar, under the toolbar while it shows.
    pub(super) fn height(&self) -> u16 {
        self.field().map_or_else(
            || if self.prompt.is_some() { 2 } else { 1 },
            |field| u16::try_from(prompt(field.purpose()).len() + 1).unwrap_or(u16::MAX),
        )
    }

    /// The open field, none for the merge confirm: the toolbar shows it.
    fn field(&self) -> Option<&'a Field> {
        self.app
            .field()
            .filter(|field| !matches!(field.purpose(), Purpose::Next(_)))
    }

    /// How many workspaces or tasks are picked while the inbox has the keys, else how many
    /// tasks of the open project, none when nothing is.
    fn picked_count(&self) -> Option<usize> {
        let workspaces = self.app.picked_workspaces().len();
        let tasks = self.app.picked_tasks();
        if self.on_panel() && workspaces > 0 {
            Some(workspaces)
        } else if self.on_panel() && tasks > 0 {
            Some(tasks)
        } else {
            self.app.selection().map(Selection::len)
        }
    }

    fn on_panel(&self) -> bool {
        self.app.focus() == Focus::Sessions
    }

    /// Whether the keys act on workspaces: those picked, else the inbox's under the cursor.
    fn on_workspaces(&self) -> bool {
        self.on_panel()
            && (!self.app.picked_workspaces().is_empty()
                || self.app.picked_tasks() == 0
                    && matches!(self.inbox_row, Some(PanelRow::Workspace(_))))
    }

    /// What ↵ does on the row under the cursor, none while it does nothing.
    fn enter(&self) -> Option<Shortcut<'static>> {
        let (offer, running) = match self.board_row {
            Some(BoardRow::Setup) => (SET_UP, Some(OPEN)),
            Some(BoardRow::Update) => (UPDATE, None),
            _ => return Some(OPEN),
        };
        match self.app.offer_progress() {
            None => Some(offer),
            Some(JobProgress::Running) => running,
            Some(JobProgress::Asking(_)) => Some(REPLY),
        }
    }

    fn shortcuts<'b>(&self, next: Option<&'b str>) -> Vec<Shortcut<'b>> {
        let on_panel = self.on_panel();
        let on_workspaces = self.on_workspaces();
        let slots: &[Slot] = if self.picked_count().is_some() {
            &SELECTION_SHORTCUTS
        } else {
            &SHORTCUTS
        };
        let mut offered: Vec<Shortcut<'b>> = slots
            .iter()
            .filter_map(|&slot| match slot {
                Slot::Next => next.map(|label| Shortcut::new(glyphs::TAB, label)),
                Slot::Plan => self.planned.then_some(PLAN),
                Slot::Key(CANCEL) if on_workspaces => Some(HIDE),
                Slot::Key(SPRINT) if on_workspaces => None,
                Slot::Key(PROJECT | ADD_PROJECT) if on_panel => None,
                Slot::Key(OPEN) => self.enter(),
                Slot::Key(shortcut) => Some(shortcut),
            })
            .collect();
        if self.app.focus() == Focus::Projects {
            offered = TABS_SHORTCUTS.to_vec();
        } else if self.app.open_project().is_none() && !on_panel {
            offered = vec![ADD_PROJECT];
        } else if self.releasable {
            let after_cancel = offered
                .iter()
                .position(|&shortcut| shortcut == CANCEL)
                .map_or(offered.len(), |cancel| cancel + 1);
            offered.insert(after_cancel, RELEASE);
        }
        if let Some(Prompt::Search { .. }) = self.prompt {
            // `n` walks the matches then, and `esc` goes back to the query.
            offered.retain(|&shortcut| shortcut != NEW_CONVERSATION && shortcut != CLEAR_SELECTION);
            offered.splice(0..0, BROWSE_SHORTCUTS);
            offered.push(TYPE_AGAIN);
        }
        offered
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(field) = self.field() else {
            let [bar, area] = Prompt::split(self.prompt.as_ref(), area);
            if let Some(prompt) = &self.prompt {
                prompt.render(bar, buf);
            }
            match &self.prompt {
                Some(Prompt::Merge { .. }) => {
                    Toolbar::new(&MERGE_SHORTCUTS).render(area, buf);
                    return;
                }
                Some(Prompt::Search { search, .. }) if !search.is_browsing() => {
                    Toolbar::new(&SEARCH_SHORTCUTS).render(area, buf);
                    return;
                }
                _ => {}
            }
            let next = self.next.map(next_label);
            let shortcuts = self.shortcuts(next.as_deref());
            let picked = self.picked_count().map(picked);
            let toolbar = Toolbar::new(&shortcuts).with_pinned(HELP);
            let toolbar = match (self.app.notice(), &picked) {
                (Some(notice), _) => toolbar.with_status(Badge::new(notice, Tone::Danger)),
                (None, Some(picked)) => toolbar.with_status(Badge::new(picked, Tone::Mark)),
                (None, None) => toolbar,
            };
            toolbar.render(area, buf);
            return;
        };
        let [field_area, keys] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
        Toolbar::new(&FIELD_SHORTCUTS).render(keys, buf);
        let mut prompt = prompt(field.purpose());
        if field.purpose().is_confirm() {
            Text::from_iter(
                prompt
                    .into_iter()
                    .map(|line| Line::styled(line, Tone::Strong)),
            )
            .render(field_area, buf);
            return;
        }
        let typed = field.input().value().chars().count();
        let rest: Option<String> = self
            .app
            .completion()
            .map(|sprint| sprint.chars().skip(typed).collect());
        let label = prompt.swap_remove(0);
        let mut text_field = TextField::new(&label, field.input());
        if let Some(rest) = &rest {
            text_field = text_field.with_completion(rest, COMPLETE);
        }
        text_field.render(field_area, buf);
    }
}

/// What the field asks, one line for each: `Sprint`, `Libérer #12 ?`. The merge confirm asks
/// in the toolbar.
fn prompt(purpose: &Purpose) -> Vec<Cow<'static, str>> {
    match purpose {
        Purpose::Sprint(_) => vec![Cow::Borrowed("Sprint")],
        Purpose::Release { task, .. } => vec![Cow::Owned(format!("Libérer {task} ?"))],
        Purpose::Next(_) => Vec::new(),
    }
}

/// What ⇥ offers: `coder`, `suivant · 3` for a mix.
pub(in crate::screens) fn next_label(step: &NextStep) -> Cow<'static, str> {
    step.label().map_or_else(
        || Cow::Owned(format!("suivant · {}", step.task_count())),
        Cow::Borrowed,
    )
}

/// `1 sélectionnée`, `3 sélectionnées`.
fn picked(count: usize) -> String {
    let plural = if count > 1 { "s" } else { "" };
    format!("{count} sélectionnée{plural}")
}
