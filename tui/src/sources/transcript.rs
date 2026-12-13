use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

use chrono::DateTime;
use serde_json::Value;

use asked::AskedQuestions;

use crate::domain::{AskedQuestion, CommandRun, TaskKey, command_name};

mod asked;

const TAIL_BYTES: u64 = 256 * 1024;
const BLOCKED: &str = "BLOCKED";
const QUESTION_TOOL: &str = "AskUserQuestion";
const COMMAND_OPEN: &str = "<command-name>";
const COMMAND_CLOSE: &str = "</command-name>";
const ARGS_OPEN: &str = "<command-args>";
const ARGS_CLOSE: &str = "</command-args>";
/// What every user turn's line holds: a scan still looking for the user's first words reads it.
const USER_TURN: &str = r#""user""#;
const AI_TITLE: &str = "ai-title";
const CUSTOM_TITLE: &str = "custom-title";

/// The last turns of a Claude transcript, newest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Transcript {
    turns: Vec<Value>,
}

impl Transcript {
    /// The last turns of the transcript at `path`, none when it doesn't exist yet.
    pub(super) fn tail(path: &Path) -> io::Result<Self> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let start = file.metadata()?.len().saturating_sub(TAIL_BYTES);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        let whole = match (start > 0, text.split_once('\n')) {
            (true, Some((_, rest))) => rest,
            _ => &text,
        };
        Ok(Self::parse(whole))
    }

    /// The turns of `text`, one JSON object per line.
    pub(super) fn parse(text: &str) -> Self {
        Self {
            turns: text
                .lines()
                .rev()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect(),
        }
    }

    /// The last turn is Claude asking: an open `AskUserQuestion`, or a text line ending in `?`,
    /// which whackagent's Question shape puts on its first line, before `→` and `Alt:`.
    pub(super) fn asks_user(&self) -> bool {
        self.asking().any(|part| match part["type"].as_str() {
            Some("tool_use") => part["name"] == QUESTION_TOOL,
            Some("text") => part["text"].as_str().and_then(asking_line).is_some(),
            _ => false,
        })
    }

    /// What Claude asks in its last turn: the first question of its `AskUserQuestion`, else its
    /// last line ending in `?`, bold and italics left out.
    pub(super) fn question(&self) -> Option<String> {
        self.asking().find_map(|part| {
            let line = match part["type"].as_str() {
                Some("tool_use") if part["name"] == QUESTION_TOOL => {
                    part["input"]["questions"][0]["question"].as_str()
                }
                Some("text") => part["text"].as_str().and_then(asking_line),
                _ => None,
            }?;
            Some(plain(line).to_owned()).filter(|line| !line.is_empty())
        })
    }

    /// The first line of Claude's last text, bold and italics left out.
    pub(super) fn last_message(&self) -> Option<String> {
        self.turns
            .iter()
            .filter(|turn| turn["type"] == "assistant")
            .flat_map(|turn| content(turn).iter().rev())
            .filter_map(|part| part["text"].as_str())
            .find_map(|text| text.lines().map(plain).find(|line| !line.is_empty()))
            .map(str::to_owned)
    }

    /// The folder the conversation ran in, as its turns say.
    pub(super) fn cwd(&self) -> Option<PathBuf> {
        self.turns
            .iter()
            .find_map(|turn| turn["cwd"].as_str())
            .map(PathBuf::from)
    }

    /// The parts of the last turn, newest first, when Claude wrote it: answered, it asks nothing.
    fn asking(&self) -> impl Iterator<Item = &Value> {
        self.turns
            .iter()
            .find(|turn| turn["type"] == "assistant" || turn["type"] == "user")
            .filter(|last| last["type"] == "assistant")
            .map_or(&[][..], content)
            .iter()
            .rev()
    }

    /// Claude's last text starts with `BLOCKED`.
    pub(super) fn says_blocked(&self) -> bool {
        self.turns
            .iter()
            .find(|turn| turn["type"] == "assistant")
            .is_some_and(|turn| {
                content(turn).iter().any(|part| {
                    part["text"]
                        .as_str()
                        .is_some_and(|text| text.trim_start().starts_with(BLOCKED))
                })
            })
    }
}

/// What a transcript says about its whole conversation, read up to `offset`: the user's slash
/// commands with when they ran, what they asked first, what Claude asked them and the
/// conversation title. The transcript only grows: each scan reads the lines added since the
/// last one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct TranscriptScan {
    offset: u64,
    first_command: Option<String>,
    command: Option<String>,
    runs: Vec<CommandRun>,
    opened: bool,
    request: Option<String>,
    ai_title: Option<String>,
    custom_title: Option<String>,
    tasks: Vec<TaskKey>,
    asked: AskedQuestions,
}

impl TranscriptScan {
    /// Reads what the transcript at `path` gained since the last scan. A file shorter than the
    /// offset was replaced: it is read again from the start. A missing file holds nothing.
    pub(super) fn update(&mut self, path: &Path) -> io::Result<&Self> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                *self = Self::default();
                return Ok(self);
            }
            Err(error) => return Err(error),
        };
        let len = file.metadata()?.len();
        if len < self.offset {
            *self = Self::default();
        }
        if len > self.offset {
            file.seek(SeekFrom::Start(self.offset))?;
            self.read_lines(BufReader::new(file))?;
        }
        Ok(self)
    }

    /// The user's first slash command: what the session was started for.
    pub(super) fn first_command(&self) -> Option<&str> {
        self.first_command.as_deref()
    }

    /// What the user asked first, in their words: their first command's arguments, task
    /// references left out, else the first line of their first message.
    pub(super) fn request(&self) -> Option<&str> {
        self.request.as_deref()
    }

    /// The user's last slash command.
    pub(super) fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    /// Every slash command the user ran with a time, oldest first, as typed:
    /// `/whackagent:wa-code`.
    pub(super) fn runs(&self) -> &[CommandRun] {
        &self.runs
    }

    /// Every question Claude asked, oldest first, with the user's answer.
    pub(super) fn asked(&self) -> Vec<AskedQuestion> {
        self.asked.all()
    }

    /// The conversation title Claude shows: the user's `/rename` first, else Claude's own.
    pub(super) fn title(&self) -> Option<&str> {
        self.custom_title.as_deref().or(self.ai_title.as_deref())
    }

    /// The tasks the user's `/wa-*` commands name at the head of their arguments, oldest first.
    pub(super) fn tasks(&self) -> &[TaskKey] {
        &self.tasks
    }

    /// Reads whole lines only: a line still being written is read at the next scan.
    fn read_lines(&mut self, mut reader: impl BufRead) -> io::Result<()> {
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader.read_line(&mut line)?;
            if read == 0 || !line.ends_with('\n') {
                return Ok(());
            }
            self.offset += u64::try_from(read).map_err(io::Error::other)?;
            self.read_line(&line);
        }
    }

    fn read_line(&mut self, line: &str) {
        if ![COMMAND_OPEN, AI_TITLE, CUSTOM_TITLE]
            .iter()
            .any(|mark| line.contains(mark))
            && (self.opened || !line.contains(USER_TURN))
            && !self.asked.reads(line)
        {
            return;
        }
        let Ok(turn) = serde_json::from_str::<Value>(line) else {
            return;
        };
        self.asked.read(&turn);
        let text = |field: &str| turn[field].as_str().map(str::to_owned);
        match turn["type"].as_str() {
            Some("user") => {
                if !self.opened {
                    self.open(&turn);
                }
                if let Some(command) = command_of(&turn) {
                    if command_name(&command).starts_with("wa-") {
                        let args = tagged(&turn, ARGS_OPEN, ARGS_CLOSE).unwrap_or_default();
                        for key in head_tasks(&args) {
                            if !self.tasks.contains(&key) {
                                self.tasks.push(key);
                            }
                        }
                    }
                    if let Some(at) = timestamp(&turn) {
                        self.runs.push(CommandRun {
                            command: command.clone(),
                            request: tagged(&turn, ARGS_OPEN, ARGS_CLOSE)
                                .and_then(|args| without_tasks(&args)),
                            at,
                        });
                    }
                    self.first_command.get_or_insert_with(|| command.clone());
                    self.command = Some(command);
                }
            }
            Some(AI_TITLE) => self.ai_title = text("aiTitle").or(self.ai_title.take()),
            Some(CUSTOM_TITLE) => {
                self.custom_title = text("customTitle").or(self.custom_title.take());
            }
            _ => {}
        }
    }

    /// Keeps what the user's first command or message asks, once one comes.
    fn open(&mut self, turn: &Value) {
        if command_of(turn).is_some() {
            self.opened = true;
            self.request =
                tagged(turn, ARGS_OPEN, ARGS_CLOSE).and_then(|args| without_tasks(&args));
        } else if let Some(text) = typed_text(turn) {
            self.opened = true;
            self.request = Some(text);
        }
    }
}

/// The text between `open` and `close` in a user turn.
fn tagged(turn: &Value, open: &str, close: &str) -> Option<String> {
    turn["message"]["content"]
        .as_str()?
        .split_once(open)?
        .1
        .split_once(close)
        .map(|(text, _)| text.to_owned())
}

/// The first line the user typed in a turn: none for a tool result, a command or what Claude
/// Code adds on its own.
fn typed_text(turn: &Value) -> Option<String> {
    if added_by_claude_code(turn) {
        return None;
    }
    let message = &turn["message"]["content"];
    let text = message.as_str().or_else(|| {
        message
            .as_array()?
            .iter()
            .find(|part| part["type"] == "text")?["text"]
            .as_str()
    })?;
    if text.trim_start().starts_with('<') {
        return None;
    }
    text.lines()
        .map(plain)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// A user turn Claude Code wrote itself: a note to Claude, or a compacted conversation's summary.
fn added_by_claude_code(turn: &Value) -> bool {
    ["isMeta", "isCompactSummary"]
        .iter()
        .any(|flag| turn[*flag].as_bool() == Some(true))
}

/// `args` with the task references it starts with left out: `134 brief trop long` →
/// `brief trop long`, `#131,#133 PR #140 en conflit` → `PR #140 en conflit`. None when nothing
/// else is left.
fn without_tasks(args: &str) -> Option<String> {
    let is_task = |reference: &str| {
        let number = reference.trim_start_matches('#');
        !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
    };
    let words: Vec<&str> = args
        .split_whitespace()
        .skip_while(|word| word.trim_end_matches(',').split(',').all(is_task))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// When `turn` was written.
fn timestamp(turn: &Value) -> Option<SystemTime> {
    let at = turn["timestamp"].as_str()?;
    DateTime::parse_from_rfc3339(at).ok().map(SystemTime::from)
}

/// The slash command a user turn carries.
fn command_of(turn: &Value) -> Option<String> {
    tagged(turn, COMMAND_OPEN, COMMAND_CLOSE)
}

/// The tasks a command's `args` name at their head: the numbers they start with
/// (`#131,#133 PR #140` → #131, #133), else their first word as slugs (`add-login`).
fn head_tasks(args: &str) -> Vec<TaskKey> {
    fn pieces(word: &str) -> impl Iterator<Item = &str> {
        word.split(',').filter(|piece| !piece.is_empty())
    }
    let is_number = |piece: &&str| {
        let digits = piece.strip_prefix('#').unwrap_or(piece);
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
    };
    let is_slug = |piece: &&str| {
        piece
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let numbers: Vec<TaskKey> = args
        .split_whitespace()
        .take_while(|word| {
            pieces(word).next().is_some() && pieces(word).all(|piece| is_number(&piece))
        })
        .flat_map(pieces)
        .map(TaskKey::from_blocker)
        .collect();
    if !numbers.is_empty() {
        return numbers;
    }
    args.split_whitespace()
        .take(1)
        .flat_map(pieces)
        .filter(is_slug)
        .map(TaskKey::from_blocker)
        .collect()
}

/// Where Claude keeps the transcripts of sessions run in `cwd`:
/// `<claude home>/projects/<cwd, every non-alphanumeric char as '-'>`.
pub(super) fn folder(claude_home: &Path, cwd: &Path) -> PathBuf {
    let encoded: String = cwd
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    claude_home.join("projects").join(encoded)
}

/// The last line of `text` ending with `?`, bold, italics and spaces after it left out. Lines
/// inside fences of three backticks are code, never a question.
fn asking_line(text: &str) -> Option<&str> {
    let mut in_code = false;
    let mut asking = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code
            && line
                .trim_end_matches(['*', '_', ' ', '\t', '\r'])
                .ends_with('?')
        {
            asking = Some(line);
        }
    }
    asking
}

/// `line` without the spaces, bold and italics marks around it.
fn plain(line: &str) -> &str {
    line.trim().trim_matches(['*', '_']).trim()
}

fn content(turn: &Value) -> &[Value] {
    turn["message"]["content"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn assistant(part: &str) -> String {
        format!(r#"{{"type":"assistant","message":{{"content":[{part}]}}}}"#)
    }

    #[test]
    fn a_question_mark_asks_the_user() {
        let text = assistant(r#"{"type":"text","text":"On garde le cache ?"}"#);
        assert!(Transcript::parse(&text).asks_user());
    }

    #[test]
    fn the_question_shape_asks_the_user() {
        let text = assistant(
            r#"{"type":"text","text":"**Where does the token live?**\n→ **Keychain** (recommended) — survives a relaunch\n  Alt: memory only — gone on quit"}"#,
        );
        assert!(Transcript::parse(&text).asks_user());
    }

    #[test]
    fn a_question_on_the_last_line_asks_the_user() {
        let text = assistant(r#"{"type":"text","text":"Plan ready.\n\nok?"}"#);
        assert!(Transcript::parse(&text).asks_user());
    }

    #[test]
    fn a_question_mark_inside_a_line_asks_nothing() {
        let text = assistant(r#"{"type":"text","text":"Fixed the `?` operator in parse.\nDone."}"#);
        assert!(!Transcript::parse(&text).asks_user());
    }

    #[test]
    fn a_question_mark_in_a_code_block_asks_nothing() {
        let text = assistant(
            r#"{"type":"text","text":"Voilà le filtre :\n```rust\nlet first = items.first()?\n```\nC'est en place."}"#,
        );
        assert!(!Transcript::parse(&text).asks_user());
    }

    #[test]
    fn an_answered_question_asks_nothing() {
        let text = assistant(r#"{"type":"text","text":"On garde le cache ?"}"#)
            + "\n"
            + r#"{"type":"user","message":{"content":"oui"}}"#;
        assert!(!Transcript::parse(&text).asks_user());
    }

    #[test]
    fn the_question_tool_asks_the_user() {
        let text = assistant(r#"{"type":"tool_use","name":"AskUserQuestion","input":{}}"#);
        assert!(Transcript::parse(&text).asks_user());
    }

    #[test]
    fn the_question_is_its_asking_line() {
        let text = assistant(
            r#"{"type":"text","text":"**Where does the token live?**\n→ **Keychain** (recommended)"}"#,
        );
        assert_eq!(
            Transcript::parse(&text).question().as_deref(),
            Some("Where does the token live?")
        );
    }

    #[test]
    fn the_question_tool_gives_its_first_question() {
        let text = assistant(
            r#"{"type":"tool_use","name":"AskUserQuestion","input":{"questions":[{"question":"Keep the cache?"}]}}"#,
        );
        assert_eq!(
            Transcript::parse(&text).question().as_deref(),
            Some("Keep the cache?")
        );
    }

    #[test]
    fn an_answered_question_is_no_question() {
        let text = assistant(r#"{"type":"text","text":"On garde le cache ?"}"#)
            + "\n"
            + r#"{"type":"user","message":{"content":"oui"}}"#;
        assert_eq!(Transcript::parse(&text).question(), None);
    }

    #[test]
    fn the_last_message_is_the_first_line_of_claudes_last_text() {
        let text = assistant(r#"{"type":"text","text":"Old news."}"#)
            + "\n"
            + &assistant(r#"{"type":"text","text":"\n**PR #146 drafted.**\nNext: test it."}"#)
            + "\n"
            + &assistant(r#"{"type":"tool_use","name":"Bash","input":{}}"#);
        assert_eq!(
            Transcript::parse(&text).last_message().as_deref(),
            Some("PR #146 drafted.")
        );
    }

    #[test]
    fn the_cwd_is_the_one_its_turns_name() {
        let text = r#"{"type":"user","cwd":"/Users/me/weathr","message":{"content":"hi"}}"#;
        assert_eq!(
            Transcript::parse(text).cwd(),
            Some(PathBuf::from("/Users/me/weathr"))
        );
    }

    #[test]
    fn blocked_text_says_blocked() {
        let text = assistant(r#"{"type":"text","text":"BLOCKED: which backend?"}"#);
        assert!(Transcript::parse(&text).says_blocked());
    }

    fn user(command: &str) -> String {
        format!(
            r#"{{"type":"user","message":{{"content":"<command-name>{command}</command-name>"}}}}"#
        ) + "\n"
    }

    #[test]
    fn the_last_command_is_the_users_latest() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        let quoted =
            assistant(r#"{"type":"text","text":"<command-name>/wa-autopilot</command-name>"}"#);
        std::fs::write(
            &path,
            user("/whackagent:wa-autopilot") + &user("/whackagent:wa-feedback") + &quoted + "\n",
        )?;
        assert_eq!(
            TranscriptScan::default().update(&path)?.command(),
            Some("/whackagent:wa-feedback")
        );
        Ok(())
    }

    #[test]
    fn the_first_command_is_kept() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(
            &path,
            user("/whackagent:wa-task") + &user("/whackagent:wa-code"),
        )?;
        let mut scan = TranscriptScan::default();
        scan.update(&path)?;
        assert_eq!(scan.first_command(), Some("/whackagent:wa-task"));
        assert_eq!(scan.command(), Some("/whackagent:wa-code"));
        Ok(())
    }

    #[test]
    fn every_command_is_kept_with_its_time_and_request() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        let run = |minute: u32, args: &str| {
            format!(
                r#"{{"type":"user","timestamp":"2026-12-09T10:{minute:02}:00.000Z","message":{{"content":"<command-name>/whackagent:wa-feedback</command-name>\n<command-args>{args}</command-args>"}}}}"#
            ) + "\n"
        };
        std::fs::write(&path, run(0, "148 menu trop large") + &user("/wa-untimed"))?;
        let mut scan = TranscriptScan::default();
        scan.update(&path)?;
        std::fs::write(
            &path,
            run(0, "148 menu trop large") + &user("/wa-untimed") + &run(5, "149"),
        )?;
        let runs: Vec<_> = scan
            .update(&path)?
            .runs()
            .iter()
            .map(|run| (run.command.as_str(), run.request.as_deref(), run.at))
            .collect();
        let at = |minute: u32| -> anyhow::Result<SystemTime> {
            let at = format!("2026-12-09T10:{minute:02}:00Z");
            Ok(SystemTime::from(DateTime::parse_from_rfc3339(&at)?))
        };
        assert_eq!(
            runs,
            [
                ("/whackagent:wa-feedback", Some("menu trop large"), at(0)?),
                ("/whackagent:wa-feedback", None, at(5)?),
            ]
        );
        Ok(())
    }

    fn scan_of(lines: &[&str]) -> anyhow::Result<TranscriptScan> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, lines.join("\n") + "\n")?;
        let mut scan = TranscriptScan::default();
        scan.update(&path)?;
        Ok(scan)
    }

    #[test]
    fn a_command_asks_its_arguments_task_references_left_out() -> anyhow::Result<()> {
        let scan = scan_of(&[
            r#"{"type":"user","message":{"content":"<command-name>/wa-feedback</command-name>\n<command-args>#134 brief trop long</command-args>"}}"#,
            r#"{"type":"user","message":{"content":"et autre chose"}}"#,
        ])?;
        assert_eq!(scan.request(), Some("brief trop long"));
        let bare = scan_of(&[
            r#"{"type":"user","message":{"content":"<command-name>/wa-task</command-name>\n<command-args>150</command-args>"}}"#,
        ])?;
        assert_eq!(bare.request(), None);
        Ok(())
    }

    fn command_line(command: &str, args: &str) -> String {
        format!(
            r#"{{"type":"user","message":{{"content":"<command-name>{command}</command-name>\n<command-args>{args}</command-args>"}}}}"#
        )
    }

    #[test]
    fn every_wa_command_keeps_the_tasks_its_head_names() -> anyhow::Result<()> {
        let scan = scan_of(&[
            &command_line("/whackagent:wa-feedback", "#134 brief trop long"),
            &command_line("/wa-close", "#131,#133 PR #140 en conflit"),
            &command_line("/wa-task", "12,13"),
            &command_line("/wa-code", "ajouter-sheet-circuit"),
            &command_line("/wa-validate", "#134"),
            &command_line("/rename", "foo"),
        ])?;
        let number = |id| TaskKey::Number(crate::domain::TaskId(id));
        assert_eq!(
            scan.tasks(),
            [
                number(134),
                number(131),
                number(133),
                number(12),
                number(13),
                TaskKey::Slug("ajouter-sheet-circuit".to_owned()),
            ]
        );
        assert_eq!(scan.request(), Some("brief trop long"));
        Ok(())
    }

    #[test]
    fn another_command_names_no_task() -> anyhow::Result<()> {
        let scan = scan_of(&[&command_line("/rename", "foo")])?;
        assert_eq!(scan.tasks(), []);
        Ok(())
    }

    #[test]
    fn a_close_sent_by_the_merge_pass_asks_what_held_its_prs() -> anyhow::Result<()> {
        let scan = scan_of(&[
            r#"{"type":"user","message":{"content":"<command-name>/wa-close</command-name>\n<command-args>#131,#133 PR #140 en conflit · PR #141 empilée sur #140</command-args>"}}"#,
        ])?;
        assert_eq!(
            scan.request(),
            Some("PR #140 en conflit · PR #141 empilée sur #140")
        );
        Ok(())
    }

    #[test]
    fn a_request_asks_the_first_line_the_user_typed() -> anyhow::Result<()> {
        let scan = scan_of(&[
            r#"{"type":"user","isMeta":true,"message":{"content":"Caveat: local commands"}}"#,
            r#"{"type":"user","message":{"content":"<local-command-stdout>ok</local-command-stdout>"}}"#,
            r#"{"type":"user","message":{"content":[{"type":"text","text":"\n**Builds de worktree trop lents**\nvoir #139"}]}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/wa-code</command-name>"}}"#,
        ])?;
        assert_eq!(scan.request(), Some("Builds de worktree trop lents"));
        assert_eq!(scan.first_command(), Some("/wa-code"));
        Ok(())
    }

    #[test]
    fn an_unchanged_transcript_is_not_read_again() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, user("/whackagent:wa-feedback"))?;
        let mut scan = TranscriptScan::default();
        scan.update(&path)?;
        std::fs::write(&path, user("/whackagent:wa-validate"))?;
        assert_eq!(
            scan.update(&path)?.command(),
            Some("/whackagent:wa-feedback")
        );
        Ok(())
    }

    #[test]
    fn a_command_appended_is_picked_up_from_the_offset() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, user("/whackagent:wa-feedback"))?;
        let mut scan = TranscriptScan::default();
        scan.update(&path)?;
        let first = scan.offset;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)?
            .write_all(user("/whackagent:wa-autopilot").as_bytes())?;
        assert_eq!(
            scan.update(&path)?.command(),
            Some("/whackagent:wa-autopilot")
        );
        assert_eq!(scan.offset, std::fs::metadata(&path)?.len());
        assert!(scan.offset > first);
        Ok(())
    }

    #[test]
    fn a_line_still_being_written_waits_for_its_end() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        let line = user("/whackagent:wa-autopilot");
        std::fs::write(&path, line.trim_end())?;
        let mut scan = TranscriptScan::default();
        assert_eq!(scan.update(&path)?.command(), None);
        std::fs::write(&path, &line)?;
        assert_eq!(
            scan.update(&path)?.command(),
            Some("/whackagent:wa-autopilot")
        );
        Ok(())
    }

    fn title_line(kind: &str, field: &str, title: &str) -> String {
        format!(r#"{{"type":"{kind}","{field}":"{title}","sessionId":"s1"}}"#) + "\n"
    }

    fn title_of(lines: &[String]) -> anyhow::Result<Option<String>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, lines.concat())?;
        Ok(TranscriptScan::default()
            .update(&path)?
            .title()
            .map(str::to_owned))
    }

    #[test]
    fn the_title_is_the_one_claude_gave() -> anyhow::Result<()> {
        let lines = [
            user("/whackagent:wa-autopilot"),
            title_line("ai-title", "aiTitle", "Wa-autopilot TUI"),
        ];
        assert_eq!(title_of(&lines)?, Some("Wa-autopilot TUI".to_owned()));
        Ok(())
    }

    #[test]
    fn a_later_title_replaces_an_earlier_one() -> anyhow::Result<()> {
        let lines = [
            title_line("ai-title", "aiTitle", "Wa-autopilot TUI"),
            title_line("ai-title", "aiTitle", "Agents panel fixes"),
        ];
        assert_eq!(title_of(&lines)?, Some("Agents panel fixes".to_owned()));
        Ok(())
    }

    #[test]
    fn a_renamed_conversation_keeps_the_users_title() -> anyhow::Result<()> {
        let lines = [
            title_line("custom-title", "customTitle", "Merge des PR"),
            title_line("ai-title", "aiTitle", "Wa-autopilot TUI"),
        ];
        assert_eq!(title_of(&lines)?, Some("Merge des PR".to_owned()));
        Ok(())
    }

    #[test]
    fn no_title_line_gives_no_title() -> anyhow::Result<()> {
        assert_eq!(title_of(&[user("/whackagent:wa-feedback")])?, None);
        Ok(())
    }

    fn claude(part: &str) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"2026-12-13T10:00:00Z","message":{{"content":[{part}]}}}}"#
        )
    }

    fn says(text: &str) -> String {
        claude(&format!(r#"{{"type":"text","text":"{text}"}}"#))
    }

    fn types(text: &str) -> String {
        format!(r#"{{"type":"user","message":{{"content":"{text}"}}}}"#)
    }

    fn asks_two() -> String {
        claude(
            r#"{"type":"tool_use","name":"AskUserQuestion","input":{"questions":[{"question":"Which cache?"},{"question":"Which folder?"}]}}"#,
        )
    }

    /// Each question of the transcript with its answer.
    fn asked_in(lines: &[String]) -> anyhow::Result<Vec<(String, Option<String>)>> {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        Ok(scan_of(&lines)?
            .asked()
            .into_iter()
            .map(|asked| (asked.question, asked.answer))
            .collect())
    }

    fn answered(question: &str, answer: &str) -> (String, Option<String>) {
        (question.to_owned(), Some(answer.to_owned()))
    }

    fn waiting(question: &str) -> (String, Option<String>) {
        (question.to_owned(), None)
    }

    #[test]
    fn each_turn_ending_on_a_question_is_answered_by_the_next_message() -> anyhow::Result<()> {
        let lines = [
            says("**Keep the cache?**"),
            types(r"yes,\nkeep it"),
            says("Done."),
            types("thanks"),
            says("Ship it?"),
        ];
        assert_eq!(
            asked_in(&lines)?,
            [
                answered("Keep the cache?", "yes, keep it"),
                waiting("Ship it?")
            ]
        );
        Ok(())
    }

    #[test]
    fn a_question_claude_works_past_is_not_asked() -> anyhow::Result<()> {
        let lines = [
            says("Why does it fail?"),
            claude(r#"{"type":"tool_use","name":"Bash","input":{}}"#),
            says("Fixed."),
            says("```\\nwhat?\\n```"),
            types("ok"),
        ];
        assert_eq!(asked_in(&lines)?, []);
        Ok(())
    }

    #[test]
    fn each_question_of_the_tool_takes_the_option_picked() -> anyhow::Result<()> {
        let result = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]},"toolUseResult":{"answers":{"Which folder?":"cache","Which cache?":"git"}}}"#;
        assert_eq!(
            asked_in(&[asks_two(), result.to_owned()])?,
            [
                answered("Which cache?", "git"),
                answered("Which folder?", "cache")
            ]
        );
        Ok(())
    }

    #[test]
    fn a_rejected_tool_question_is_answered_by_the_next_message() -> anyhow::Result<()> {
        let rejected = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"rejected"}]},"toolUseResult":"User rejected tool use"}"#;
        let interrupted = r#"{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user for tool use]"}]}}"#;
        assert_eq!(
            asked_in(&[
                asks_two(),
                rejected.to_owned(),
                interrupted.to_owned(),
                types("neither")
            ])?,
            [
                answered("Which cache?", "neither"),
                answered("Which folder?", "neither")
            ]
        );
        Ok(())
    }

    #[test]
    fn a_command_or_a_note_of_claude_code_answers_nothing() -> anyhow::Result<()> {
        let lines = [
            says("Close it?"),
            user("/wa-close"),
            types("go"),
            says("Merge it?"),
            types("<task-notification>done</task-notification>"),
        ];
        assert_eq!(
            asked_in(&lines)?,
            [waiting("Close it?"), waiting("Merge it?")]
        );
        Ok(())
    }

    #[test]
    fn the_folder_encodes_the_cwd() {
        assert_eq!(
            folder(
                Path::new("/home/.claude"),
                Path::new("/Users/me/Dev/weathr")
            ),
            PathBuf::from("/home/.claude/projects/-Users-me-Dev-weathr")
        );
    }
}
