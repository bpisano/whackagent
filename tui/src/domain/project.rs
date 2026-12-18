use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::{
    Backend, BatchTask, BatchTaskState, PluginVersions, Session, SessionLink, SessionStatus,
    SyncTrouble, Task, TaskState, TitleSource, UpdateOffer,
};

/// A repo with whackagent tasks or Claude sessions, shown as one tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    name: String,
    root: PathBuf,
    /// Where its task states live.
    pub backend: Backend,
    /// Its board, as `tasks.project` of its config names it: `bpisano/11` on GitHub, none
    /// without one.
    #[serde(default)]
    pub board: Option<String>,
    /// Its live tasks.
    pub tasks: Vec<Task>,
    /// Claude sessions running in it.
    pub sessions: Vec<Session>,
    /// Sessions of this machine that took or gave back the lock of one of its tasks.
    #[serde(default)]
    pub links: Vec<SessionLink>,
    /// Why a source of this run failed, the worst cause: the tasks shown are the last ones it
    /// gave. Never saved: a snapshot's failure says nothing about this run.
    #[serde(skip)]
    pub trouble: Option<SyncTrouble>,
    /// The whackagent version it is on and the one installed, none without a whackagent config.
    #[serde(default)]
    pub versions: Option<PluginVersions>,
}

impl Project {
    /// The project checked out at `root`, named after its folder, nothing in it yet.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let name = root
            .file_name()
            .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
            .into_owned();
        Self {
            name,
            root,
            backend: Backend::default(),
            board: None,
            tasks: Vec::new(),
            sessions: Vec::new(),
            links: Vec::new(),
            trouble: None,
            versions: None,
        }
    }

    /// The name its tab shows.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its main checkout.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether something goes on: a session at work or waiting on the user, or a task waiting on
    /// the user to test or close it, its PR to merge included.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.sessions
            .iter()
            .any(|session| session.status != SessionStatus::Idle)
            || self
                .tasks
                .iter()
                .any(|task| matches!(task.state, TaskState::ToTest | TaskState::ToClose))
    }

    /// What `session` is called: its conversation title, else the task it last worked on, such as
    /// `#14 Link conversations to tasks`, else its folder.
    #[must_use]
    pub fn session_title<'a>(&'a self, session: &'a Session) -> Cow<'a, str> {
        if session.title_source == TitleSource::Conversation {
            return Cow::Borrowed(&session.title);
        }
        self.links
            .iter()
            .filter(|link| link.session == session.id)
            .max_by_key(|link| link.at)
            .and_then(|link| self.tasks.iter().find(|task| task.key == link.task))
            .map_or(Cow::Borrowed(&session.title), |task| {
                Cow::Owned(format!("{} {}", task.key, task.title))
            })
    }

    /// The tasks `session` works on, by key: those its links name (it or its agents claimed,
    /// released, created, or were opened on them) and those its `/wa-*` commands name.
    #[must_use]
    pub fn session_tasks(&self, session: &Session) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| {
                session.named_tasks.contains(&task.key)
                    || self
                        .links
                        .iter()
                        .any(|link| link.session == session.id && link.task == task.key)
            })
            .collect();
        tasks.sort_by(|left, right| left.key.cmp(&right.key));
        tasks
    }

    /// The tasks the thread of `session` works on, by key: its autopilot's batch, each with
    /// where the batch stands on it, else the tasks its links and its `/wa-*` commands name.
    #[must_use]
    pub fn thread_tasks(&self, session: &Session) -> Vec<(&Task, Option<BatchTaskState>)> {
        let batch = BatchTask::batch(self, session);
        if batch.is_empty() {
            return self
                .session_tasks(session)
                .into_iter()
                .map(|task| (task, None))
                .collect();
        }
        batch
            .into_iter()
            .map(|task| (task.task, Some(task.state)))
            .collect()
    }

    /// The whackagent update to offer, none when it is up to date or its update task exists.
    #[must_use]
    pub fn update_offer(&self) -> Option<UpdateOffer<'_>> {
        self.versions.as_ref()?.offer(&self.tasks)
    }

    /// The first sprint of its live tasks whose name starts with `prefix`, case aside, other
    /// than the one typed exactly. None for an empty prefix.
    #[must_use]
    pub fn sprint_completing(&self, prefix: &str) -> Option<&str> {
        if prefix.is_empty() {
            return None;
        }
        let lowered = prefix.to_lowercase();
        self.tasks
            .iter()
            .filter(|task| task.state.is_live())
            .filter_map(|task| task.sprint.as_deref())
            .find(|&sprint| sprint != prefix && sprint.to_lowercase().starts_with(&lowered))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{PrState, PullRequest, TaskId, TaskKey, TaskState};

    #[test]
    fn a_task_a_session_created_is_among_its_tasks() {
        let mut project = Project::new("/repo");
        let task = |number| {
            Task::new(
                TaskKey::Number(TaskId(number)),
                "Add inbox",
                TaskState::Draft,
            )
        };
        project.tasks = vec![task(14), task(15)];
        project.links = vec![SessionLink {
            task: TaskKey::Number(TaskId(15)),
            event: crate::domain::LinkEvent::Create,
            ..SessionLink::sample()
        }];
        let tasks: Vec<&TaskKey> = project
            .session_tasks(&Session::sample())
            .into_iter()
            .map(|task| &task.key)
            .collect();
        assert_eq!(tasks, [&TaskKey::Number(TaskId(15))]);
    }

    fn named(keys: &[TaskKey]) -> Session {
        Session {
            named_tasks: keys.to_vec(),
            ..Session::sample()
        }
    }

    fn task_keys<'a>(project: &'a Project, session: &Session) -> Vec<&'a TaskKey> {
        project
            .session_tasks(session)
            .into_iter()
            .map(|task| &task.key)
            .collect()
    }

    #[test]
    fn a_task_its_command_names_is_among_its_tasks_without_link() {
        let mut project = Project::new("/repo");
        let slug = TaskKey::Slug("ajouter-sheet-circuit".to_owned());
        project.tasks = vec![Task::new(
            slug.clone(),
            "Ajouter sheet circuit",
            TaskState::Todo,
        )];
        assert_eq!(
            task_keys(&project, &named(std::slice::from_ref(&slug))),
            [&slug]
        );
    }

    #[test]
    fn named_and_linked_tasks_are_both_its_tasks_sorted() {
        let mut project = with_task_14();
        let named_key = TaskKey::Number(TaskId(134));
        project.tasks.push(Task::new(
            named_key.clone(),
            "Shorten brief",
            TaskState::Todo,
        ));
        assert_eq!(
            task_keys(&project, &named(std::slice::from_ref(&named_key))),
            [&TaskKey::Number(TaskId(14)), &named_key]
        );
    }

    #[test]
    fn a_name_matching_no_task_links_nothing() {
        let mut project = with_task_14();
        project.links.clear();
        let session = named(&[TaskKey::Slug("nope".to_owned())]);
        assert_eq!(project.session_tasks(&session), Vec::<&Task>::new());
    }

    #[test]
    fn a_snapshot_never_keeps_the_trouble() -> anyhow::Result<()> {
        let mut project = Project::new("/repo/weathr");
        project.trouble = Some(SyncTrouble::Offline);
        let saved = serde_json::to_string(&project)?;
        assert!(!saved.contains("trouble"), "{saved}");
        let old = saved.replacen('{', r#"{"stale":true,"#, 1);
        let loaded: Project = serde_json::from_str(&old)?;
        assert_eq!(loaded.trouble, None);
        Ok(())
    }

    fn untitled(id: &str) -> Session {
        Session {
            id: crate::domain::SessionId(id.to_owned()),
            title: "wt-14".to_owned(),
            title_source: TitleSource::Folder,
            ..Session::sample()
        }
    }

    fn with_task_14() -> Project {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(14)),
            "Link conversations to tasks",
            TaskState::Coding,
        )];
        project.links = vec![SessionLink::sample()];
        project
    }

    #[test]
    fn a_project_without_config_offers_no_update() {
        let mut project = Project::new("/repo");
        project.versions = None;
        assert_eq!(project.update_offer(), None);
    }

    #[test]
    fn a_titled_session_keeps_its_conversation_title() {
        let session = Session::sample();
        assert_eq!(with_task_14().session_title(&session), "Add Apple login");
    }

    #[test]
    fn an_untitled_session_is_called_by_its_task() {
        let session = untitled("s1");
        assert_eq!(
            with_task_14().session_title(&session),
            "#14 Link conversations to tasks"
        );
    }

    #[test]
    fn an_untitled_session_without_task_is_called_by_its_folder() {
        let session = untitled("s2");
        assert_eq!(with_task_14().session_title(&session), "wt-14");
    }

    #[test]
    fn is_named_after_its_folder() {
        assert_eq!(Project::new("/Users/me/Dev/weathr").name(), "weathr");
    }

    #[test]
    fn an_idle_session_leaves_it_quiet() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session {
            status: SessionStatus::Idle,
            ..Session::sample()
        }];
        assert!(!project.is_active());
    }

    #[test]
    fn a_session_at_work_makes_it_active() {
        let mut project = Project::new("/repo");
        project.sessions = vec![Session::sample()];
        assert!(project.is_active());
    }

    fn in_sprint(number: u32, sprint: &str, state: TaskState) -> Task {
        Task {
            sprint: Some(sprint.to_owned()),
            ..Task::new(TaskKey::Number(TaskId(number)), "Add login", state)
        }
    }

    #[test]
    fn completes_a_live_sprint_case_aside() {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            in_sprint(10, "Legacy", TaskState::Done),
            in_sprint(12, "Login", TaskState::Todo),
        ];
        assert_eq!(project.sprint_completing("l"), Some("Login"));
        assert_eq!(project.sprint_completing("login"), Some("Login"));
        assert_eq!(project.sprint_completing("Login"), None);
        assert_eq!(project.sprint_completing(""), None);
    }

    #[test]
    fn a_sprint_typed_exactly_still_completes_a_longer_one() {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            in_sprint(12, "Login", TaskState::Todo),
            in_sprint(13, "Login 2", TaskState::Todo),
        ];
        assert_eq!(project.sprint_completing("Login"), Some("Login 2"));
    }

    #[test]
    fn a_pr_to_merge_makes_it_active() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task {
            pr: Some(PullRequest {
                number: 195,
                state: PrState::Open,
                url: "u195".to_owned(),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..Task::new(
                TaskKey::Number(TaskId(194)),
                "Add badges",
                TaskState::ToClose,
            )
        }];
        assert!(project.is_active());
    }

    #[test]
    fn a_task_to_test_makes_it_active() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(10)),
            "Add collection",
            TaskState::ToTest,
        )];
        assert!(project.is_active());
    }

    #[test]
    fn tasks_to_code_leave_it_quiet() {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(
            TaskKey::Number(TaskId(11)),
            "Add board",
            TaskState::Todo,
        )];
        assert!(!project.is_active());
    }
}
