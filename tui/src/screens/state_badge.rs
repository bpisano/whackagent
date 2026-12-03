//! The glyph each task state shows, shared by the board and the legend.

use crate::{
    components::Badge,
    domain::{Mark, Task, TaskState},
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

/// The spinner of work in progress at animation `frame`.
pub(super) const fn running(frame: usize) -> Badge<'static> {
    Badge::new(glyphs::spinner(frame), Tone::Running)
}

/// The glyph of `task` at animation `frame`: done ones neutral, then its mark, then an open
/// pull request ready to merge, else its state.
pub(super) fn of_task(task: &Task, frame: usize) -> Badge<'static> {
    if !task.state.is_live() {
        return DONE;
    }
    if let Some(mark) = &task.mark {
        return of_mark(mark);
    }
    if task.has_pr_to_merge() {
        return PULL_REQUEST;
    }
    match task.state {
        TaskState::Draft => IDEA,
        TaskState::Grilling | TaskState::Coding => running(frame),
        TaskState::Todo => READY,
        TaskState::Done | TaskState::Canceled => DONE,
        TaskState::ToTest => TO_TEST,
        TaskState::ToClose => TO_CLOSE,
    }
}

const fn of_mark(mark: &Mark) -> Badge<'static> {
    match mark {
        Mark::Interrupted => INTERRUPTED,
        Mark::Held(_) | Mark::Orphan(_) => HELD,
        Mark::Unpushed => UNPUSHED,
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
        assert_eq!(of_task(&task, 0), PULL_REQUEST);
    }

    #[test]
    fn a_done_task_with_a_merged_pull_request_stays_neutral() {
        let task = Task {
            pr: Some(PullRequest {
                number: 31,
                state: PrState::Merged,
                url: "u31".to_owned(),
                merged_at: None,
            }),
            ..Task::new(
                TaskKey::Number(TaskId(10)),
                "Add collection",
                TaskState::Done,
            )
        };
        assert_eq!(of_task(&task, 0), DONE);
    }

    #[test]
    fn a_task_in_progress_spins_with_the_frame() {
        let task = Task::new(TaskKey::Number(TaskId(11)), "Add board", TaskState::Coding);
        assert_eq!(of_task(&task, 0), RUNNING);
        assert_ne!(of_task(&task, 1), of_task(&task, 0));
    }

    #[test]
    fn an_interrupted_task_shows_its_mark_over_its_state() {
        let task = Task {
            mark: Some(Mark::Interrupted),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::Coding,
            )
        };
        assert_eq!(of_task(&task, 0), INTERRUPTED);
    }

    #[test]
    fn a_done_task_stays_neutral_whatever_its_mark() {
        let task = Task {
            mark: Some(Mark::Unpushed),
            ..Task::new(
                TaskKey::Number(TaskId(14)),
                "Link sessions",
                TaskState::Done,
            )
        };
        assert_eq!(of_task(&task, 0), DONE);
    }

    #[test]
    fn an_orphan_lock_shows_as_held() {
        let holder = crate::domain::Holder {
            agent: "alice-mbp:/repo".to_owned(),
            since: std::time::SystemTime::UNIX_EPOCH,
        };
        assert_eq!(of_mark(&Mark::Orphan(holder)), HELD);
    }
}
