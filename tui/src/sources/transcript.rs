use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use serde_json::Value;

const TAIL_BYTES: u64 = 256 * 1024;
const BLOCKED: &str = "BLOCKED";
const QUESTION_TOOL: &str = "AskUserQuestion";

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
