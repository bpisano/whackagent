//! What stands under the tasks of the conversation's panel: its workspace's timeline.

use crate::{
    app::{App, Search, TasksCursor},
    components::ListLine,
    domain::{EntrySource, Session, ViewEntry},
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

    /// The rows of its entries for the cursor, newest first.
    pub(super) fn rows(&self) -> Vec<TasksCursor> {
        self.0
            .iter()
            .map(|entry| TasksCursor::Entry(entry.id))
            .collect()
    }

    /// The rows of its entries, newest first, each with whether `search` finds it: in what
    /// its row says, or in a task the entry worked on.
    pub(super) fn search_rows(&self, search: &Search) -> Vec<(TasksCursor, bool)> {
        self.0
            .iter()
            .map(|entry| {
                let said = match entry.source {
                    EntrySource::Run(run) => {
                        let asked = entry.session.map_or_default(|session| {
                            session.request.as_deref().unwrap_or(&session.title)
                        });
                        format!("{} {asked}", run.command)
                    }
                    EntrySource::Merged(number) => format!("PR #{number}"),
                };
                let found = search.finds(&said)
                    || entry
                        .tasks
                        .iter()
                        .any(|task| search.finds(&format!("{} {}", task.key, task.title)));
                (TasksCursor::Entry(entry.id), found)
            })
            .collect()
    }

    /// The conversation the entry at `row` ran in.
    pub(super) fn session(&self, row: &TasksCursor) -> Option<&Session> {
        match row {
            TasksCursor::Entry(id) => self.0.iter().find(|entry| entry.id == *id)?.session,
            TasksCursor::Task(_) => None,
        }
    }

    /// Its lines in a panel `width` cells wide.
    pub(super) fn lines(&self, width: u16) -> Vec<TimelineLine<'_>> {
        TimelineLine::of(&self.0, width)
    }
}

/// What `line` holds for the list's cursor: a question's blank line stays within its entry's
/// section.
pub(super) const fn list_line(line: &TimelineLine) -> ListLine<TasksCursor> {
    match line {
        TimelineLine::Entry(entry) => ListLine::Row(TasksCursor::Entry(entry.id)),
        TimelineLine::Gap => ListLine::Blank,
        _ => ListLine::Text,
    }
}
