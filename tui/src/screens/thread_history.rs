//! A thread's history line by line: each session or merge that touched its tasks, the
//! tasks under it.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use crate::{
    components::{Badge, Row},
    domain::{
        CLOSE, HistoryEntry, HistorySource, Session, SessionKind, StateChange, TouchedTask,
        command_name,
    },
    domain_components::state_badge,
    theme::{Tone, glyphs, spacing},
};

/// The command whose request the history shows beside it, as `/wa-close` does.
const FEEDBACK: &str = "wa-feedback";
/// Where a task hangs under its entry: past the entry's icon, under its text.
const TASK_INDENT: u16 = 1 + spacing::ICON_GAP;
const ARROW: Badge = Badge::new(glyphs::STATE_ARROW, Tone::Faint);

/// One line of a thread's history: an entry, a task it touched, the last one closing the
/// entry's tree guide, or the blank line between two entries.
#[derive(Debug, Clone, Copy)]
pub(super) enum HistoryLine<'a> {
    Entry(&'a HistoryEntry<'a>, usize),
    Task(TouchedTask<'a>, bool),
    Gap,
}

impl<'a> HistoryLine<'a> {
    /// The lines of `history`, each entry followed by its tasks, a blank line between two.
    pub(super) fn of(history: &'a [HistoryEntry<'a>]) -> Vec<Self> {
        let mut lines = Vec::new();
        for (index, entry) in history.iter().enumerate() {
            if index > 0 {
                lines.push(Self::Gap);
            }
            lines.push(Self::Entry(entry, index));
            let last = entry.tasks.len().saturating_sub(1);
            lines.extend(
                entry
                    .tasks
                    .iter()
                    .enumerate()
                    .map(|(at, touched)| Self::Task(*touched, at == last)),
            );
        }
        lines
    }

    /// The first of `lines` to show in `height` rows so the entry at `cursor` shows whole.
    pub(super) fn first_shown(lines: &[Self], cursor: usize, height: u16) -> usize {
        let Some(start) = lines
            .iter()
            .position(|line| matches!(line, Self::Entry(_, index) if *index == cursor))
        else {
            return 0;
        };
        let end = lines[start + 1..]
            .iter()
            .position(|line| !matches!(line, Self::Task(..)))
            .map_or(lines.len(), |next| start + 1 + next);
        end.saturating_sub(usize::from(height)).min(start)
    }

    /// Draws the line in `area`, the entry at `cursor` marked when the history has the keys.
    pub(super) fn render(self, area: Rect, cursor: Option<usize>, buf: &mut Buffer) {
        match self {
            Self::Entry(entry, index) => render_entry(entry, cursor == Some(index), area, buf),
            Self::Task(touched, last) => render_task(touched, last, area, buf),
            Self::Gap => {}
        }
    }
}

/// The icon and words of an entry: its command, the request in gray for a request, a feedback or
/// a close, the pull request for a merge, why it was held for a held one.
fn render_entry(entry: &HistoryEntry, selected: bool, area: Rect, buf: &mut Buffer) {
    let pull_request;
    let row = match entry.source {
        HistorySource::Session(session) => session_row(session),
        HistorySource::PullRequest(pr) => {
            pull_request = format!("PR #{}", pr.number);
            Row::new(Badge::new(glyphs::CLOSE, Tone::Normal), &pull_request)
        }
        HistorySource::Held(held) => {
            pull_request = held.to_string();
            Row::new(Badge::new(glyphs::BLOCKED, Tone::Danger), &pull_request)
        }
    }
    .flush();
    if selected {
        row.selected().render(area, buf);
    } else {
        row.render(area, buf);
    }
}

fn session_row(session: &Session) -> Row<'_> {
    let name = session.command.as_deref().map(command_name);
    let icon = match (name, session.kind) {
        (Some(FEEDBACK), _) => glyphs::FEEDBACK,
        (Some(CLOSE), _) => glyphs::CLOSE,
        (_, SessionKind::Request) => glyphs::REQUEST,
        (_, SessionKind::Code) => glyphs::CODE,
        (_, SessionKind::Grill) => glyphs::GRILL,
    };
    let icon = Badge::new(icon, Tone::Normal);
    let request = session.request.as_deref().unwrap_or(&session.title);
    match (session.command.as_deref(), name) {
        (None, _) => Row::new(icon, request).with_title_tone(Tone::Dim),
        (Some(command), Some(FEEDBACK | CLOSE)) if session.request.is_some() => {
            Row::new(icon, request)
                .with_reference(command)
                .with_reference_tone(Tone::Normal)
                .with_title_tone(Tone::Dim)
        }
        (Some(command), _) => Row::new(icon, command),
    }
}

/// A task under its entry: `#n` and title, the state it left and the one it took at the right
/// end, nothing there when it stayed put.
fn render_task(touched: TouchedTask, last: bool, area: Rect, buf: &mut Buffer) {
    let [_, row] =
        Layout::horizontal([Constraint::Length(TASK_INDENT), Constraint::Fill(1)]).areas(area);
    let guide = if last {
        glyphs::TREE_LAST
    } else {
        glyphs::TREE_BRANCH
    };
    let reference = touched.task.key.to_string();
    let badges = touched.change.map_or_else(Vec::new, change_badges);
    Row::new(Badge::new(guide, Tone::Faint), &touched.task.title)
        .flush()
        .tight()
        .with_reference(&reference)
        .with_badges(&badges)
        .render(row, buf);
}

/// `from → to`, or `→ to` for a task just created.
fn change_badges(change: StateChange) -> Vec<Badge<'static>> {
    change
        .from
        .map(state_badge::of_state)
        .into_iter()
        .chain([ARROW, state_badge::of_state(change.to)])
        .collect()
}
