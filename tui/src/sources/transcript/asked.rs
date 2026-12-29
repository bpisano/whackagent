//! The questions of a transcript and their answers, read turn after turn.

use std::{mem, time::SystemTime};

use serde_json::Value;

use super::{
    QUESTION_TOOL, USER_TURN, added_by_claude_code, asking_line, command_of, content, plain,
    timestamp,
};
use crate::domain::AskedQuestion;

const ASSISTANT_TURN: &str = r#""assistant""#;
/// How Claude Code writes, as a user turn, that the user stopped Claude.
const INTERRUPTED: &str = "[Request interrupted";

/// Every question Claude asked: an `AskUserQuestion`, or the line ending in `?` of the text a
/// turn ends on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct AskedQuestions {
    asked: Vec<AskedQuestion>,
    /// What Claude's last text asks: a question only if its turn ends there.
    pending: Option<(String, SystemTime)>,
    /// The questions in `asked` the user can still answer.
    open: Vec<usize>,
}

impl AskedQuestions {
    /// Whether `line` can change them: the other lines are left unparsed.
    pub(super) fn reads(&self, line: &str) -> bool {
        let claude = line.contains(ASSISTANT_TURN)
            && (self.pending.is_some() || line.contains('?') || line.contains(QUESTION_TOOL));
        claude || (line.contains(USER_TURN) && (self.pending.is_some() || !self.open.is_empty()))
    }

    /// Takes in the next turn of the transcript.
    pub(super) fn read(&mut self, turn: &Value) {
        if turn["isSidechain"].as_bool() == Some(true) {
            return;
        }
        match turn["type"].as_str() {
            Some("assistant") => self.read_claude(turn),
            Some("user") => self.read_user(turn),
            _ => {}
        }
    }

    /// Oldest first, the one Claude's last text asks included.
    pub(super) fn all(&self) -> Vec<AskedQuestion> {
        let pending = self.pending.iter().map(|(question, at)| AskedQuestion {
            question: question.clone(),
            answer: None,
            at: *at,
        });
        self.asked.iter().cloned().chain(pending).collect()
    }

    fn read_claude(&mut self, turn: &Value) {
        let Some(at) = timestamp(turn) else {
            return;
        };
        for part in content(turn) {
            match part["type"].as_str() {
                Some("text") => {
                    self.pending = part["text"]
                        .as_str()
                        .and_then(asking_line)
                        .map(plain)
                        .filter(|line| !line.is_empty())
                        .map(|line| (line.to_owned(), at));
                }
                Some("tool_use") => {
                    self.pending = None;
                    if part["name"] == QUESTION_TOOL {
                        self.ask(&part["input"]["questions"], at);
                    }
                }
                _ => {}
            }
        }
    }

    /// Opens each of the `questions` of an `AskUserQuestion`.
    fn ask(&mut self, questions: &Value, at: SystemTime) {
        self.open.clear();
        for question in questions.as_array().into_iter().flatten() {
            let Some(question) = question["question"].as_str() else {
                continue;
            };
            self.open.push(self.asked.len());
            self.asked.push(AskedQuestion {
                question: one_line(question),
                answer: None,
                at,
            });
        }
    }

    fn read_user(&mut self, turn: &Value) {
        if let Some(picked) = turn["toolUseResult"]["answers"].as_object() {
            for (question, answer) in picked {
                self.pick(&one_line(question), answer.as_str());
            }
            return;
        }
        let parts = content(turn);
        if parts.iter().any(|part| part["type"] == "tool_result") || added_by_claude_code(turn) {
            return;
        }
        if command_of(turn).is_some() {
            self.end_turn();
            self.open.clear();
            return;
        }
        let Some(text) = turn["message"]["content"].as_str().or_else(|| {
            parts.iter().find(|part| part["type"] == "text")?["text"].as_str()
        }) else {
            return;
        };
        let text = text.trim();
        if text.starts_with(INTERRUPTED) {
            return;
        }
        self.end_turn();
        // What Claude Code writes on its own, a task's notification say, answers nothing.
        if text.starts_with('<') {
            return;
        }
        for index in mem::take(&mut self.open) {
            self.asked[index].answer = Some(one_line(text));
        }
    }

    /// The option picked for the open `question` of an `AskUserQuestion`.
    fn pick(&mut self, question: &str, answer: Option<&str>) {
        let Some(at) = self
            .open
            .iter()
            .position(|&index| self.asked[index].question == question)
        else {
            return;
        };
        let index = self.open.remove(at);
        self.asked[index].answer = answer.map(one_line);
    }

    /// Claude's turn ended: what its last text asked is now a question to answer.
    fn end_turn(&mut self) {
        if let Some((question, at)) = self.pending.take() {
            self.open = vec![self.asked.len()];
            self.asked.push(AskedQuestion {
                question,
                answer: None,
                at,
            });
        }
    }
}

/// `text` on one line, its runs of spaces and line breaks made one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
