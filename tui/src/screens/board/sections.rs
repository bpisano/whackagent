use std::{cmp::Reverse, collections::BTreeSet, time::SystemTime};

use crate::{
    app::BoardRow,
    domain::{Project, Task, TaskState, UpdateOffer, sprint_steps},
};

/// Puts tasks in steps, the first one first.
type Order = for<'t> fn(Vec<&'t Task>) -> Vec<Vec<&'t Task>>;

/// A sprint's tasks, by step.
#[derive(Debug)]
pub(super) struct Sprint<'a> {
    pub(super) name: &'a str,
    pub(super) steps: Vec<Vec<&'a Task>>,
}

impl Sprint<'_> {
    fn last_done(&self) -> Option<SystemTime> {
        self.steps
            .iter()
            .flatten()
            .filter_map(|task| task.done_at)
            .max()
    }
}

/// Tasks by sprint, then the tasks in no sprint.
#[derive(Debug)]
pub(super) struct Group<'a> {
    pub(super) sprints: Vec<Sprint<'a>>,
    pub(super) loose: Vec<Vec<&'a Task>>,
}

impl<'a> Group<'a> {
    /// `tasks` by sprint, each sprint's in steps by `sprint_order`, the others' by `loose_order`.
    fn new(tasks: &[&'a Task], sprint_order: Order, loose_order: Order) -> Self {
        let names: BTreeSet<&str> = tasks
            .iter()
            .filter_map(|task| task.sprint.as_deref())
            .collect();
        let in_sprint = |sprint: Option<&str>| {
            tasks
                .iter()
                .filter(|task| task.sprint.as_deref() == sprint)
                .copied()
                .collect()
        };
        Self {
            sprints: names
                .into_iter()
                .map(|name| Sprint {
                    name,
                    steps: sprint_order(in_sprint(Some(name))),
                })
                .collect(),
            loose: loose_order(in_sprint(None)),
        }
    }

    fn tasks(&self) -> impl Iterator<Item = &'a Task> + '_ {
        self.sprints
            .iter()
            .flat_map(|sprint| sprint.steps.iter())
            .chain(self.loose.iter())
            .flatten()
            .copied()
    }
}

/// A project's tasks in board order, after the whackagent update it is offered: the live ones by
/// sprint and step, then the done ones.
#[derive(Debug)]
pub(super) struct Sections<'a> {
    pub(super) update: Option<UpdateOffer<'a>>,
    pub(super) live: Group<'a>,
    pub(super) done: Group<'a>,
    pub(super) done_count: usize,
}

impl<'a> Sections<'a> {
    /// The tasks of `project`, whatever order they come in: live sprints by name, their tasks by
    /// dependency step, done sprints by their last done task.
    pub(super) fn of(project: &'a Project) -> Self {
        let (live, done): (Vec<&Task>, Vec<&Task>) =
            project.tasks.iter().partition(|task| task.state.is_live());
        let mut done_group = Group::new(&done, newest_first, newest_first);
        done_group
            .sprints
            .sort_by_key(|sprint| Reverse(sprint.last_done()));
        Self {
            update: project.update_offer(),
            live: Group::new(&live, sprint_steps, by_step),
            done: done_group,
            done_count: done.len(),
        }
    }

    /// The rows the cursor goes through, top to bottom: the done tasks only when `unfolded`.
    pub(super) fn rows(&self, unfolded: bool) -> Vec<BoardRow> {
        let task_row = |task: &Task| BoardRow::Task(task.key.clone());
        let mut rows: Vec<BoardRow> = self.update.map(|_| BoardRow::Update).into_iter().collect();
        rows.extend(self.live.tasks().map(task_row));
        if self.done_count > 0 {
            rows.push(BoardRow::DoneSection);
            if unfolded {
                rows.extend(self.done.tasks().map(task_row));
            }
        }
        rows
    }

    /// Index in [`Sections::rows`] of each section's first row: the update row, each sprint,
    /// each step of the tasks in no sprint, the done section, then its own sprints and steps
    /// when `unfolded`.
    pub(super) fn starts(&self, unfolded: bool) -> Vec<usize> {
        let mut starts = Vec::new();
        let mut next = 0;
        let mut add = |len: usize| {
            if len > 0 {
                starts.push(next);
                next += len;
            }
        };
        let sizes = |group: &Group| -> Vec<usize> {
            group
                .sprints
                .iter()
                .map(|sprint| sprint.steps.iter().map(Vec::len).sum())
                .chain(group.loose.iter().map(Vec::len))
                .collect()
        };
        if self.update.is_some() {
            add(1);
        }
        sizes(&self.live).into_iter().for_each(&mut add);
        if self.done_count > 0 {
            add(1);
            if unfolded {
                sizes(&self.done).into_iter().for_each(&mut add);
            }
        }
        starts
    }
}

/// `tasks` by step, closest to the end first: what waits on the user tops the list.
fn by_step(mut tasks: Vec<&Task>) -> Vec<Vec<&Task>> {
    tasks.sort_by(|left, right| {
        step(left)
            .cmp(&step(right))
            .then_with(|| left.key.cmp(&right.key))
    });
    tasks
        .chunk_by(|left, right| step(left) == step(right))
        .map(<[&Task]>::to_vec)
        .collect()
}

/// `tasks` as one step, the last done first.
fn newest_first(mut tasks: Vec<&Task>) -> Vec<Vec<&Task>> {
    tasks.sort_by(|left, right| {
        Reverse(left.done_at)
            .cmp(&Reverse(right.done_at))
            .then_with(|| right.key.cmp(&left.key))
    });
    if tasks.is_empty() {
        Vec::new()
    } else {
        vec![tasks]
    }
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
    use std::time::Duration;

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), "Task", state)
    }

    fn row(number: u32) -> BoardRow {
        BoardRow::Task(TaskKey::Number(TaskId(number)))
    }

    fn project(tasks: Vec<Task>) -> Project {
        let mut project = Project::new("/repo");
        project.tasks = tasks;
        project
    }

    fn done_at(number: u32, seconds: u64) -> Task {
        Task {
            done_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
            ..task(number, TaskState::Done)
        }
    }

    fn behind(mut project: Project) -> Project {
        project.versions = Some(crate::domain::PluginVersions {
            stamp: None,
            installed: Some("0.42.1".to_owned()),
        });
        project
    }

    #[test]
    fn the_update_row_comes_first_and_is_its_own_section() {
        let project = behind(project(vec![task(1, TaskState::Todo)]));
        let sections = Sections::of(&project);
        assert_eq!(sections.rows(false), [BoardRow::Update, row(1)]);
        assert_eq!(sections.starts(false), [0, 1]);
    }

    #[test]
    fn no_update_row_once_its_task_exists() {
        let project = behind(project(vec![Task::new(
            TaskKey::Number(TaskId(41)),
            "Update whackagent to 0.42.1",
            TaskState::Coding,
        )]));
        assert_eq!(
            Sections::of(&project).rows(false),
            [BoardRow::Task(TaskKey::Number(TaskId(41)))]
        );
    }

    #[test]
    fn groups_tasks_by_step_closest_to_the_end_first() {
        let project = project(vec![
            task(1, TaskState::Todo),
            task(2, TaskState::ToTest),
            task(3, TaskState::Todo),
        ]);
        let sections = Sections::of(&project);
        assert_eq!(
            sections.live.loose.iter().map(Vec::len).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(sections.rows(false), [row(2), row(1), row(3)]);
    }

    #[test]
    fn a_sprint_goes_by_dependency_step_whatever_the_states() {
        let in_sprint = |number: u32, state: TaskState, blockers: &[&str]| Task {
            sprint: Some("Circuits".to_owned()),
            blockers: blockers.iter().map(|&blocker| blocker.to_owned()).collect(),
            ..task(number, state)
        };
        let project = project(vec![
            in_sprint(1, TaskState::Todo, &["#3"]),
            in_sprint(2, TaskState::ToTest, &[]),
            in_sprint(3, TaskState::Coding, &["#2"]),
            in_sprint(4, TaskState::Todo, &[]),
        ]);
        let sections = Sections::of(&project);
        assert_eq!(
            sections.live.sprints[0]
                .steps
                .iter()
                .map(Vec::len)
                .collect::<Vec<_>>(),
            [2, 1, 1]
        );
        assert_eq!(sections.rows(false), [row(2), row(4), row(3), row(1)]);
    }

    #[test]
    fn keeps_its_order_whatever_order_the_tasks_come_in() {
        let tasks = vec![
            Task {
                sprint: Some("TUI".to_owned()),
                ..task(9, TaskState::Todo)
            },
            task(4, TaskState::Coding),
            Task {
                sprint: Some("Conventions".to_owned()),
                ..task(6, TaskState::Todo)
            },
            task(2, TaskState::Coding),
            done_at(1, 10),
            done_at(3, 10),
        ];
        let mut reversed = tasks.clone();
        reversed.reverse();
        assert_eq!(
            Sections::of(&project(tasks)).rows(true),
            Sections::of(&project(reversed)).rows(true)
        );
    }

    #[test]
    fn puts_done_tasks_under_a_folded_section_at_the_bottom() {
        let project = project(vec![
            done_at(1, 10),
            task(2, TaskState::Todo),
            Task {
                sprint: Some("TUI".to_owned()),
                ..task(3, TaskState::Todo)
            },
        ]);
        assert_eq!(
            Sections::of(&project).rows(false),
            [row(3), row(2), BoardRow::DoneSection]
        );
    }

    #[test]
    fn unfolded_done_tasks_go_by_sprint_the_last_done_first() {
        let project = project(vec![
            done_at(1, 10),
            done_at(2, 30),
            Task {
                sprint: Some("TUI".to_owned()),
                ..done_at(3, 20)
            },
        ]);
        assert_eq!(
            Sections::of(&project).rows(true),
            [BoardRow::DoneSection, row(3), row(2), row(1)]
        );
    }

    #[test]
    fn done_tasks_without_a_date_go_newest_number_first() {
        let project = project(vec![task(1, TaskState::Done), task(2, TaskState::Done)]);
        assert_eq!(
            Sections::of(&project).rows(true),
            [BoardRow::DoneSection, row(2), row(1)]
        );
    }

    #[test]
    fn done_sprints_go_by_their_last_done_task() {
        let in_sprint = |sprint: &str, task: Task| Task {
            sprint: Some(sprint.to_owned()),
            ..task
        };
        let project = project(vec![
            in_sprint("Conventions", done_at(6, 10)),
            in_sprint("TUI", done_at(9, 20)),
            in_sprint("Conventions", done_at(8, 30)),
            done_at(1, 40),
        ]);
        assert_eq!(
            Sections::of(&project).rows(true),
            [BoardRow::DoneSection, row(8), row(6), row(9), row(1)]
        );
    }
}
