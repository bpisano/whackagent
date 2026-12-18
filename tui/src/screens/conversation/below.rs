//! What stands under the tasks of the conversation's panel: its workspace's timeline.

use crate::{
    app::{App, ThreadCursor},
    components::ListLine,
    domain::{Session, ViewEntry},
    screens::workspace_timeline::TimelineLine,
};

/// The entries under the tasks, newest first.
pub(super) struct Below<'a>(Vec<ViewEntry<'a>>);

impl<'a> Below<'a> {
    /// Those of the conversation `app` shows: none outside a workspace.
    pub(super) fn of(app: &'a App) -> Self {
        Self(app.workspace_view().map_or_default(|view| view.entries))
    }

    /// How many entries it holds.
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// The conversation the entry at `index` ran in.
    pub(super) fn session(&self, index: usize) -> Option<&Session> {
        self.0.get(index)?.session
    }

    /// Its lines in a panel `width` cells wide.
    pub(super) fn lines(&self, width: u16) -> Vec<TimelineLine<'_>> {
        TimelineLine::of(&self.0, width)
    }
}

/// What `line` holds for the list's cursor: a question's blank line stays within its entry's
/// section.
pub(super) const fn list_line(line: &TimelineLine) -> ListLine<ThreadCursor> {
    match line {
        TimelineLine::Entry(_, index) => ListLine::Row(ThreadCursor::History(*index)),
        TimelineLine::Gap => ListLine::Blank,
        _ => ListLine::Text,
    }
}
