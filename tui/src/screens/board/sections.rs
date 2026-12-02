use crate::domain::{Project, Task, TaskState};

/// Done tasks shown under the list, the rest counted.
const DONE_SHOWN: usize = 3;

/// A sprint's live tasks, by step.
pub(super) struct Sprint<'a> {
    pub(super) name: &'a str,
    pub(super) steps: Vec<Vec<&'a Task>>,
}

/// A project's tasks in board order: its sprints, the tasks in no sprint, the last done ones.
pub(super) struct Sections<'a> {
    pub(super) sprints: Vec<Sprint<'a>>,
    pub(super) loose: Vec<Vec<&'a Task>>,
    pub(super) done: Vec<&'a Task>,
    pub(super) more_done: usize,
}

impl<'a> Sections<'a> {
    /// The tasks of `project`, sprints in the order they first show up.
    pub(super) fn of(project: &'a Project) -> Self {
        let (live, done): (Vec<&Task>, Vec<&Task>) =
            project.tasks.iter().partition(|task| task.state.is_live());
        let mut names: Vec<&str> = Vec::new();
        for name in live.iter().filter_map(|task| task.sprint.as_deref()) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let sprints = names
            .into_iter()
            .map(|name| Sprint {
                name,
                steps: by_step(
                    live.iter()
                        .filter(|task| task.sprint.as_deref() == Some(name))
                        .copied(),
                ),
            })
            .collect();
        Self {
            sprints,
            loose: by_step(live.iter().filter(|task| task.sprint.is_none()).copied()),
            more_done: done.len().saturating_sub(DONE_SHOWN),
            done: done.into_iter().take(DONE_SHOWN).collect(),
        }
    }

    /// Every task shown, top to bottom: the rows the cursor goes through.
    pub(super) fn tasks(&self) -> impl Iterator<Item = &'a Task> + '_ {
        self.sprints
            .iter()
            .flat_map(|sprint| sprint.steps.iter())
            .chain(self.loose.iter())
            .flatten()
            .chain(self.done.iter())
            .copied()
    }
}

/// `tasks` grouped by step, closest to the end first: what waits on the user tops the list.
fn by_step<'a>(tasks: impl Iterator<Item = &'a Task>) -> Vec<Vec<&'a Task>> {
    let mut tasks: Vec<&Task> = tasks.collect();
    tasks.sort_by_key(|task| step(task));
    tasks
        .chunk_by(|left, right| step(left) == step(right))
        .map(<[&Task]>::to_vec)
        .collect()
}

fn step(task: &Task) -> u8 {
    if task.has_pr_to_merge() {
        return 0;
    }
    match task.state {
        TaskState::ToClose => 1,
        TaskState::ToTest => 2,
        TaskState::Coding | TaskState::Grilling => 3,
        TaskState::Todo => 4,
        TaskState::Draft => 5,
        TaskState::Done | TaskState::Canceled => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskKey};

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), "Task", state)
    }

    fn numbers<'a>(tasks: impl Iterator<Item = &'a Task>) -> Vec<Option<TaskId>> {
        tasks.map(Task::id).collect()
    }

    #[test]
    fn groups_tasks_by_step_closest_to_the_end_first() {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            task(1, TaskState::Todo),
            task(2, TaskState::ToTest),
            task(3, TaskState::Todo),
        ];
        let sections = Sections::of(&project);
        assert_eq!(
            sections.loose.iter().map(Vec::len).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(
            numbers(sections.tasks()),
            [Some(TaskId(2)), Some(TaskId(1)), Some(TaskId(3))]
        );
    }

    #[test]
    fn lists_sprints_then_loose_tasks_then_done_ones() {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            task(1, TaskState::Done),
            task(2, TaskState::Todo),
            Task {
                sprint: Some("TUI".to_owned()),
                ..task(3, TaskState::Todo)
            },
        ];
        assert_eq!(
            numbers(Sections::of(&project).tasks()),
            [Some(TaskId(3)), Some(TaskId(2)), Some(TaskId(1))]
        );
    }

    #[test]
    fn shows_the_last_three_done_and_counts_the_rest() {
        let mut project = Project::new("/repo");
        project.tasks = (1..=5)
            .map(|number| task(number, TaskState::Done))
            .collect();
        let sections = Sections::of(&project);
        assert_eq!(sections.done.len(), 3);
        assert_eq!(sections.more_done, 2);
    }
}
