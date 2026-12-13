use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::{Line, Text},
    widgets::Widget,
};

use crate::{
    app::{App, Focus, Msg, Purpose, UpdateProgress},
    components::{Badge, Edit, Shortcut, TextField, Toolbar},
    domain::{NextStep, Selection},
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
/// `x` while the inbox has the keys: hides the picked sessions, else the cursor's.
/// Takes the place of [`CANCEL`] there.
pub(in crate::screens) const HIDE: Shortcut = Shortcut::new("x", "archiver");
/// `R`: releases the cursor's lock.
pub(in crate::screens) const RELEASE: Shortcut = Shortcut::new("R", "libérer");
/// ↵: opens the cursor's conversation.
pub(in crate::screens) const OPEN: Shortcut = Shortcut::new(glyphs::ENTER, "conversation");
/// `n`: starts a conversation on the open project.
pub(in crate::screens) const NEW_CONVERSATION: Shortcut = Shortcut::new("n", "nouvelle demande");
/// `p`: shows the open project's details and hue. Not offered on the inbox.
pub(in crate::screens) const PROJECT: Shortcut = Shortcut::new("p", "projet");
/// `o`: shows the done steps of the cursor's plan, or hides them.
pub(in crate::screens) const PLAN: Shortcut = Shortcut::new("o", "plan");
/// `espace`: picks the cursor's task, or puts it back.
pub(in crate::screens) const PICK: Shortcut = Shortcut::new("espace", "sélectionner");
/// `esc`: empties the selection.
pub(in crate::screens) const CLEAR_SELECTION: Shortcut = Shortcut::new("esc", "vider");
const UPDATE: Shortcut = Shortcut::new(glyphs::ENTER, "mettre à jour");
const REPLY: Shortcut = Shortcut::new(glyphs::ENTER, "répondre");
const SHORTCUTS: [Slot; 7] = [
    Slot::Key(OPEN),
    Slot::Next,
    Slot::Plan,
    Slot::Key(NEW_CONVERSATION),
    Slot::Key(SPRINT),
    Slot::Key(CANCEL),
    Slot::Key(PROJECT),
];
const HELP: Shortcut = Shortcut::new("?", "aide");
const SELECTION_SHORTCUTS: [Slot; 4] = [
    Slot::Next,
    Slot::Key(SPRINT),
    Slot::Key(CANCEL),
    Slot::Key(CLEAR_SELECTION),
];
/// On a task row of the inbox: its thread's keys.
const INBOX_TASK_SHORTCUTS: [Slot; 3] = [Slot::Key(OPEN), Slot::Next, Slot::Key(PICK)];
const INBOX_SELECTION_SHORTCUTS: [Slot; 3] =
    [Slot::Next, Slot::Key(PICK), Slot::Key(CLEAR_SELECTION)];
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
    under: Under,
    next: Option<&'a NextStep>,
    picks: Option<&'a Selection>,
    planned: bool,
}

/// What the cursor stands on, when it changes the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Under {
    Other,
    /// The offer to update whackagent.
    Update,
    /// A task of a thread in the inbox.
    InboxTask,
}

impl<'a> Footer<'a> {
    /// The footer of `app`, offering `R` when the cursor's lock is `releasable`.
    pub(super) fn new(app: &'a App, releasable: bool) -> Self {
        Self {
            app,
            releasable,
            under: Under::Other,
            next: None,
            picks: app.selection(),
            planned: false,
        }
    }

    /// The same footer, ↵ updating whackagent when `on_update`: the cursor is on its row. No ↵
    /// while that update runs, ↵ replying while it asks.
    pub(super) const fn on_update(self, on_update: bool) -> Self {
        if on_update {
            Self {
                under: Under::Update,
                ..self
            }
        } else {
            self
        }
    }

    /// The same footer, offering the keys of a task row of the inbox when `on_task`.
    pub(super) const fn on_inbox_task(self, on_task: bool) -> Self {
        if on_task {
            Self {
                under: Under::InboxTask,
                ..self
            }
        } else {
            self
        }
    }

    /// The same footer, counting the tasks of `picks` instead of the open project's.
    pub(super) const fn with_picks(self, picks: Option<&'a Selection>) -> Self {
        Self { picks, ..self }
    }

    /// The same footer, offering ⇥ to run `next`.
    pub(super) const fn with_next(self, next: Option<&'a NextStep>) -> Self {
        Self { next, ..self }
    }

    /// The same footer, offering `o` while `planned`: the cursor's task has a plan.
    pub(super) const fn with_plan(self, planned: bool) -> Self {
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

    /// Lines it takes: the field, or every line of its confirm, and its keys, else the toolbar.
    pub(super) fn height(&self) -> u16 {
        self.app.field().map_or(1, |field| {
            u16::try_from(prompt(field.purpose()).len() + 1).unwrap_or(u16::MAX)
        })
    }

    /// How many sessions are picked while the inbox has the keys, else how many tasks,
    /// none when nothing is.
    fn picked_count(&self) -> Option<usize> {
        let sessions = self.app.picked_sessions().len();
        if self.on_panel() && sessions > 0 {
            Some(sessions)
        } else {
            self.picks.map(Selection::len)
        }
    }

    fn on_panel(&self) -> bool {
        self.app.focus() == Focus::Sessions
    }

    fn shortcuts<'b>(&self, next: Option<&'b str>) -> Vec<Shortcut<'b>> {
        let on_panel = self.on_panel();
        let picked = self.picked_count().is_some();
        let slots: &[Slot] = match (self.under == Under::InboxTask, picked) {
            (true, true) => &INBOX_SELECTION_SHORTCUTS,
            (true, false) => &INBOX_TASK_SHORTCUTS,
            (false, true) => &SELECTION_SHORTCUTS,
            (false, false) => &SHORTCUTS,
        };
        let mut offered: Vec<Shortcut<'b>> = slots
            .iter()
            .filter_map(|&slot| match slot {
                Slot::Next => next.map(|label| Shortcut::new(glyphs::TAB, label)),
                Slot::Plan => self.planned.then_some(PLAN),
                Slot::Key(CANCEL) if on_panel => Some(HIDE),
                Slot::Key(PROJECT) if on_panel => None,
                Slot::Key(OPEN) if self.under == Under::Update => match self.app.update_progress() {
                    None => Some(UPDATE),
                    Some(UpdateProgress::Running) => None,
                    Some(UpdateProgress::Asking(_)) => Some(REPLY),
                },
                Slot::Key(shortcut) => Some(shortcut),
            })
            .collect();
        if self.releasable {
            let after_cancel = offered
                .iter()
                .position(|&shortcut| shortcut == CANCEL)
                .map_or(offered.len(), |cancel| cancel + 1);
            offered.insert(after_cancel, RELEASE);
        }
        offered
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(field) = self.app.field() else {
            let next = self.next.map(next_label);
            let shortcuts = self.shortcuts(next.as_deref());
            let picked = self.picked_count().map(picked);
            let toolbar = Toolbar::new(&shortcuts).with_pinned(HELP);
            let toolbar = match &picked {
                Some(picked) => toolbar.with_status(Badge::new(picked, Tone::Mark)),
                None => toolbar,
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

/// What the field asks, one line for each: `Sprint`, `Libérer #12 ?`. A next step that also
/// starts sessions lists them before its merges.
fn prompt(purpose: &Purpose) -> Vec<Cow<'static, str>> {
    match purpose {
        Purpose::Sprint(_) => vec![Cow::Borrowed("Sprint")],
        Purpose::Cancel(_) => vec![Cow::Borrowed("Raison")],
        Purpose::Release { task, .. } => vec![Cow::Owned(format!("Libérer {task} ?"))],
        Purpose::Next(step) => {
            let merges = step
                .merges()
                .iter()
                .map(|pr| format!("#{pr}"))
                .collect::<Vec<_>>()
                .join(" puis ");
            let merge = Cow::Owned(format!("Merger PR {merges} ?"));
            if step.launches().is_empty() {
                return vec![merge];
            }
            std::iter::once(Cow::Borrowed("Lancer :"))
                .chain(
                    step.launches()
                        .iter()
                        .map(|launch| Cow::Owned(format!("  {launch}"))),
                )
                .chain(std::iter::once(merge))
                .collect()
        }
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
