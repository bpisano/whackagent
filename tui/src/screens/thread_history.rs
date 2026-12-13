//! A thread's history line by line: each session or merge that touched its tasks, the
//! tasks under it, then what Claude asked and the answers.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use crate::{
    components::{Badge, Row, wrap},
    domain::{
        AskedQuestion, CLOSE, CommandRun, HistoryEntry, HistorySource, Session, SessionKind,
        StateChange, TouchedTask, command_name,
    },
    domain_components::state_badge,
    theme::{Tone, glyphs, spacing},
};

/// The command whose request the history shows beside it, as `/wa-close` does.
const FEEDBACK: &str = "wa-feedback";
/// Where a task hangs under its entry: past the entry's icon, under its text.
const TASK_INDENT: u16 = 1 + spacing::ICON_GAP;
/// Where a question and its answer sit: one step past the tasks.
const QUESTION_INDENT: u16 = TASK_INDENT + 2;
/// Cells the mark before a question or an answer takes, the space after it included.
const MARK_WIDTH: u16 = 1 + spacing::WORD_GAP;
/// Lines a question, or an answer, takes at most.
const TEXT_LINES: usize = 3;
const ARROW: Badge = Badge::new(glyphs::STATE_ARROW, Tone::Faint);

/// One line of a thread's history: an entry, a task it touched, the last one closing the
/// entry's tree guide, a line of a question or of its answer, the blank line before a question,
/// or the one between two entries.
#[derive(Debug, Clone)]
pub(super) enum HistoryLine<'a> {
    Entry(&'a HistoryEntry<'a>, usize),
    Task(TouchedTask<'a>, bool),
    Question(String),
    /// The first line of an answer is marked.
    Answer(String, bool),
    Space,
    Gap,
}

impl<'a> HistoryLine<'a> {
    /// The lines of `history` in a panel `width` cells wide: each entry followed by its tasks
    /// then its questions, a blank line between two.
    pub(super) fn of(history: &'a [HistoryEntry<'a>], width: u16) -> Vec<Self> {
        let room = width.saturating_sub(QUESTION_INDENT + MARK_WIDTH);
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
            for asked in &entry.questions {
                lines.extend(Self::of_question(asked, room));
            }
        }
        lines
    }

    /// A blank line, the question, then its answer once given, each wrapped to `room` cells.
    fn of_question(asked: &AskedQuestion, room: u16) -> impl Iterator<Item = Self> {
        let question = wrap(&asked.question, room, TEXT_LINES)
            .into_iter()
            .map(Self::Question);
        let answer = asked
            .answer
            .iter()
            .flat_map(move |answer| wrap(answer, room, TEXT_LINES))
            .enumerate()
            .map(|(at, line)| Self::Answer(line, at == 0));
        [Self::Space].into_iter().chain(question).chain(answer)
    }

    /// Draws the line in `area`, the entry at `cursor` marked when the history has the keys.
    pub(super) fn render(self, area: Rect, cursor: Option<usize>, buf: &mut Buffer) {
        match self {
            Self::Entry(entry, index) => render_entry(entry, cursor == Some(index), area, buf),
            Self::Task(touched, last) => render_task(touched, last, area, buf),
            Self::Question(text) => {
                render_quoted(glyphs::QUOTE, Tone::Faint, &text, Tone::Dim, area, buf);
            }
            Self::Answer(text, first) => {
                let mark = if first { glyphs::ANSWER } else { " " };
                render_quoted(mark, Tone::Strong, &text, Tone::Normal, area, buf);
            }
            Self::Space | Self::Gap => {}
        }
    }
}

/// A line of a question or of an answer: its `mark`, then its `text`.
fn render_quoted(
    mark: &str,
    mark_tone: Tone,
    text: &str,
    text_tone: Tone,
    area: Rect,
    buf: &mut Buffer,
) {
    let [_, line] =
        Layout::horizontal([Constraint::Length(QUESTION_INDENT), Constraint::Fill(1)]).areas(area);
    Line::from(vec![
        Span::styled(mark, mark_tone),
        Span::raw(" "),
        Span::styled(text, text_tone),
    ])
    .render(line, buf);
}

/// The icon and words of an entry: its command, the request in gray for a request, a feedback or
/// a close, the pull request for a merge, why it was held for a held one.
fn render_entry(entry: &HistoryEntry, selected: bool, area: Rect, buf: &mut Buffer) {
    let pull_request;
    let row = match entry.source {
        HistorySource::Session(session) => session_row(session, entry.run),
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

/// The row of `session`, telling its command `run`, else the session as a whole: its first
/// command and request.
fn session_row<'a>(session: &'a Session, run: Option<&'a CommandRun>) -> Row<'a> {
    let (command, request, kind) = match run {
        Some(run) => (
            Some(run.command.as_str()),
            run.request.as_deref(),
            SessionKind::of_command(Some(&run.command)),
        ),
        None => (
            session.command.as_deref(),
            session.request.as_deref(),
            session.kind,
        ),
    };
    let name = command.map(command_name);
    let icon = match (name, kind) {
        (Some(FEEDBACK), _) => glyphs::FEEDBACK,
        (Some(CLOSE), _) => glyphs::CLOSE,
        (_, SessionKind::Request) => glyphs::REQUEST,
        (_, SessionKind::Code) => glyphs::CODE,
        (_, SessionKind::Grill) => glyphs::GRILL,
    };
    let icon = Badge::new(icon, Tone::Normal);
    let given = request.is_some();
    let request = request.unwrap_or(&session.title);
    match (command, name) {
        (None, _) => Row::new(icon, request).with_title_tone(Tone::Dim),
        (Some(command), Some(FEEDBACK | CLOSE)) if given => Row::new(icon, request)
            .with_reference(command)
            .with_reference_tone(Tone::Normal)
            .with_title_tone(Tone::Dim),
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
