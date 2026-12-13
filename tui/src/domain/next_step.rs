use std::fmt;

use super::{Task, TaskKey, TaskState};

/// What the footer offers merging the pull requests as.
const MERGE_LABEL: &str = "merger";

/// A skill started in a background session of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// `/wa-task`: grill this draft.
    Grill(TaskKey),
    /// `/wa-code`: code this task.
    Code(TaskKey),
    /// `/wa-autopilot`: code these tasks, one after the other.
    Autopilot(Vec<TaskKey>),
    /// `/wa-close`: land these tasks, one after the other.
    Close(Vec<TaskKey>),
}

impl Launch {
    /// What the footer offers it as: `coder`.
    const fn label(&self) -> &'static str {
        match self {
            Self::Grill(_) => "griller",
            Self::Code(_) => "coder",
            Self::Autopilot(_) => "autopilot",
            Self::Close(_) => "close",
        }
    }

    /// The tasks its session works on.
    #[must_use]
    pub fn tasks(&self) -> &[TaskKey] {
        match self {
            Self::Grill(task) | Self::Code(task) => std::slice::from_ref(task),
            Self::Autopilot(tasks) | Self::Close(tasks) => tasks.as_slice(),
        }
    }
}

impl fmt::Display for Launch {
    /// The command the session runs: `/wa-autopilot #42,#43`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grill(task) => write!(f, "/wa-task {task}"),
            Self::Code(task) => write!(f, "/wa-code {task}"),
            Self::Autopilot(tasks) => write!(f, "/wa-autopilot {}", joined(tasks)),
            Self::Close(tasks) => write!(f, "/wa-close {}", joined(tasks)),
        }
    }
}

/// The next step of each task the user points at: the sessions to start, the pull requests to
/// merge, blocker first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextStep {
    launches: Vec<Launch>,
    merges: Vec<u32>,
}

impl NextStep {
    /// The next step of `tasks`, none when none of them has one.
    ///
    /// A draft is grilled in a session of its own; one task to do is coded, several go to one
    /// autopilot; tasks to test and to close go to one close, except a task to close with an
    /// open pull request, which has it merged. Work already going on, done or canceled is left
    /// alone.
    #[must_use]
    pub fn of<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> Option<Self> {
        let (mut drafts, mut todo, mut close, mut merged) = (vec![], vec![], vec![], vec![]);
        for task in tasks.into_iter().filter(|task| !task.is_in_progress()) {
            match task.state {
                TaskState::Draft => drafts.push(task.key.clone()),
                TaskState::Todo => todo.push(task.key.clone()),
                TaskState::ToClose if task.has_pr_to_merge() => {
                    merged.push(task);
                }
                TaskState::ToTest | TaskState::ToClose => close.push(task.key.clone()),
                TaskState::Grilling | TaskState::Coding | TaskState::Done | TaskState::Canceled => {
                }
            }
        }
        let mut launches: Vec<Launch> = drafts.into_iter().map(Launch::Grill).collect();
        match todo.len() {
            0 => {}
            1 => launches.extend(todo.pop().map(Launch::Code)),
            _ => launches.push(Launch::Autopilot(todo)),
        }
        if !close.is_empty() {
            launches.push(Launch::Close(close));
        }
        let step = Self {
            launches,
            merges: stacked(merged),
        };
        (!step.launches.is_empty() || !step.merges.is_empty()).then_some(step)
    }

    /// The sessions to start.
    #[must_use]
    pub fn launches(&self) -> &[Launch] {
        &self.launches
    }

    /// The draft it grills when grilling it is all it does: its grill opens as a conversation.
    #[must_use]
    pub fn lone_grill(&self) -> Option<&TaskKey> {
        match (self.launches.as_slice(), self.merges.is_empty()) {
            ([Launch::Grill(task)], true) => Some(task),
            _ => None,
        }
    }

    /// The pull requests to merge, in order: a stacked one after the one it builds on.
    #[must_use]
    pub fn merges(&self) -> &[u32] {
        &self.merges
    }

    /// The command one conversation runs for it, none for several sessions or merges.
    #[must_use]
    pub fn command(&self) -> Option<String> {
        match (self.launches.as_slice(), self.merges.is_empty()) {
            ([launch], true) => Some(launch.to_string()),
            _ => None,
        }
    }

    /// Its sessions to start without its merges, none when merging is all it does.
    #[must_use]
    pub fn without_merges(self) -> Option<Self> {
        (!self.launches.is_empty()).then(|| Self {
            launches: self.launches,
            merges: Vec::new(),
        })
    }

    /// How many tasks it moves.
    #[must_use]
    pub fn task_count(&self) -> usize {
        self.launches
            .iter()
            .map(|launch| launch.tasks().len())
            .sum::<usize>()
            + self.merges.len()
    }

    /// Whether it moves `task`: a session starts on it, or its pull request is merged.
    #[must_use]
    pub fn moves(&self, task: &Task) -> bool {
        self.launches
            .iter()
            .any(|launch| launch.tasks().contains(&task.key))
            || task
                .pr
                .as_ref()
                .is_some_and(|pr| self.merges.contains(&pr.number))
    }

    /// What the footer offers it as when it is one kind of step: `coder`, `merger`. None for a
    /// mix.
    #[must_use]
    pub fn label(&self) -> Option<&'static str> {
        let mut labels = self
            .launches
            .iter()
            .map(Launch::label)
            .chain((!self.merges.is_empty()).then_some(MERGE_LABEL));
        let first = labels.next()?;
        labels.all(|label| label == first).then_some(first)
    }
}

/// The pull requests of `tasks`, each after the ones its task is blocked by.
fn stacked(mut tasks: Vec<&Task>) -> Vec<u32> {
    let mut merges = Vec::with_capacity(tasks.len());
    while !tasks.is_empty() {
        let free = tasks
            .iter()
            .position(|task| {
                !task
                    .blockers
                    .iter()
                    .map(|blocker| TaskKey::from_blocker(blocker))
                    .any(|blocker| {
                        blocker != task.key && tasks.iter().any(|other| other.key == blocker)
                    })
            })
            .unwrap_or_default();
        let task = tasks.remove(free);
        merges.extend(task.pr.as_ref().map(|pr| pr.number));
    }
    merges
}

/// `#12,#13`.
fn joined(tasks: &[TaskKey]) -> String {
    tasks
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Mark, PrState, PullRequest, TaskId};

    fn task(number: u32, state: TaskState) -> Task {
        Task::new(
            TaskKey::Number(TaskId(number)),
            "Ajouter la connexion",
            state,
        )
    }

    fn with_pr(task: Task, number: u32, state: PrState) -> Task {
        Task {
            pr: Some(PullRequest {
                number,
                state,
                url: format!("https://github.com/acme/weathr/pull/{number}"),
                merged_at: None,
            }),
            ..task
        }
    }

    #[test]
    fn one_conversation_runs_a_step_of_one_command_only() {
        let close = [task(148, TaskState::ToTest), task(149, TaskState::ToTest)];
        assert_eq!(
            NextStep::of(&close).and_then(|step| step.command()),
            Some("/wa-close #148,#149".to_owned())
        );
        let drafts = [task(9, TaskState::Draft), task(10, TaskState::Draft)];
        assert_eq!(NextStep::of(&drafts).and_then(|step| step.command()), None);
        let merge = [with_pr(task(41, TaskState::ToClose), 57, PrState::Open)];
        assert_eq!(NextStep::of(&merge).and_then(|step| step.command()), None);
    }

    fn blocked_by(task: Task, blocker: &str) -> Task {
        Task {
            blockers: vec![blocker.to_owned()],
            ..task
        }
    }

    fn commands(step: &NextStep) -> Vec<String> {
        step.launches().iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_draft_is_grilled() {
        let step = NextStep::of(&[task(12, TaskState::Draft)]);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-task #12".to_owned()])
        );
        assert_eq!(step.and_then(|step| step.label()), Some("griller"));
    }

    #[test]
    fn each_draft_is_grilled_in_its_own_session() {
        let tasks = [task(12, TaskState::Draft), task(13, TaskState::Draft)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-task #12".to_owned(), "/wa-task #13".to_owned()])
        );
        assert_eq!(step.and_then(|step| step.label()), Some("griller"));
    }

    #[test]
    fn one_task_to_do_is_coded() {
        let step = NextStep::of(&[task(12, TaskState::Todo)]);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-code #12".to_owned()])
        );
        assert_eq!(step.and_then(|step| step.label()), Some("coder"));
    }

    #[test]
    fn several_tasks_to_do_go_to_one_autopilot() {
        let tasks = [task(12, TaskState::Todo), task(13, TaskState::Todo)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-autopilot #12,#13".to_owned()])
        );
        assert_eq!(step.and_then(|step| step.label()), Some("autopilot"));
    }

    #[test]
    fn tasks_to_test_go_to_one_close() {
        let tasks = [task(12, TaskState::ToTest), task(13, TaskState::ToTest)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #12,#13".to_owned()])
        );
        assert_eq!(step.and_then(|step| step.label()), Some("close"));
    }

    #[test]
    fn a_task_to_close_has_its_open_pr_merged() {
        let tasks = [with_pr(task(41, TaskState::ToClose), 57, PrState::Open)];
        let step = NextStep::of(&tasks);
        assert_eq!(step.as_ref().map(NextStep::merges), Some(&[57][..]));
        assert_eq!(step.as_ref().map(commands), Some(Vec::new()));
        assert_eq!(step.and_then(|step| step.label()), Some("merger"));
    }

    #[test]
    fn without_merges_keeps_only_the_sessions_to_start() {
        let merge = with_pr(task(41, TaskState::ToClose), 57, PrState::Open);
        let tasks = [task(12, TaskState::ToTest), merge.clone()];
        let step = NextStep::of(&tasks).and_then(NextStep::without_merges);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #12".to_owned()])
        );
        assert_eq!(step.map(|step| step.merges().to_vec()), Some(Vec::new()));
        let merging = NextStep::of(&[merge]);
        assert_eq!(merging.and_then(NextStep::without_merges), None);
    }

    #[test]
    fn a_task_to_close_with_a_draft_pr_joins_the_close() {
        let tasks = [with_pr(task(41, TaskState::ToClose), 57, PrState::Draft)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #41".to_owned()])
        );
        assert_eq!(step.map(|step| step.merges().to_vec()), Some(Vec::new()));
    }

    #[test]
    fn a_task_to_close_without_a_pr_joins_the_close() {
        let step = NextStep::of(&[task(41, TaskState::ToClose)]);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #41".to_owned()])
        );
        assert_eq!(step.map(|step| step.merges().to_vec()), Some(Vec::new()));
    }

    #[test]
    fn a_task_to_close_without_open_pr_joins_the_close() {
        let tasks = [with_pr(task(41, TaskState::ToClose), 57, PrState::Merged)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #41".to_owned()])
        );
    }

    #[test]
    fn a_task_to_test_and_an_open_pr_close_then_merge() {
        let tasks = [
            task(12, TaskState::ToTest),
            with_pr(task(41, TaskState::ToClose), 57, PrState::Open),
        ];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec!["/wa-close #12".to_owned()])
        );
        assert_eq!(step.as_ref().map(NextStep::merges), Some(&[57][..]));
        assert_eq!(step.and_then(|step| step.label()), None);
    }

    #[test]
    fn a_mix_starts_one_launch_per_group_and_has_no_single_label() {
        let tasks = [
            task(42, TaskState::Todo),
            task(43, TaskState::Todo),
            task(44, TaskState::ToTest),
        ];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.as_ref().map(commands),
            Some(vec![
                "/wa-autopilot #42,#43".to_owned(),
                "/wa-close #44".to_owned()
            ])
        );
        assert_eq!(step.as_ref().map(NextStep::task_count), Some(3));
        assert_eq!(step.and_then(|step| step.label()), None);
    }

    #[test]
    fn work_going_on_done_or_canceled_is_left_alone() {
        let held = Task {
            mark: Some(Mark::Working),
            ..task(16, TaskState::Todo)
        };
        let tasks = [
            task(12, TaskState::Grilling),
            task(13, TaskState::Coding),
            task(14, TaskState::Done),
            task(15, TaskState::Canceled),
            held,
        ];
        assert_eq!(NextStep::of(&tasks), None);
    }

    #[test]
    fn a_skipped_task_leaves_the_others_their_step() {
        let tasks = [task(12, TaskState::Todo), task(13, TaskState::Coding)];
        let step = NextStep::of(&tasks);
        assert_eq!(
            step.map(|step| commands(&step)),
            Some(vec!["/wa-code #12".to_owned()])
        );
    }

    #[test]
    fn a_stacked_pr_is_merged_after_the_one_it_builds_on() {
        let tasks = [
            blocked_by(
                with_pr(task(42, TaskState::ToClose), 58, PrState::Open),
                "#41",
            ),
            with_pr(task(41, TaskState::ToClose), 57, PrState::Open),
        ];
        let step = NextStep::of(&tasks);
        assert_eq!(step.as_ref().map(NextStep::merges), Some(&[57, 58][..]));
        assert_eq!(step.map(|step| step.task_count()), Some(2));
    }

    #[test]
    fn a_blocker_out_of_the_merges_keeps_the_order() {
        let tasks = [
            blocked_by(
                with_pr(task(42, TaskState::ToClose), 58, PrState::Open),
                "9",
            ),
            with_pr(task(41, TaskState::ToClose), 57, PrState::Open),
        ];
        let step = NextStep::of(&tasks);
        assert_eq!(step.as_ref().map(NextStep::merges), Some(&[58, 57][..]));
    }

    #[test]
    fn a_stacked_pr_of_slug_tasks_is_merged_after_the_one_it_builds_on() {
        let slugged = |slug: &str, pr: u32| {
            with_pr(
                Task::new(
                    TaskKey::Slug(slug.to_owned()),
                    "Ajouter la connexion",
                    TaskState::ToClose,
                ),
                pr,
                PrState::Open,
            )
        };
        let tasks = [
            blocked_by(slugged("add-logout", 58), "add-login"),
            slugged("add-login", 57),
        ];
        let step = NextStep::of(&tasks);
        assert_eq!(step.as_ref().map(NextStep::merges), Some(&[57, 58][..]));
    }

    #[test]
    fn moves_the_tasks_it_starts_and_merges_only() {
        let (draft, todo, merged, alone) = (
            task(9, TaskState::Draft),
            task(12, TaskState::Todo),
            with_pr(task(41, TaskState::ToClose), 57, PrState::Open),
            task(13, TaskState::Todo),
        );
        let step = NextStep::of([&draft, &todo, &merged]);
        let moved = |task: &Task| step.as_ref().is_some_and(|step| step.moves(task));
        assert!(moved(&draft) && moved(&todo) && moved(&merged));
        assert!(!moved(&alone));
    }
}
