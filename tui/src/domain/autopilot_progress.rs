use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// How far an autopilot got through the tasks it codes, one implementer per task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutopilotProgress {
    /// Tasks whose implementer finished.
    pub done: usize,
    /// Tasks of the batch.
    pub total: usize,
    /// When the batch started: an earlier run of the same session left its links before.
    pub since: SystemTime,
}

impl AutopilotProgress {
    /// The task in flight, counted from one: the last one once all are done.
    #[must_use]
    pub fn step(self) -> usize {
        (self.done + 1).min(self.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(done: usize, total: usize) -> AutopilotProgress {
        AutopilotProgress {
            done,
            total,
            since: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn one_task_done_out_of_three_runs_the_second() {
        assert_eq!(progress(1, 3).step(), 2);
    }

    #[test]
    fn every_task_done_stays_on_the_last() {
        assert_eq!(progress(3, 3).step(), 3);
    }
}
