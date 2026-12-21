//! The glyph each task state shows, shared by the board, the inbox and the legend.

use crate::{
    components::Badge,
    domain::{Mark, Task, TaskState},
    theme::{Tone, colors, glyphs},
};

pub(crate) const QUESTION: Badge = Badge::new(glyphs::QUESTION, Tone::Question);
pub(crate) const BLOCKED: Badge = Badge::new(glyphs::BLOCKED, Tone::Danger);
pub(crate) const PULL_REQUEST: Badge = Badge::new(glyphs::PULL_REQUEST, Tone::SuccessStrong);
pub(crate) const TO_CLOSE: Badge = Badge::new(glyphs::TO_CLOSE, Tone::WarningStrong);
pub(crate) const TO_TEST: Badge = Badge::new(glyphs::TO_TEST, Tone::SuccessStrong);
pub(crate) const RUNNING: Badge = Badge::new(glyphs::RUNNING, Tone::Running);
pub(crate) const READY: Badge = Badge::new(glyphs::READY, Tone::Dim);
pub(crate) const IDEA: Badge = Badge::new(glyphs::IDEA, Tone::Dim);
pub(crate) const DONE: Badge = Badge::new(glyphs::DONE, Tone::Dim);
pub(crate) const INTERRUPTED: Badge = Badge::new(glyphs::INTERRUPTED, Tone::Warning);
pub(crate) const HELD: Badge = Badge::new(glyphs::HELD, Tone::Dim);
pub(crate) const ORPHAN: Badge = Badge::new(glyphs::HELD, Tone::Danger);
pub(crate) const UNPUSHED: Badge = Badge::new(glyphs::UNPUSHED, Tone::Warning);
pub(crate) const FINISHED: Badge = Badge::new(glyphs::FINISHED, Tone::Dim);
pub(crate) const CANCELED: Badge = Badge::new(glyphs::BLOCKED, Tone::Dim);

/// The spinner of work in progress at animation `frame`.
pub(crate) const fn running(frame: usize) -> Badge<'static> {
    Badge::new(glyphs::spinner(frame), Tone::Running)
}

/// The spinner of a task changed here that its board hasn't confirmed yet, at animation `frame`.
pub(crate) const fn pending(frame: usize) -> Badge<'static> {
    Badge::new(glyphs::spinner(frame), Tone::Faint)
}

/// The dots of a conversation at work at animation `frame`: unlike the `?`, it never pulses.
pub(crate) const fn thinking(frame: usize) -> Badge<'static> {
    Badge::new(glyphs::thinking(frame), Tone::Running)
}

/// The `?` of a session waiting for an answer at animation `frame`, pulsing so the eye catches it.
pub(crate) const fn question(frame: usize) -> Badge<'static> {
    Badge::new(
        glyphs::QUESTION,
        Tone::QuestionPulse(frame % colors::QUESTION_PULSE_STEPS),
    )
}

/// The glyph of `task` at animation `frame`: a spinner while its board hasn't confirmed a change
/// made here, done ones neutral, then its mark, then an open
/// pull request ready to merge, else its state. A lock held here shows its session: spinning
/// while it works, `?` on a question, `✗` on a blocker, `‖` otherwise.
pub(crate) fn of_task(task: &Task, frame: usize) -> Badge<'static> {
    if task.pending.is_some() {
        return pending(frame);
    }
    let state = match task.state {
        TaskState::Done | TaskState::Canceled => return DONE,
        TaskState::Draft => IDEA,
        TaskState::Grilling | TaskState::Coding => running(frame),
        TaskState::Todo => READY,
        TaskState::ToTest => TO_TEST,
        TaskState::ToClose => TO_CLOSE,
    };
    if let Some(mark) = &task.mark {
        return of_mark(mark, frame);
    }
    if task.has_pr_to_merge() {
        return PULL_REQUEST;
    }
    state
}

/// The glyph of `state` alone, no session or pull request around it: a task's moves in a
/// timeline. Work in progress doesn't spin there, and done shows.
pub(crate) const fn of_state(state: TaskState) -> Badge<'static> {
    match state {
        TaskState::Draft => IDEA,
        TaskState::Grilling | TaskState::Coding => RUNNING,
        TaskState::Todo => READY,
        TaskState::ToTest => TO_TEST,
        TaskState::ToClose => TO_CLOSE,
        TaskState::Done => FINISHED,
        TaskState::Canceled => CANCELED,
    }
}

const fn of_mark(mark: &Mark, frame: usize) -> Badge<'static> {
    match mark {
        Mark::Working => running(frame),
        Mark::Asking => question(frame),
        Mark::Blocked => BLOCKED,
        Mark::Interrupted => INTERRUPTED,
        Mark::Held(_) => HELD,
        Mark::Orphan(_) => ORPHAN,
        Mark::Unpushed => UNPUSHED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey};

    #[test]
    fn a_waiting_question_pulses_with_the_frame() {
        let color = |frame| question(frame).into_line().spans[0].style.fg;
        assert_eq!(color(0), Some(colors::QUESTION));
        assert_eq!(color(5), Some(colors::QUESTION_DIM));
        assert_eq!(question(10), question(0));
    }

    #[test]
    fn a_reviewed_task_with_an_open_pull_request_waits_for_merge() {
        let task = Task {
            pr: Some(PullRequest {
                number: 31,
                state: PrState::Open,
                url: "u31".to_owned(),
                merged_at: None,
                head: String::new(),
                base: String::new(),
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
                head: String::new(),
                base: String::new(),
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
    fn a_canceled_task_its_board_hasnt_confirmed_spins_faint() {
        let task = Task {
            pending: Some(TaskState::Todo),
            ..Task::new(TaskKey::Number(TaskId(42)), "Add login", TaskState::Canceled)
        };
        assert_eq!(of_task(&task, 0), pending(0));
    }

    #[test]
    fn a_task_in_progress_spins_with_the_frame() {
        let task = Task::new(TaskKey::Number(TaskId(11)), "Add board", TaskState::Coding);
        assert_eq!(of_task(&task, 0), RUNNING);
        assert_ne!(of_task(&task, 1), of_task(&task, 0));
    }

    #[test]
    fn a_task_held_here_spins_whatever_its_state() {
        let task = Task {
            mark: Some(Mark::Working),
            ..Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToClose)
        };
        assert_eq!(of_task(&task, 0), RUNNING);
        assert_ne!(of_task(&task, 1), of_task(&task, 0));
    }

    #[test]
    fn a_task_held_elsewhere_never_spins() {
        let holder = crate::domain::Holder {
            agent: "alice-mbp:/repo".to_owned(),
            since: std::time::SystemTime::UNIX_EPOCH,
        };
        let task = Task {
            mark: Some(Mark::Held(holder)),
            ..Task::new(TaskKey::Number(TaskId(16)), "Add claim", TaskState::ToTest)
        };
        assert_eq!(of_task(&task, 0), HELD);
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
    fn a_lock_held_here_shows_its_session_asking_or_blocked() {
        let task = |mark| Task {
            mark: Some(mark),
            ..Task::new(
                TaskKey::Number(TaskId(75)),
                "Link sessions",
                TaskState::Coding,
            )
        };
        assert_eq!(of_task(&task(Mark::Asking), 3), question(3));
        assert_eq!(of_task(&task(Mark::Blocked), 0), BLOCKED);
        assert_eq!(of_task(&task(Mark::Blocked), 1), BLOCKED);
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
    fn an_orphan_lock_shows_as_held_in_danger() {
        let holder = crate::domain::Holder {
            agent: "alice-mbp:/repo".to_owned(),
            since: std::time::SystemTime::UNIX_EPOCH,
        };
        assert_eq!(of_mark(&Mark::Orphan(holder), 0), ORPHAN);
    }
}
