//! One workspace as its view shows it: its tasks, then its timeline, newest first, each entry
//! with the conversation it ran in and what Claude asked there.

use std::{borrow::Cow, collections::HashSet, path::Path, time::SystemTime};

use super::{TimelineEntry, Workspace, WorkspaceId, Workspaces};
use crate::domain::{
    AskedQuestion, JobId, PrState, Project, Session, SessionStatus, Task, TaskKey, TaskState,
};

/// What an entry of the view's timeline tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntrySource<'a> {
    /// One command run of the journal.
    Run(&'a TimelineEntry),
    /// A pull request merged outside Claude.
    Merged(u32),
}

/// What an entry of a workspace's timeline is known by, wherever newer entries push it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryId {
    /// The run at this line of the workspace's timeline, counted from its first.
    Run(usize),
    /// The merge of this pull request.
    Merged(u32),
}

/// A task under an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewTask<'a> {
    /// Which task.
    pub key: TaskKey,
    /// Its title, empty once the project lists it no more.
    pub title: &'a str,
    /// The states it went through, in order.
    pub path: Vec<TaskState>,
    /// Whether the entry created it.
    pub created: bool,
}

/// One entry of the view's timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewEntry<'a> {
    /// What it is known by.
    pub id: EntryId,
    /// What happened.
    pub source: EntrySource<'a>,
    /// The conversation it ran in, none once no sync lists it.
    pub session: Option<&'a Session>,
    /// The tasks it worked on.
    pub tasks: Vec<ViewTask<'a>>,
    /// What Claude asked while it ran, oldest first.
    pub questions: Vec<&'a AskedQuestion>,
}

/// One workspace, read beside its project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceView<'a> {
    /// The workspace.
    pub workspace: &'a Workspace,
    /// Its project.
    pub project: &'a Project,
    /// Its session's title, else its command, else its first task's title, else its id.
    pub title: Cow<'a, str>,
    /// The tasks it holds, in the order they joined.
    pub tasks: Vec<&'a Task>,
    /// Its timeline, newest first.
    pub entries: Vec<ViewEntry<'a>>,
}

impl Workspaces {
    /// The workspace the conversation of `session` shows: the one its job runs, else the one
    /// launched on it, absorbed ones standing for the one that absorbed them.
    #[must_use]
    pub fn of_session<'a>(&'a self, session: &'a Session) -> Option<&'a WorkspaceId> {
        self.workspace_of_job(&session.job_id())
            .or_else(|| {
                self.iter()
                    .find(|workspace| workspace.session.as_ref() == Some(&session.id))
                    .map(|workspace| &workspace.id)
            })
            .map(|id| self.resolve(id))
    }

    /// The workspace `id` beside its project among `projects`, none when neither is known.
    #[must_use]
    pub fn view<'a>(
        &'a self,
        id: &WorkspaceId,
        projects: &'a [Project],
    ) -> Option<WorkspaceView<'a>> {
        let workspace = self.get(id)?;
        let project = projects
            .iter()
            .find(|project| project.root() == workspace.project)?;
        let tasks: Vec<&Task> = workspace
            .tasks
            .iter()
            .filter_map(|key| task_of(project, key))
            .collect();
        let title = match self.own_session(&workspace.id, &project.sessions) {
            Some(session) => project.session_title(session),
            None if !workspace.command.is_empty() => Cow::Borrowed(workspace.command.as_str()),
            None => Cow::Borrowed(
                tasks
                    .first()
                    .map_or(workspace.id.0.as_str(), |task| task.title.as_str()),
            ),
        };
        Some(WorkspaceView {
            workspace,
            project,
            title,
            tasks,
            entries: self.entries(workspace, project),
        })
    }

    /// The conversation of the workspace holding the task `task` of `project`, among
    /// `sessions`: where ↵ on the task leads.
    #[must_use]
    pub fn session_of_task<'a>(
        &self,
        project: &Path,
        task: &TaskKey,
        sessions: &'a [Session],
    ) -> Option<&'a Session> {
        let holder = self.resolve(self.holder(project, task)?);
        self.own_session(holder, sessions)
    }

    /// The conversation the workspace `id` is named after, among `sessions`: its own over an
    /// absorbed one, a live one over an idle one, then the latest.
    pub(super) fn own_session<'a>(&self, id: &WorkspaceId, sessions: &'a [Session]) -> Option<&'a Session> {
        sessions
            .iter()
            .filter(|session| session.parent.is_none())
            .filter(|session| self.of_session(session) == Some(id))
            .max_by_key(|session| {
                (
                    self.workspace_of_job(&session.job_id()) == Some(id),
                    session.status != SessionStatus::Idle,
                    session.last_active,
                )
            })
    }

    /// The runs of `workspace` and the merges made outside them, newest first.
    fn entries<'a>(&'a self, workspace: &'a Workspace, project: &'a Project) -> Vec<ViewEntry<'a>> {
        // A resumed conversation carries the questions already asked: each shows once, under
        // the oldest entry.
        let mut asked: HashSet<(&str, SystemTime)> = HashSet::new();
        let mut entries: Vec<(Option<SystemTime>, ViewEntry<'a>)> = workspace
            .timeline
            .iter()
            .enumerate()
            .map(|(line, run)| {
                // A reopened conversation is the absorbed workspace's: only what it asks from
                // then on is this entry's.
                let (jobs, since): (Vec<&JobId>, _) = match &run.resumed {
                    Some(from) => (
                        self.get(from)
                            .into_iter()
                            .flat_map(|from| &from.timeline)
                            .flat_map(|run| &run.jobs)
                            .collect(),
                        run.at,
                    ),
                    None => (run.jobs.iter().collect(), None),
                };
                // Several commands can run in one conversation: what it asks once the next one
                // is sent is that one's.
                let until = workspace.timeline[line + 1..]
                    .iter()
                    .find(|next| next.jobs.iter().any(|job| jobs.contains(&job)))
                    .and_then(|next| next.at);
                let sessions: Vec<&Session> = jobs
                    .iter()
                    .filter_map(|job| session_of(project, |session| session.job_id() == **job))
                    .collect();
                let mut questions: Vec<&AskedQuestion> = sessions
                    .iter()
                    .flat_map(|session| &session.asked)
                    .filter(|question| since.is_none_or(|since| question.at >= since))
                    .filter(|question| until.is_none_or(|until| question.at < until))
                    .filter(|question| asked.insert((&question.question, question.at)))
                    .collect();
                questions.sort_by_key(|question| question.at);
                let session = sessions.last().copied().or_else(|| {
                    let id = run.session.as_ref()?;
                    session_of(project, |session| session.id == *id)
                });
                let tasks = run
                    .tasks
                    .iter()
                    .map(|listed| ViewTask {
                        key: listed.task.clone(),
                        title: title_of(project, &listed.task),
                        path: listed.path.clone(),
                        created: listed.created,
                    })
                    .collect();
                let entry = ViewEntry {
                    id: EntryId::Run(line),
                    source: EntrySource::Run(run),
                    session,
                    tasks,
                    questions,
                };
                (run.at, entry)
            })
            .collect();
        entries.extend(merges(workspace, project));
        // Stable: runs the journal doesn't date keep their order.
        entries.sort_by_key(|(at, _)| *at);
        entries.into_iter().rev().map(|(_, entry)| entry).collect()
    }
}

/// One entry per pull request of the tasks of `workspace` merged with none of its runs moving
/// its task to done: each task goes from its last known state, else to close, to done.
fn merges<'a>(
    workspace: &'a Workspace,
    project: &'a Project,
) -> Vec<(Option<SystemTime>, ViewEntry<'a>)> {
    let mut merges: Vec<(Option<SystemTime>, ViewEntry<'a>)> = Vec::new();
    for task in workspace
        .tasks
        .iter()
        .filter_map(|key| task_of(project, key))
    {
        let Some(pr) = task.pr.as_ref().filter(|pr| pr.state == PrState::Merged) else {
            continue;
        };
        let Some(merged_at) = pr.merged_at else {
            continue;
        };
        let states = || {
            workspace
                .timeline
                .iter()
                .flat_map(|run| &run.tasks)
                .filter(|listed| listed.task == task.key)
                .flat_map(|listed| &listed.path)
        };
        if states().any(|state| *state == TaskState::Done) {
            continue;
        }
        let from = states().last().copied().unwrap_or(TaskState::ToClose);
        let moved = ViewTask {
            key: task.key.clone(),
            title: &task.title,
            path: vec![from, TaskState::Done],
            created: false,
        };
        let same = merges
            .iter_mut()
            .find(|(_, entry)| entry.source == EntrySource::Merged(pr.number));
        match same {
            Some((_, entry)) => entry.tasks.push(moved),
            None => merges.push((
                Some(merged_at),
                ViewEntry {
                    id: EntryId::Merged(pr.number),
                    source: EntrySource::Merged(pr.number),
                    session: None,
                    tasks: vec![moved],
                    questions: Vec::new(),
                },
            )),
        }
    }
    merges
}

/// The conversation of `project` that `is` picks, an agent never.
fn session_of(project: &Project, is: impl Fn(&Session) -> bool) -> Option<&Session> {
    project
        .sessions
        .iter()
        .find(|session| session.parent.is_none() && is(session))
}

fn task_of<'a>(project: &'a Project, key: &TaskKey) -> Option<&'a Task> {
    project.tasks.iter().find(|task| task.key == *key)
}

fn title_of<'a>(project: &'a Project, key: &TaskKey) -> &'a str {
    task_of(project, key).map_or("", |task| task.title.as_str())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use anyhow::Context;

    use super::*;
    use crate::domain::{PullRequest, SessionId, TaskId};

    /// W1 codes #199 in the job of session `s1`.
    const RUN: &str = r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-code #199","project":"/repo","at":60}
{"event":"job","ws":"W1","job":"s1"}
{"event":"claim","ws":"W1","task":199,"from":"todo","to":"coding"}
{"event":"state","ws":"W1","task":199,"from":"coding","to":"to-test"}"#;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn key(number: u32) -> TaskKey {
        TaskKey::Number(TaskId(number))
    }

    fn asked(question: &str, seconds: u64) -> AskedQuestion {
        AskedQuestion {
            question: question.to_owned(),
            answer: None,
            at: at(seconds),
        }
    }

    fn session(id: &str, asked: Vec<AskedQuestion>) -> Session {
        Session {
            id: SessionId(id.to_owned()),
            asked,
            ..Session::sample()
        }
    }

    fn project(state: TaskState) -> Project {
        let mut project = Project::new("/repo");
        project.tasks = vec![Task::new(key(199), "Show timeline", state)];
        project.sessions = vec![session("s1", vec![asked("Keep it?", 70)])];
        project
    }

    fn id(ws: &str) -> WorkspaceId {
        WorkspaceId(ws.to_owned())
    }

    #[test]
    fn a_run_shows_its_tasks_their_states_and_its_questions() -> anyhow::Result<()> {
        let workspaces = Workspaces::fold(RUN);
        let projects = [project(TaskState::ToTest)];
        let view = workspaces.view(&id("W1"), &projects).context("no view")?;
        assert_eq!(view.title, "Add Apple login");
        assert_eq!(view.tasks.len(), 1);
        assert_eq!(view.entries.len(), 1);
        assert_eq!(
            view.entries[0].tasks[0].path,
            [TaskState::Todo, TaskState::Coding, TaskState::ToTest]
        );
        assert_eq!(view.entries[0].tasks[0].title, "Show timeline");
        assert_eq!(view.entries[0].questions, [&asked("Keep it?", 70)]);
        Ok(())
    }

    #[test]
    fn each_command_of_one_conversation_shows_its_own_questions() -> anyhow::Result<()> {
        let close = r#"{"event":"launch","ws":"W1","command":"/wa-close #199","project":"/repo","at":120}
{"event":"job","ws":"W1","job":"s1"}"#;
        let workspaces = Workspaces::fold(&format!("{RUN}\n{close}"));
        let mut project = project(TaskState::ToTest);
        project.sessions = vec![session("s1", vec![asked("Where?", 70), asked("Merge?", 130)])];
        let projects = [project];
        let view = workspaces.view(&id("W1"), &projects).context("no view")?;
        let questions: Vec<Vec<&str>> = view
            .entries
            .iter()
            .map(|entry| {
                let questions = entry.questions.iter();
                questions.map(|asked| asked.question.as_str()).collect()
            })
            .collect();
        assert_eq!(questions, [["Merge?"], ["Where?"]]);
        Ok(())
    }

    #[test]
    fn a_pull_request_merged_outside_claude_gets_its_own_entry() -> anyhow::Result<()> {
        let workspaces = Workspaces::fold(RUN);
        let mut merged = project(TaskState::Done);
        merged.tasks[0].pr = Some(PullRequest {
            number: 210,
            state: PrState::Merged,
            url: String::new(),
            merged_at: Some(at(90)),
            head: String::new(),
            base: String::new(),
        });
        let projects = [merged];
        let view = workspaces.view(&id("W1"), &projects).context("no view")?;
        assert_eq!(view.entries[0].source, EntrySource::Merged(210));
        assert_eq!(
            view.entries[0].tasks[0].path,
            [TaskState::ToTest, TaskState::Done]
        );
        assert_eq!(view.entries.len(), 2);

        let closed = format!(
            "{RUN}\n{}",
            r#"{"event":"state","ws":"W1","task":199,"from":"to-test","to":"done"}"#
        );
        let workspaces = Workspaces::fold(&closed);
        let view = workspaces.view(&id("W1"), &projects).context("no view")?;
        assert_eq!(view.entries.len(), 1);
        Ok(())
    }

    #[test]
    fn a_reopened_absorbed_conversation_gives_its_later_questions_to_the_reprise()
    -> anyhow::Result<()> {
        let journal = format!(
            "{RUN}\n{}",
            r#"{"event":"launch","ws":"W2","command":"/wa-close #199","project":"/repo","at":100}
{"event":"move","task":199,"from":"W1","to":"W2"}
{"event":"absorb","ws":"W1","into":"W2"}
{"event":"resume","ws":"W2","from":"W1","at":200}"#
        );
        let workspaces = Workspaces::fold(&journal);
        let mut reopened = project(TaskState::ToTest);
        reopened.sessions = vec![session(
            "s1",
            vec![asked("Keep it?", 70), asked("And now?", 210)],
        )];
        let projects = [reopened];
        assert_eq!(
            workspaces.of_session(&projects[0].sessions[0]),
            Some(&id("W2"))
        );
        let view = workspaces.view(&id("W2"), &projects).context("no view")?;
        assert_eq!(view.entries[0].questions, [&asked("And now?", 210)]);
        assert_eq!(view.entries[0].session, Some(&projects[0].sessions[0]));
        Ok(())
    }
}
