use std::collections::HashMap;

use super::{Task, TaskKey};

/// The open tasks of one sprint, `tasks`, by the order to do them in: step 1 holds the ones no
/// task of `tasks` blocks, step n the ones whose highest blocker among `tasks` is in step n − 1.
/// Each step in key order. A blocker that closes a loop counts as absent.
#[must_use]
pub fn sprint_steps(mut tasks: Vec<&Task>) -> Vec<Vec<&Task>> {
    tasks.sort_by(|left, right| left.key.cmp(&right.key));
    let places: HashMap<&TaskKey, usize> = tasks
        .iter()
        .enumerate()
        .map(|(place, task)| (&task.key, place))
        .collect();
    let blockers: Vec<Vec<usize>> = tasks
        .iter()
        .map(|task| {
            task.blockers
                .iter()
                .filter_map(|blocker| places.get(&TaskKey::from_blocker(blocker)).copied())
                .collect()
        })
        .collect();
    let mut walk = Walk {
        blockers: &blockers,
        steps: vec![None; tasks.len()],
        on_path: vec![false; tasks.len()],
    };
    let steps: Vec<usize> = (0..tasks.len()).map(|place| walk.step(place)).collect();
    let mut grouped: Vec<Vec<&Task>> = vec![Vec::new(); steps.iter().copied().max().unwrap_or(0)];
    for (task, step) in tasks.into_iter().zip(steps) {
        grouped[step - 1].push(task);
    }
    grouped
}

/// A depth-first walk through the blockers, each task's step kept once known.
struct Walk<'a> {
    blockers: &'a [Vec<usize>],
    steps: Vec<Option<usize>>,
    on_path: Vec<bool>,
}

impl Walk<'_> {
    /// The step of the task at `place`: a blocker already on the path closes a loop and is
    /// skipped, so the walk ends.
    fn step(&mut self, place: usize) -> usize {
        if let Some(step) = self.steps[place] {
            return step;
        }
        self.on_path[place] = true;
        let mut step = 1;
        for &blocker in &self.blockers[place] {
            if !self.on_path[blocker] {
                step = step.max(self.step(blocker) + 1);
            }
        }
        self.on_path[place] = false;
        self.steps[place] = Some(step);
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskState};

    fn task(number: u32, state: TaskState, blockers: &[u32]) -> Task {
        Task {
            blockers: blockers.iter().map(|number| format!("#{number}")).collect(),
            ..Task::new(TaskKey::Number(TaskId(number)), "Task", state)
        }
    }

    fn numbers(steps: &[Vec<&Task>]) -> Vec<Vec<u32>> {
        steps
            .iter()
            .map(|step| {
                step.iter()
                    .filter_map(|task| task.id())
                    .map(|id| id.0)
                    .collect()
            })
            .collect()
    }

    /// The « Circuits » sprint: custom, then three séance tasks, the sheet, two exo tasks, then
    /// reordering exos.
    fn circuits(states: [TaskState; 8]) -> Vec<Task> {
        let [
            custom,
            classique,
            creer,
            seance,
            sheet,
            menu,
            sheet_exo,
            exos,
        ] = states;
        vec![
            task(8, exos, &[6, 7]),
            task(5, sheet, &[2, 3, 4]),
            task(1, custom, &[]),
            task(7, sheet_exo, &[5]),
            task(3, creer, &[1]),
            task(6, menu, &[5]),
            task(2, classique, &[1]),
            task(4, seance, &[1]),
        ]
    }

    #[test]
    fn the_circuits_sprint_goes_in_five_steps() {
        let tasks = circuits([TaskState::Todo; 8]);
        let steps = sprint_steps(tasks.iter().collect());
        assert_eq!(
            numbers(&steps),
            [vec![1], vec![2, 3, 4], vec![5], vec![6, 7], vec![8]]
        );
    }

    #[test]
    fn states_leave_the_order_alone() {
        let tasks = circuits([
            TaskState::ToTest,
            TaskState::Coding,
            TaskState::Todo,
            TaskState::Todo,
            TaskState::Todo,
            TaskState::Todo,
            TaskState::Todo,
            TaskState::Todo,
        ]);
        let steps = sprint_steps(tasks.iter().collect());
        assert_eq!(
            numbers(&steps),
            [vec![1], vec![2, 3, 4], vec![5], vec![6, 7], vec![8]]
        );
    }

    #[test]
    fn a_task_comes_after_its_highest_blocker() {
        let tasks = [
            task(3, TaskState::Todo, &[1, 2]),
            task(2, TaskState::Todo, &[1]),
            task(1, TaskState::Todo, &[]),
        ];
        let steps = sprint_steps(tasks.iter().collect());
        assert_eq!(numbers(&steps), [vec![1], vec![2], vec![3]]);
    }

    #[test]
    fn a_blocker_outside_the_sprint_leaves_a_task_in_step_one() {
        let tasks = [
            task(2, TaskState::Todo, &[41]),
            task(1, TaskState::Todo, &[]),
        ];
        let steps = sprint_steps(tasks.iter().collect());
        assert_eq!(numbers(&steps), [vec![1, 2]]);
    }

    #[test]
    fn a_loop_drops_the_blocker_that_closes_it() {
        let tasks = [
            task(1, TaskState::Todo, &[3]),
            task(2, TaskState::Todo, &[1]),
            task(3, TaskState::Todo, &[2]),
            task(4, TaskState::Todo, &[4]),
        ];
        let steps = sprint_steps(tasks.iter().collect());
        assert_eq!(numbers(&steps), [vec![2, 4], vec![3], vec![1]]);
    }

    #[test]
    fn no_tasks_no_steps() {
        assert_eq!(numbers(&sprint_steps(Vec::new())), Vec::<Vec<u32>>::new());
    }
}
