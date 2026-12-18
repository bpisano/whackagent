//! What stands under the tasks of the conversation's panel: a thread's history, or a
//! workspace's timeline.

use ratatui::{buffer::Buffer, layout::Rect};

use crate::{
    app::{App, ThreadCursor},
    components::ListLine,
    domain::{HistoryEntry, HistorySource, Session, ViewEntry},
    screens::{thread_history::HistoryLine, workspace_timeline::TimelineLine},
};

/// The entries under the tasks, newest first.
pub(super) enum Below<'a> {
    Thread(Vec<HistoryEntry<'a>>),
    Workspace(Vec<ViewEntry<'a>>),
}

impl<'a> Below<'a> {
    /// Those of the conversation `app` shows: a thread with no task has none.
    pub(super) fn of(app: &'a App) -> Self {
        if let Some(view) = app.workspace_view() {
            return Self::Workspace(view.entries);
        }
        let history = app
            .thread()
            .filter(|_| !app.thread_tasks().is_empty())
            .map_or_default(|(project, session)| {
                HistoryEntry::history(project, session, app.thread_events())
            });
        Self::Thread(history)
    }

    /// How many entries it holds.
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Thread(history) => history.len(),
            Self::Workspace(entries) => entries.len(),
        }
    }

    /// The conversation the entry at `index` ran in.
    pub(super) fn session(&self, index: usize) -> Option<&Session> {
        match self {
            Self::Thread(history) => match history.get(index)?.source {
                HistorySource::Session(session) => Some(session),
                HistorySource::PullRequest(_) | HistorySource::Held(_) => None,
            },
            Self::Workspace(entries) => entries.get(index)?.session,
        }
    }

    /// Its lines in a panel `width` cells wide.
    pub(super) fn lines(&self, width: u16) -> Vec<BelowLine<'_>> {
        match self {
            Self::Thread(history) => HistoryLine::of(history)
                .into_iter()
                .map(BelowLine::History)
                .collect(),
            Self::Workspace(entries) => TimelineLine::of(entries, width)
                .into_iter()
                .map(BelowLine::Timeline)
                .collect(),
        }
    }
}

/// One line under the tasks.
pub(super) enum BelowLine<'a> {
    History(HistoryLine<'a>),
    Timeline(TimelineLine<'a>),
}

impl BelowLine<'_> {
    /// What it holds for the list's cursor: a question's blank line stays within its entry's
    /// section.
    pub(super) const fn list_line(&self) -> ListLine<ThreadCursor> {
        match self {
            Self::History(HistoryLine::Entry(_, index))
            | Self::Timeline(TimelineLine::Entry(_, index)) => {
                ListLine::Row(ThreadCursor::History(*index))
            }
            Self::History(HistoryLine::Gap) | Self::Timeline(TimelineLine::Gap) => ListLine::Blank,
            Self::History(HistoryLine::Task(..)) | Self::Timeline(_) => ListLine::Text,
        }
    }

    /// Draws it in `area`, the entry at `cursor` marked when the panel has the keys.
    pub(super) fn render(self, area: Rect, cursor: Option<usize>, buf: &mut Buffer) {
        match self {
            Self::History(line) => line.render(area, cursor, buf),
            Self::Timeline(line) => line.render(area, cursor, buf),
        }
    }
}
