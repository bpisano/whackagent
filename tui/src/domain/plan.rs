use serde::{Deserialize, Serialize};

/// Most steps the bar draws one cell each for: past it, the count alone.
const MAX_CELLS: usize = 10;

/// One step of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanStep {
    /// What it builds.
    pub title: String,
    /// Whether it is over.
    pub done: bool,
}

/// The steps of a coding round, written by the skill coding it, and the one running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Its steps, in order.
    pub steps: Vec<PlanStep>,
    /// Index of the running step, none once every step is done.
    pub current: Option<usize>,
}

impl Plan {
    /// Where the round stands, 1-based: the running step, else the last one once all are done.
    #[must_use]
    pub fn position(&self) -> usize {
        self.current.map_or(self.steps.len(), |current| current + 1)
    }

    /// One cell per step, true when done. None past [`MAX_CELLS`] steps: the count says it.
    #[must_use]
    pub fn cells(&self) -> Option<Vec<bool>> {
        (self.steps.len() <= MAX_CELLS).then(|| self.steps.iter().map(|step| step.done).collect())
    }

    /// The running step, none once all are done.
    #[must_use]
    pub fn current_step(&self) -> Option<&PlanStep> {
        self.steps.get(self.current?)
    }

    /// The last step done before the running one.
    #[must_use]
    pub fn last_done(&self) -> Option<&PlanStep> {
        let before = self.current.unwrap_or(self.steps.len());
        self.steps
            .get(..before)?
            .iter()
            .rev()
            .find(|step| step.done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(count: usize, current: Option<usize>) -> Plan {
        let done_before = current.unwrap_or(count);
        Plan {
            steps: (0..count)
                .map(|index| PlanStep {
                    title: format!("Step {}", index + 1),
                    done: index < done_before,
                })
                .collect(),
            current,
        }
    }

    #[test]
    fn a_running_step_gives_the_position_and_the_last_done_one() {
        let plan = plan(4, Some(2));
        assert_eq!(plan.position(), 3);
        assert_eq!(plan.cells(), Some(vec![true, true, false, false]));
        assert_eq!(
            plan.last_done().map(|step| step.title.as_str()),
            Some("Step 2")
        );
        assert_eq!(
            plan.current_step().map(|step| step.title.as_str()),
            Some("Step 3")
        );
    }

    #[test]
    fn the_first_step_has_none_done() {
        let plan = plan(3, Some(0));
        assert_eq!(plan.position(), 1);
        assert_eq!(plan.last_done(), None);
    }

    #[test]
    fn a_plan_all_done_stands_on_its_last_step() {
        let plan = plan(4, None);
        assert_eq!(plan.position(), 4);
        assert_eq!(plan.current_step(), None);
        assert_eq!(
            plan.last_done().map(|step| step.title.as_str()),
            Some("Step 4")
        );
    }

    #[test]
    fn past_ten_steps_the_count_alone_shows() {
        assert!(plan(10, Some(3)).cells().is_some());
        assert_eq!(plan(12, Some(6)).cells(), None);
    }
}
