//! A workspace's timeline line by line: each command run or merge, the tasks under it with the
//! states they went through, then what Claude asked and the answers.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::Widget,
};

use crate::{
    components::{Badge, Row, wrap},
    domain::{
        AskedQuestion, EntrySource, SessionKind, TaskState, TimelineEntry, ViewEntry, ViewTask,
        command_name,
    },
    domain_components::state_badge,
    theme::{Tone, colors, glyphs, spacing},
};

const AUTOPILOT: &str = "wa-autopilot";
const CLOSE: &str = "wa-close";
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
const IN_PROGRESS: Badge = Badge::new(glyphs::IN_PROGRESS, Tone::Running);
const DONE: Badge = Badge::new(glyphs::FINISHED, Tone::Success);
const ADDED: Badge = Badge::new(glyphs::ADDED, Tone::Success);
const REMOVED: Badge = Badge::new(glyphs::REMOVED, Tone::Danger);

/// One line of a timeline: an entry, a task under it, the last one closing the entry's tree
/// guide, a line of a question or of its answer, the blank line before a question, or the one
/// between two entries.
#[derive(Debug, Clone)]
pub(super) enum TimelineLine<'a> {
    Entry(&'a ViewEntry<'a>, usize),
    Task(&'a ViewTask<'a>, bool),
    Question(String),
    /// The first line of an answer is marked.
    Answer(String, bool),
    Space,
    Gap,
}

impl<'a> TimelineLine<'a> {
    /// The lines of `entries` in a panel `width` cells wide: each entry followed by its tasks
    /// then its questions, a blank line between two.
    pub(super) fn of(entries: &'a [ViewEntry<'a>], width: u16) -> Vec<Self> {
        let room = width.saturating_sub(QUESTION_INDENT + MARK_WIDTH);
        let mut lines = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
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
                    .map(|(at, task)| Self::Task(task, at == last)),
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

    /// Draws the line in `area`, the entry at `cursor` marked when the timeline has the keys.
    pub(super) fn render(self, area: Rect, cursor: Option<usize>, buf: &mut Buffer) {
        match self {
            Self::Entry(entry, index) => render_entry(entry, cursor == Some(index), area, buf),
            Self::Task(task, last) => render_task(task, last, area, buf),
            Self::Question(text) => render_quoted(
                Span::styled(glyphs::QUOTE, Tone::Faint),
                Span::styled(text, Style::new().fg(colors::SECONDARY)),
                area,
                buf,
            ),
            Self::Answer(text, first) => {
                let mark = if first { glyphs::ANSWER } else { " " };
                render_quoted(
                    Span::styled(mark, Tone::Strong),
                    Span::styled(text, Tone::Strong),
                    area,
                    buf,
                );
            }
            Self::Space | Self::Gap => {}
        }
    }
}

/// The icon and words of an entry: its command, the request in gray when it has none, or the
/// pull request merged.
fn render_entry(entry: &ViewEntry, selected: bool, area: Rect, buf: &mut Buffer) {
    let text;
    let row = match entry.source {
        EntrySource::Merged(number) => {
            text = format!("PR #{number} mergée");
            Row::new(
                Badge::new(glyphs::PULL_REQUEST, Tone::SuccessStrong),
                &text,
            )
        }
        EntrySource::Run(run) if run.command.is_empty() => {
            text = entry
                .session
                .map_or_default(|session| session.request.as_deref().unwrap_or(&session.title))
                .to_owned();
            Row::new(kind_icon(run), &text).with_title_tone(Tone::Dim)
        }
        EntrySource::Run(run) => {
            text = command_word(&run.command);
            Row::new(kind_icon(run), &text)
        }
    }
    .flush();
    if selected {
        row.selected().render(area, buf);
    } else {
        row.render(area, buf);
    }
}

/// `command` without its arguments nor plugin prefix: `/whackagent:wa-code #42` → `/wa-code`.
/// `reprise` stays as is.
fn command_word(command: &str) -> String {
    let word = command.split_whitespace().next().unwrap_or(command);
    if word.starts_with('/') {
        format!("/{}", command_name(word))
    } else {
        word.to_owned()
    }
}

fn kind_icon(run: &TimelineEntry) -> Badge<'static> {
    let command = run.command.split_whitespace().next();
    let glyph = match command.map(command_name) {
        Some(AUTOPILOT) => glyphs::AUTOPILOT,
        Some(CLOSE) => glyphs::CLOSE,
        Some(FEEDBACK) => glyphs::FEEDBACK,
        _ => match run.kind {
            SessionKind::Request => glyphs::REQUEST,
            SessionKind::Code => glyphs::WORKSPACE_CODE,
            SessionKind::Grill => glyphs::GRILL,
        },
    };
    Badge::new(glyph, Tone::Normal)
}

/// A task under its entry: `#n` and title. One the entry canceled or created is tinted, `−` or
/// `+` at the right end; else the states it went through, nothing there without one.
fn render_task(task: &ViewTask, last: bool, area: Rect, buf: &mut Buffer) {
    let [_, row] =
        Layout::horizontal([Constraint::Length(TASK_INDENT), Constraint::Fill(1)]).areas(area);
    let guide = if last {
        glyphs::TREE_LAST
    } else {
        glyphs::TREE_BRANCH
    };
    let reference = task.key.to_string();
    let line = Row::new(Badge::new(guide, Tone::Faint), task.title)
        .flush()
        .tight()
        .with_reference(&reference);
    let tinted = |tone, tint| {
        line.with_reference_tone(tone)
            .with_title_tone(tone)
            .with_tint(tint)
    };
    if task.path.last() == Some(&TaskState::Canceled) {
        tinted(Tone::Danger, colors::DANGER_SOFT)
            .with_badges(&[REMOVED])
            .render(row, buf);
    } else if task.created {
        tinted(Tone::Success, colors::SUCCESS_SOFT)
            .with_badges(&[ADDED])
            .render(row, buf);
    } else {
        line.with_badges(&path_badges(&task.path)).render(row, buf);
    }
}

/// `○ → ◐ → ●`.
fn path_badges(path: &[TaskState]) -> Vec<Badge<'static>> {
    let mut badges = Vec::new();
    for (index, state) in path.iter().enumerate() {
        if index > 0 {
            badges.push(ARROW);
        }
        badges.push(still_badge(*state));
    }
    badges
}

/// The glyph of `state` in a timeline: work in progress stands still, done shows green.
const fn still_badge(state: TaskState) -> Badge<'static> {
    match state {
        TaskState::Grilling | TaskState::Coding => IN_PROGRESS,
        TaskState::Done => DONE,
        other => state_badge::of_state(other),
    }
}

/// A line of a question or of an answer: its `mark`, then its `text`.
fn render_quoted(mark: Span, text: Span, area: Rect, buf: &mut Buffer) {
    let [_, line] =
        Layout::horizontal([Constraint::Length(QUESTION_INDENT), Constraint::Fill(1)]).areas(area);
    Line::from(vec![mark, Span::raw(" "), text]).render(line, buf);
}
