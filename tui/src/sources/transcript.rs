use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use serde_json::Value;

const TAIL_BYTES: u64 = 256 * 1024;
const BLOCKED: &str = "BLOCKED";
const QUESTION_TOOL: &str = "AskUserQuestion";
const COMMAND_OPEN: &str = "<command-name>";
const COMMAND_CLOSE: &str = "</command-name>";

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

    /// The last turn is Claude asking: an open `AskUserQuestion`, or text ending in `?`.
    pub(super) fn asks_user(&self) -> bool {
        let Some(last) = self
            .turns
            .iter()
            .find(|turn| turn["type"] == "assistant" || turn["type"] == "user")
        else {
            return false;
        };
        last["type"] == "assistant"
            && content(last)
                .iter()
                .rev()
                .any(|part| match part["type"].as_str() {
                    Some("tool_use") => part["name"] == QUESTION_TOOL,
                    Some("text") => part["text"].as_str().is_some_and(|text| {
                        text.trim_end_matches(['*', '_', ' ', '\n']).ends_with('?')
                    }),
                    _ => false,
                })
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

/// The last slash command the user typed in a transcript, read up to `offset`. The transcript
/// only grows: each scan reads the lines added since the last one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct CommandScan {
    offset: u64,
    command: Option<String>,
}

impl CommandScan {
    /// The last command of the transcript at `path`, after reading what it gained since the last
    /// scan. A file shorter than the offset was replaced: it is read again from the start. None
    /// when the file doesn't exist or holds no command.
    pub(super) fn update(&mut self, path: &Path) -> io::Result<Option<&str>> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                *self = Self::default();
                return Ok(None);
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
        Ok(self.command.as_deref())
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
            self.offset += u64::try_from(read).unwrap_or(u64::MAX);
            if let Some(command) = command_of(&line) {
                self.command = Some(command);
            }
        }
    }
}

/// The slash command a user turn carries, none for any other line.
fn command_of(line: &str) -> Option<String> {
    if !line.contains(COMMAND_OPEN) {
        return None;
    }
    let turn = serde_json::from_str::<Value>(line).ok()?;
    if turn["type"] != "user" {
        return None;
    }
    turn["message"]["content"]
        .as_str()?
        .split_once(COMMAND_OPEN)?
        .1
        .split_once(COMMAND_CLOSE)
        .map(|(command, _)| command.to_owned())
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
            CommandScan::default().update(&path)?,
            Some("/whackagent:wa-feedback")
        );
        Ok(())
    }

    #[test]
    fn an_unchanged_transcript_is_not_read_again() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, user("/whackagent:wa-feedback"))?;
        let mut scan = CommandScan::default();
        scan.update(&path)?;
        std::fs::write(&path, user("/whackagent:wa-validate"))?;
        assert_eq!(scan.update(&path)?, Some("/whackagent:wa-feedback"));
        Ok(())
    }

    #[test]
    fn a_command_appended_is_picked_up_from_the_offset() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("t.jsonl");
        std::fs::write(&path, user("/whackagent:wa-feedback"))?;
        let mut scan = CommandScan::default();
        scan.update(&path)?;
        let first = scan.offset;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)?
            .write_all(user("/whackagent:wa-autopilot").as_bytes())?;
        assert_eq!(scan.update(&path)?, Some("/whackagent:wa-autopilot"));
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
        let mut scan = CommandScan::default();
        assert_eq!(scan.update(&path)?, None);
        std::fs::write(&path, &line)?;
        assert_eq!(scan.update(&path)?, Some("/whackagent:wa-autopilot"));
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
