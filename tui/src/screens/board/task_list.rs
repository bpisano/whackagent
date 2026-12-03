use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Rect},
    widgets::Widget,
};

use super::super::state_badge;
use crate::{
    components::{Badge, Row, SprintBracket},
    domain::{Project, Session, Task, TaskState},
    theme::{Tone, glyphs},
};

/// One block of the list: a row, or a sprint bracket around its rows.
enum Entry<'a> {
    Session(&'a Session),
    Task(&'a Task),
    Sprint(&'a str, Vec<&'a Task>),
}

impl Entry<'_> {
    fn height(&self) -> u16 {
        match self {
            Self::Session(_) | Self::Task(_) => 1,
            Self::Sprint(_, tasks) => u16::try_from(tasks.len())
                .unwrap_or(u16::MAX)
                .saturating_add(2),
        }
    }
}

/// A project's sessions that wait on something, then its tasks, sprints bracketed.
#[derive(Debug, Clone, Copy)]
pub struct TaskList<'a> {
    project: &'a Project,
}

impl<'a> TaskList<'a> {
    /// The list of `project`.
    #[must_use]
    pub const fn new(project: &'a Project) -> Self {
        Self { project }
    }

    fn entries(self) -> Vec<Entry<'a>> {
        let mut tasks: Vec<&Task> = self.project.tasks.iter().collect();
        tasks.sort_by_key(|task| step(task.state));
        let mut entries: Vec<Entry> = self
            .project
            .sessions
            .iter()
            .filter(|session| state_badge::of_session(session.status).is_some())
            .map(Entry::Session)
            .collect();
        entries.extend(
            tasks
                .iter()
                .filter(|task| task.sprint.is_none())
                .map(|task| Entry::Task(task)),
        );
        for task in tasks.iter().filter(|task| task.sprint.is_some()) {
            let name = task.sprint.as_deref().unwrap_or_default();
            let bracket = entries.iter_mut().find_map(|entry| match entry {
                Entry::Sprint(sprint, rows) if *sprint == name => Some(rows),
                Entry::Session(_) | Entry::Task(_) | Entry::Sprint(..) => None,
            });
            match bracket {
                Some(rows) => rows.push(task),
                None => entries.push(Entry::Sprint(name, vec![task])),
            }
        }
        entries
    }
}

impl Widget for TaskList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut entries = self.entries();
        let mut used = 0_u16;
        entries.retain(|entry| {
            used = used.saturating_add(entry.height());
            used <= area.height
        });
        let slots = Layout::vertical(
            entries
                .iter()
                .map(|entry| Constraint::Length(entry.height())),
        )
        .flex(Flex::Start)
        .split(area);
        for (entry, slot) in entries.iter().zip(slots.iter()) {
            match entry {
                Entry::Session(session) => session_row(session).render(*slot, buf),
                Entry::Task(task) => TaskRow::new(task).render(*slot, buf),
                Entry::Sprint(name, tasks) => {
                    SprintBracket::new(name).render(*slot, buf);
                    let inner = SprintBracket::inner(*slot);
                    let rows =
                        Layout::vertical(tasks.iter().map(|_| Constraint::Length(1))).split(inner);
                    for (task, row) in tasks.iter().zip(rows.iter()) {
                        TaskRow::new(task).render(*row, buf);
                    }
                }
            }
        }
    }
}

fn session_row(session: &Session) -> Row<'_> {
    let icon = state_badge::of_session(session.status).unwrap_or(state_badge::READY);
    Row::new(icon, &session.title)
}

/// One task: its glyph, number, title and blockers.
struct TaskRow<'a> {
    task: &'a Task,
    reference: Option<String>,
}

impl<'a> TaskRow<'a> {
    fn new(task: &'a Task) -> Self {
        Self {
            task,
            reference: task.id().map(|id| id.to_string()),
        }
    }
}

impl Widget for TaskRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let blockers: Vec<Badge> = self
            .task
            .blockers
            .iter()
            .map(|blocker| Badge::new(blocker, Tone::Dim).with_symbol(glyphs::BLOCKER))
            .collect();
        let row =
            Row::new(state_badge::of_task(self.task), &self.task.title).with_badges(&blockers);
        match &self.reference {
            Some(reference) => row.with_reference(reference).render(area, buf),
            None => row.render(area, buf),
        }
    }
}

/// Closest to the end first: what waits on the user tops the list.
const fn step(state: TaskState) -> u8 {
    match state {
        TaskState::ToClose => 0,
        TaskState::ToTest => 1,
        TaskState::Coding | TaskState::Grilling => 2,
        TaskState::Todo => 3,
        TaskState::Draft => 4,
        TaskState::Done | TaskState::Canceled => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{SessionStatus, TaskId, TaskKey};
    use ratatui::{Terminal, backend::TestBackend};

    fn project() -> Project {
        let mut project = Project::new("/repo");
        project.sessions = vec![
            Session {
                status: SessionStatus::Question,
                title: "On garde le cache ?".to_owned(),
                ..Session::sample()
            },
            Session {
                status: SessionStatus::Idle,
                ..Session::sample()
            },
        ];
        project.tasks = vec![
            Task::new(
                TaskKey::Slug("add-login".to_owned()),
                "Add Apple login",
                TaskState::Draft,
            ),
            Task {
                sprint: Some("TUI".to_owned()),
                ..Task::new(
                    TaskKey::Number(TaskId(10)),
                    "Add task collection",
                    TaskState::ToTest,
                )
            },
            Task {
                sprint: Some("TUI".to_owned()),
                blockers: vec!["#10".to_owned()],
                ..Task::new(
                    TaskKey::Number(TaskId(11)),
                    "Show the board",
                    TaskState::Todo,
                )
            },
        ];
        project
    }

    #[test]
    fn lists_sessions_then_tasks_then_sprints() -> anyhow::Result<()> {
        let mut terminal = Terminal::new(TestBackend::new(40, 7))?;
        let project = project();
        terminal.draw(|frame| frame.render_widget(TaskList::new(&project), frame.area()))?;
        insta::assert_snapshot!(terminal.backend());
        assert_eq!(
            terminal.backend().buffer()[(2, 0)].fg,
            crate::theme::colors::QUESTION
        );
        Ok(())
    }

    #[test]
    fn leaves_out_what_does_not_fit() -> anyhow::Result<()> {
        let mut terminal = Terminal::new(TestBackend::new(40, 3))?;
        let project = project();
        terminal.draw(|frame| frame.render_widget(TaskList::new(&project), frame.area()))?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }
}
