//! The workspaces the inbox lists, ranked, each with its tasks and its question, and those
//! finished.

use std::{borrow::Cow, cmp::Reverse};

use super::{Workspace, WorkspaceId, Workspaces};
use crate::domain::{Mark, Project, Session, SessionStatus, Task, TaskKey, TaskState};

/// How much a task or a workspace waits on the user, most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    /// A question waits for an answer.
    Question,
    /// Stopped on a blocker.
    Blocked,
    /// Reviewed, to merge.
    ToClose,
    /// Coded, to test.
    ToTest,
    /// In progress.
    Running,
    /// Nothing happens.
    Waiting,
}

/// The groups of the inbox, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InboxGroup {
    /// The user has something to do.
    Action,
    /// Work goes on.
    Running,
    /// Nothing happens.
    Waiting,
}

impl Urgency {
    /// What `task` waits for, its mark first: none once done or canceled.
    #[must_use]
    pub fn of_task(task: &Task) -> Option<Self> {
        if matches!(task.state, TaskState::Done | TaskState::Canceled) {
            return None;
        }
        Some(match (&task.mark, task.state) {
            (Some(Mark::Asking), _) => Self::Question,
            (Some(Mark::Blocked), _) => Self::Blocked,
            (Some(Mark::Working), _) | (None, TaskState::Grilling | TaskState::Coding) => {
                Self::Running
            }
            (_, TaskState::ToClose) => Self::ToClose,
            (_, TaskState::ToTest) => Self::ToTest,
            _ => Self::Waiting,
        })
    }

    const fn of_session(status: SessionStatus) -> Self {
        match status {
            SessionStatus::Question => Self::Question,
            SessionStatus::Blocked => Self::Blocked,
            SessionStatus::Running => Self::Running,
            SessionStatus::Idle => Self::Waiting,
        }
    }

    /// The group of the inbox it ranks in.
    #[must_use]
    pub const fn group(self) -> InboxGroup {
        match self {
            Self::Question | Self::Blocked | Self::ToClose | Self::ToTest => InboxGroup::Action,
            Self::Running => InboxGroup::Running,
            Self::Waiting => InboxGroup::Waiting,
        }
    }
}

/// What a workspace asks the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboxQuestion<'a> {
    /// The task it is about, none when it can't be told.
    pub task: Option<&'a TaskKey>,
    /// What it asks.
    pub text: &'a str,
}

/// One workspace as the inbox lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxWorkspace<'a> {
    /// The workspace.
    pub workspace: &'a Workspace,
    /// Its project.
    pub project: &'a Project,
    /// The session it opens, none while no sync lists one.
    pub session: Option<&'a Session>,
    /// Its session's title, else its command, else its first task's title.
    pub title: Cow<'a, str>,
    /// The most urgent of its tasks and sessions.
    pub urgency: Urgency,
    /// The tasks it holds, most urgent first, closed ones last.
    pub tasks: Vec<&'a Task>,
    /// What it asks, while it asks in words.
    pub question: Option<InboxQuestion<'a>>,
}

impl InboxWorkspace<'_> {
    /// Whether its conversation works, nothing in it waiting for an answer or on a blocker.
    #[must_use]
    pub fn is_thinking(&self) -> bool {
        !matches!(self.urgency, Urgency::Question | Urgency::Blocked)
            && self
                .session
                .is_some_and(|session| session.status == SessionStatus::Running)
    }
}

impl Workspaces {
    /// The workspaces of `projects` not archived, those asking for an action first, then the
    /// running ones, then the rest, the newest first in each group. The sessions `is_dropped`
    /// picks don't count; a workspace with nothing left to name it is left out.
    #[must_use]
    pub fn inbox<'a>(
        &'a self,
        projects: &'a [Project],
        is_dropped: impl Fn(&Session) -> bool,
    ) -> Vec<InboxWorkspace<'a>> {
        self.listing(projects, is_dropped, false)
    }

    /// The archived workspaces of `projects`, ranked like the inbox.
    #[must_use]
    pub fn archived<'a>(
        &'a self,
        projects: &'a [Project],
        is_dropped: impl Fn(&Session) -> bool,
    ) -> Vec<InboxWorkspace<'a>> {
        self.listing(projects, is_dropped, true)
    }

    fn listing<'a>(
        &'a self,
        projects: &'a [Project],
        is_dropped: impl Fn(&Session) -> bool,
        archived: bool,
    ) -> Vec<InboxWorkspace<'a>> {
        let mut inbox: Vec<InboxWorkspace<'a>> = self
            .iter()
            .filter(|workspace| workspace.archived == archived)
            .filter_map(|workspace| {
                let project = project_of(projects, workspace)?;
                let sessions: Vec<&Session> = self
                    .sessions_of(workspace, project)
                    .filter(|session| !is_dropped(session))
                    .collect();
                self.listed(workspace, project, &sessions)
            })
            .collect();
        inbox.sort_by_key(|listed| {
            (
                listed.urgency.group(),
                Reverse(listed.workspace.id.number()),
            )
        });
        inbox
    }

    /// The workspaces of `project` that leave to the archive: every task done or canceled,
    /// every session idle. A canceled task is one the journal tells canceled, the project listing
    /// none, and not being put back. Any other task the project doesn't list keeps its workspace.
    pub(crate) fn finished(&self, project: &Project) -> Vec<WorkspaceId> {
        self.iter()
            .filter(|workspace| {
                !workspace.archived
                    && !workspace.tasks.is_empty()
                    && workspace.project == project.root()
            })
            .filter(|workspace| {
                workspace
                    .tasks
                    .iter()
                    .all(|task| self.is_closed(task, project))
                    && self
                        .sessions_of(workspace, project)
                        .all(|session| session.status == SessionStatus::Idle)
            })
            .map(|workspace| workspace.id.clone())
            .collect()
    }

    /// Whether the task `key` of `project` is done or canceled, and stays so.
    fn is_closed(&self, key: &TaskKey, project: &Project) -> bool {
        let task = (project.root().to_path_buf(), key.clone());
        if self.restoring.contains(&task) {
            return false;
        }
        match project.tasks.iter().find(|task| task.key == *key) {
            Some(listed) => Urgency::of_task(listed).is_none(),
            None => self.canceled.contains(&task),
        }
    }

    /// The sessions of `project` that are `workspace`'s, their agents included.
    fn sessions_of<'a>(
        &'a self,
        workspace: &'a Workspace,
        project: &'a Project,
    ) -> impl Iterator<Item = &'a Session> {
        project.sessions.iter().filter(move |session| {
            workspace.session.as_ref() == Some(&session.id)
                || self
                    .workspace_of_job(&session.job_id())
                    .is_some_and(|id| self.resolve(id) == &workspace.id)
        })
    }

    fn listed<'a>(
        &self,
        workspace: &'a Workspace,
        project: &'a Project,
        sessions: &[&'a Session],
    ) -> Option<InboxWorkspace<'a>> {
        let mut tasks = tasks_of(workspace, project);
        tasks.sort_by_key(|task| {
            let urgency = Urgency::of_task(task);
            (urgency.is_none(), urgency, &task.key)
        });
        // Its own conversation over an absorbed one, a live one over an idle one.
        let session = sessions
            .iter()
            .copied()
            .filter(|session| session.parent.is_none())
            .max_by_key(|session| {
                (
                    self.workspace_of_job(&session.job_id()) == Some(&workspace.id),
                    session.status != SessionStatus::Idle,
                    session.last_active,
                )
            });
        let title = match session {
            Some(session) => project.session_title(session),
            None if !workspace.command.is_empty() => Cow::Borrowed(workspace.command.as_str()),
            None => Cow::Borrowed(tasks.first()?.title.as_str()),
        };
        let urgency = tasks
            .iter()
            .filter_map(|task| Urgency::of_task(task))
            .chain(
                sessions
                    .iter()
                    .map(|session| Urgency::of_session(session.status)),
            )
            .min()
            .unwrap_or(Urgency::Waiting);
        let question = session
            .into_iter()
            .chain(sessions.iter().copied())
            .filter(|session| session.status == SessionStatus::Question)
            .find_map(|session| session.question.as_deref())
            .map(|text| InboxQuestion {
                task: asking(&tasks),
                text,
            });
        Some(InboxWorkspace {
            workspace,
            project,
            session,
            title,
            urgency,
            tasks,
            question,
        })
    }
}

fn project_of<'a>(projects: &'a [Project], workspace: &Workspace) -> Option<&'a Project> {
    projects
        .iter()
        .find(|project| project.root() == workspace.project)
}

/// The tasks `workspace` holds that `project` lists.
fn tasks_of<'a>(workspace: &Workspace, project: &'a Project) -> Vec<&'a Task> {
    workspace
        .tasks
        .iter()
        .filter_map(|key| project.tasks.iter().find(|task| task.key == *key))
        .collect()
}

/// The task a question is about: the one marked asking, else the only one left.
fn asking<'a>(tasks: &[&'a Task]) -> Option<&'a TaskKey> {
    let mut open = tasks.iter().filter(|task| Urgency::of_task(task).is_some());
    let only = open.next().filter(|_| open.next().is_none());
    tasks
        .iter()
        .find(|task| task.mark == Some(Mark::Asking))
        .or(only)
        .map(|task| &task.key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{SessionId, TaskId};

    /// W1 codes #7 in the job of session `s1`.
    const JOURNAL: &str = r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-code #7","project":"/repo"}
{"event":"job","ws":"W1","job":"s1"}
{"event":"claim","ws":"W1","task":7}"#;

    fn project(state: TaskState, status: SessionStatus) -> Project {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(TaskKey::Number(TaskId(7)), "Add login", state)];
        project.sessions = vec![Session {
            id: SessionId("s1".to_owned()),
            status,
            ..Session::sample()
        }];
        project
    }

    #[test]
    fn a_workspace_is_finished_once_its_tasks_are_closed_and_it_idles() {
        let workspaces = Workspaces::fold(JOURNAL);
        let finished = |state, status| workspaces.finished(&project(state, status)).len();
        assert_eq!(finished(TaskState::Done, SessionStatus::Idle), 1);
        assert_eq!(finished(TaskState::Canceled, SessionStatus::Idle), 1);
        assert_eq!(finished(TaskState::Done, SessionStatus::Running), 0);
        assert_eq!(finished(TaskState::ToTest, SessionStatus::Idle), 0);
    }

    #[test]
    fn a_task_the_project_does_not_list_keeps_its_workspace() {
        let workspaces = Workspaces::fold(JOURNAL);
        assert_eq!(workspaces.finished(&Project::new("/repo")), []);
    }

    /// Whether W1, at rest, leaves to the archive once `lines` follow its journal, #7 listed no
    /// more.
    fn leaves_after(lines: &[&str]) -> bool {
        let journal = [&[JOURNAL], lines].concat().join("\n");
        let mut project = project(TaskState::Todo, SessionStatus::Idle);
        project.tasks.clear();
        !Workspaces::fold(&journal).finished(&project).is_empty()
    }

    const CANCELED: &str = r#"{"event":"state","task":7,"to":"canceled","project":"/repo"}"#;
    const BACK_TO_DO: &str = r#"{"event":"state","task":7,"to":"todo","project":"/repo"}"#;
    const RESTORING: &str = r#"{"event":"restoring","task":7,"project":"/repo"}"#;

    #[test]
    fn a_canceled_task_the_project_lists_no_more_lets_its_workspace_go() {
        assert!(leaves_after(&[CANCELED]));
        assert!(!leaves_after(&[CANCELED, BACK_TO_DO]));
        let twin = r#"{"event":"state","task":7,"to":"canceled","project":"/other"}"#;
        assert!(!leaves_after(&[twin]));
    }

    #[test]
    fn a_task_being_put_back_keeps_its_workspace_until_it_is() {
        assert!(!leaves_after(&[CANCELED, RESTORING]));
        assert!(!leaves_after(&[RESTORING, CANCELED]), "`u` before the cancel landed");
        assert!(leaves_after(&[RESTORING, CANCELED, BACK_TO_DO, CANCELED]));
        let refused = r#"{"event":"restore-refused","task":7,"project":"/repo"}"#;
        assert!(leaves_after(&[CANCELED, RESTORING, refused]));
    }

    #[test]
    fn a_task_asked_back_takes_its_workspace_out_of_the_archive() {
        let archive = r#"{"event":"archive","ws":"W1"}"#;
        let journal = [JOURNAL, CANCELED, archive, RESTORING].join("\n");
        let workspaces = Workspaces::fold(&journal);
        assert!(workspaces.iter().all(|workspace| !workspace.archived));
    }

    #[test]
    fn a_dropped_request_left_without_a_task_is_listed_nowhere() {
        let launch = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"job","ws":"W1","job":"s1"}"#;
        let workspaces = Workspaces::fold(launch);
        let projects = [project(TaskState::Todo, SessionStatus::Idle)];
        assert_eq!(workspaces.inbox(&projects, |_| false).len(), 1);
        assert_eq!(workspaces.inbox(&projects, |_| true), []);
    }
}
