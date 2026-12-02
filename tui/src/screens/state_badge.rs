//! The glyph each task state shows, shared by the board and the legend.

use crate::{
    components::Badge,
    domain::{Task, TaskState},
    theme::{Tone, glyphs},
};

pub(super) const QUESTION: Badge = Badge::new(glyphs::QUESTION, Tone::Question);
pub(super) const BLOCKED: Badge = Badge::new(glyphs::BLOCKED, Tone::Danger);
pub(super) const PULL_REQUEST: Badge = Badge::new(glyphs::PULL_REQUEST, Tone::SuccessStrong);
pub(super) const TO_CLOSE: Badge = Badge::new(glyphs::TO_CLOSE, Tone::WarningStrong);
pub(super) const TO_TEST: Badge = Badge::new(glyphs::TO_TEST, Tone::SuccessStrong);
pub(super) const RUNNING: Badge = Badge::new(glyphs::RUNNING, Tone::Running);
pub(super) const READY: Badge = Badge::new(glyphs::READY, Tone::Dim);
pub(super) const IDEA: Badge = Badge::new(glyphs::IDEA, Tone::Dim);
pub(super) const DONE: Badge = Badge::new(glyphs::DONE, Tone::Dim);
pub(super) const INTERRUPTED: Badge = Badge::new(glyphs::INTERRUPTED, Tone::Warning);
pub(super) const HELD: Badge = Badge::new(glyphs::HELD, Tone::Dim);
pub(super) const UNPUSHED: Badge = Badge::new(glyphs::UNPUSHED, Tone::Warning);

/// The glyph of `task`: an open pull request ready to merge first, else its state.
pub(super) fn of_task(task: &Task) -> Badge<'static> {
    if task.has_pr_to_merge() {
        return PULL_REQUEST;
    }
    match task.state {
        TaskState::Draft => IDEA,
        TaskState::Grilling | TaskState::Coding => RUNNING,
        TaskState::Todo => READY,
        TaskState::Done | TaskState::Canceled => DONE,
        TaskState::ToTest => TO_TEST,
        TaskState::ToClose => TO_CLOSE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey};

    #[test]
    fn a_reviewed_task_with_an_open_pull_request_waits_for_merge() {
        let task = Task {
            pr: Some(PullRequest {
                number: 31,
                state: PrState::Open,
                url: "u31".to_owned(),
                merged_at: None,
            }),
            ..Task::new(
                TaskKey::Number(TaskId(10)),
                "Add collection",
                TaskState::ToClose,
            )
        };
        assert_eq!(of_task(&task), PULL_REQUEST);
    }
}
