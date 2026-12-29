use std::path::PathBuf;

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};

mod workspace_row;

use workspace_row::WorkspaceRow;

use super::board::{self, NEW_CONVERSATION};
use crate::{
    actions::Action,
    app::{App, Focus, Msg, NO_SESSION_KNOWN, ONE_PROJECT_ONLY, PanelRow, Purpose, Search},
    components::{Emphasis, EmptyState, Found, List, ListLine, ListMove, Panel, Row, Scroll, wrap},
    domain::{
        InboxGroup, InboxWorkspace, NextStep, PlanStep, Project, Task, TaskKey, TaskState,
        WorkspaceId,
    },
    domain_components::{
        plan_step::{self, PlanStepRow, Stage},
        state_badge,
    },
    theme::{Tone, colors, glyphs, spacing},
};

const TITLE: &str = "Inbox";
const EMPTY: EmptyState = EmptyState::new("Inbox vide.").with_next(NEW_CONVERSATION);
const LOADING: EmptyState = EmptyState::new("Chargement de l'inbox…");
/// Where what a workspace holds starts: under its title, past its icon.
const DETAIL_INDENT: u16 = 1 + spacing::ICON_GAP;
/// Where a step of a task's plan starts: its tree guide under the task's reference.
const STEP_INDENT: u16 = DETAIL_INDENT + 1 + spacing::WORD_GAP;
/// Where a task's question starts: under the task's reference.
const QUESTION_INDENT: u16 = DETAIL_INDENT + 1 + spacing::WORD_GAP;
/// Lines of a question shown before it is cut.
const QUESTION_LINES: usize = 3;
/// Lines the empty inbox takes: its reason, a gap, its key.
const EMPTY_HEIGHT: u16 = 2 + spacing::SECTION_GAP;

/// One line of the inbox: a workspace's title, a task it holds, a step of the task's plan, a
/// line of its question, or a blank line.
#[derive(Debug, Clone)]
enum Entry<'a> {
    Gap,
    Workspace(&'a InboxWorkspace<'a>),
    Task(&'a InboxWorkspace<'a>, &'a Task),
    /// A step of the plan of a task coded, weighing as much as its workspace's `group`, the
    /// `last` one closing its tree guide.
    Step {
        task: &'a Task,
        step: &'a PlanStep,
        stage: Stage,
        last: bool,
        group: InboxGroup,
    },
    /// A line of a question, `indent` cells in.
    Question {
        indent: u16,
        text: String,
    },
}

/// What the inbox does with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelKey {
    /// The inbox takes the key, asking for this message if any.
    Taken(Option<Msg>),
    /// The inbox leaves the key to the board.
    Passed,
}

/// The tasks the inbox's keys act on.
enum Targets<'a> {
    /// None: no task is picked, the cursor is on a workspace or a closed task.
    Nothing,
    /// These tasks of this project.
    In(&'a Project, Vec<TaskKey>),
    /// Tasks picked in several projects.
    SeveralProjects,
}

/// Every project's workspaces not archived: those asking for an action first, then the running
/// ones, then the rest, two blank lines between two groups. Each shows the tasks it holds, its
/// question under the task it is about.
///
/// Drawn as a [`StatefulWidget`], it scrolls from where it was, only to keep the cursor clear of
/// the edges.
#[derive(Debug, Clone, Copy)]
pub struct Inbox<'a> {
    app: &'a App,
}

impl<'a> Inbox<'a> {
    /// The inbox of `app`.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// What the inbox does with `key` while it has the focus. `x` archives the picked
    /// workspaces, else cancels the picked tasks, else acts on the cursor's: archives its
    /// workspace, cancels its task. `m`, `⇥` and `s` act on the picked tasks, else the cursor's,
    /// `R` and `o` on the cursor's alone, all in that task's own project. `↵` on a task opens its
    /// workspace on it.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> PanelKey {
        let workspaces = self.app.inbox();
        // Its questions' lines don't count for the keys: only rows and blank lines do.
        let entries = entries(&workspaces, 0);
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = self.cursor(&rows);
        if let Some(to) = ListMove::from_key(key) {
            let moved = cursor
                .and_then(|cursor| list(&entries).moved(cursor, to).cloned())
                .map(Msg::SelectPanel);
            return PanelKey::Taken(match to {
                ListMove::Up => Some(moved.unwrap_or(Msg::Focus(Focus::Projects))),
                ListMove::Down | ListMove::SectionUp | ListMove::SectionDown => moved,
            });
        }
        let under = workspaces
            .iter()
            .find(|listed| cursor == Some(&panel_row(listed)));
        if let (KeyCode::Enter, Some(PanelRow::Task(root, key))) = (key.code, cursor) {
            let session = workspaces
                .iter()
                .filter(|listed| listed.project.root() == root)
                .find(|listed| listed.tasks.iter().any(|task| task.key == *key))
                .and_then(|listed| listed.session);
            return PanelKey::Taken(Some(session.map_or_else(
                || Msg::OpenIn(root.clone(), key.clone()),
                |session| Msg::OpenSessionOn(session.id.clone(), key.clone()),
            )));
        }
        let id = under.map(|listed| &listed.workspace.id);
        let picked = self.app.picked_workspaces();
        let msg = match key.code {
            KeyCode::Left | KeyCode::Char('h') => Some(Msg::Focus(Focus::Board)),
            KeyCode::Right | KeyCode::Char('l') => None,
            KeyCode::Enter => under.map(|listed| {
                listed.session.map_or_else(
                    || Msg::ActionFailed(NO_SESSION_KNOWN.to_owned()),
                    |session| Msg::OpenSession(session.id.clone()),
                )
            }),
            KeyCode::Char(' ') => cursor.map(|row| match row {
                PanelRow::Workspace(id) => Msg::ToggleWorkspaceSelection(id.clone()),
                PanelRow::Task(root, key) => Msg::ToggleTaskSelection(root.clone(), key.clone()),
            }),
            KeyCode::Esc if !picked.is_empty() => Some(Msg::ClearWorkspaceSelection),
            KeyCode::Esc if self.app.picked_tasks() > 0 => Some(Msg::ClearPicks),
            KeyCode::Char('x') if id.is_some() && !picked.is_empty() => {
                Some(Msg::ArchiveWorkspaces(picked.iter().cloned().collect()))
            }
            KeyCode::Char('x') if self.app.picked_tasks() > 0 => {
                self.cancel(self.app.picked_task_keys())
            }
            KeyCode::Char('m') if self.app.picked_tasks() > 0 => {
                Some(Msg::ShowMoveDialog(self.app.picked_task_keys()))
            }
            KeyCode::Char('m') => match cursor {
                Some(PanelRow::Task(root, key)) => {
                    Some(Msg::ShowMoveDialog(vec![(root.clone(), key.clone())]))
                }
                _ => None,
            },
            KeyCode::Char('x') => match cursor {
                Some(PanelRow::Task(root, key)) => self.cancel(vec![(root.clone(), key.clone())]),
                _ => id.map(|id| Msg::ArchiveWorkspaces(vec![id.clone()])),
            },
            KeyCode::Tab => self.run_next(cursor),
            KeyCode::Char('s') => self.ask_sprint(cursor),
            KeyCode::Char('o') => self.toggle_plan(cursor),
            KeyCode::Char('R') => self
                .release_at(cursor)
                .map(|(project, purpose)| Msg::OpenFieldIn(project.root().to_path_buf(), purpose)),
            _ => return PanelKey::Passed,
        };
        PanelKey::Taken(msg)
    }

    /// The project and the task of the row `cursor`, none on a workspace.
    fn task_at(self, cursor: Option<&PanelRow>) -> Option<(&'a Project, &'a Task)> {
        let PanelRow::Task(root, key) = cursor? else {
            return None;
        };
        let project = self.app.project_at(root)?;
        let task = project.tasks.iter().find(|task| task.key == *key)?;
        Some((project, task))
    }

    /// The picked tasks, else the live one at `cursor`. None while workspaces are picked.
    fn targets(self, cursor: Option<&PanelRow>) -> Targets<'a> {
        if !self.app.picked_workspaces().is_empty() {
            return Targets::Nothing;
        }
        let picked = self.app.picked_task_keys();
        let Some((root, _)) = picked.first() else {
            return self
                .task_at(cursor)
                .filter(|(_, task)| task.state.is_live())
                .map_or(Targets::Nothing, |(project, task)| {
                    Targets::In(project, vec![task.key.clone()])
                });
        };
        if picked.iter().any(|(other, _)| other != root) {
            return Targets::SeveralProjects;
        }
        self.app
            .project_at(root)
            .map_or(Targets::Nothing, |project| {
                Targets::In(project, picked.iter().map(|(_, key)| key.clone()).collect())
            })
    }

    /// `⇥`: the next step of the [`Self::targets`] in their project, its merges asked first.
    fn run_next(self, cursor: Option<&PanelRow>) -> Option<Msg> {
        match self.targets(cursor) {
            Targets::Nothing => None,
            Targets::SeveralProjects => Some(Msg::ActionFailed(ONE_PROJECT_ONLY.to_owned())),
            Targets::In(project, tasks) => {
                let step = board::next_step_of(project, &tasks)?;
                let root = project.root().to_path_buf();
                Some(if step.merges().is_empty() {
                    Msg::ActIn(root, Action::Next(step))
                } else {
                    Msg::OpenFieldIn(root, Purpose::Next(step))
                })
            }
        }
    }

    /// `s`: asks for the sprint of the [`Self::targets`] their project can change.
    fn ask_sprint(self, cursor: Option<&PanelRow>) -> Option<Msg> {
        match self.targets(cursor) {
            Targets::Nothing => None,
            Targets::SeveralProjects => Some(Msg::ActionFailed(ONE_PROJECT_ONLY.to_owned())),
            Targets::In(project, mut tasks) => {
                tasks.retain(|task| board::can_change(project, task));
                (!tasks.is_empty()).then(|| {
                    Msg::OpenFieldIn(project.root().to_path_buf(), Purpose::Sprint(tasks))
                })
            }
        }
    }

    /// `o`: the plan of the task at `cursor` whole on the board beside, while that board shows it.
    fn toggle_plan(self, cursor: Option<&PanelRow>) -> Option<Msg> {
        let (project, task) = self.task_at(cursor)?;
        let on_board = self.app.open_project().map(Project::root) == Some(project.root());
        (on_board && task.plan.is_some()).then(|| Msg::TogglePlan(task.key.clone()))
    }

    /// Releasing the lock of the task at `cursor`, in its project, when it can be.
    fn release_at(self, cursor: Option<&PanelRow>) -> Option<(&'a Project, Purpose)> {
        let (project, task) = self.task_at(cursor)?;
        Some((project, board::release_of(project, task)?))
    }

    /// `x` on tasks: cancels those of `tasks` their project can change.
    fn cancel(self, mut tasks: Vec<(PathBuf, TaskKey)>) -> Option<Msg> {
        tasks.retain(|(root, key)| {
            self.app
                .project_at(root)
                .is_some_and(|project| board::can_change(project, key))
        });
        (!tasks.is_empty()).then_some(Msg::Cancel(tasks))
    }

    /// What `⇥` runs, none when it runs nothing.
    pub(super) fn next_step(self) -> Option<NextStep> {
        match self.targets(self.cursor_row().as_ref()) {
            Targets::In(project, tasks) => board::next_step_of(project, &tasks),
            Targets::Nothing | Targets::SeveralProjects => None,
        }
    }

    /// The lock `R` releases, none when the cursor's can't be.
    pub(super) fn release(self) -> Option<Purpose> {
        self.release_at(self.cursor_row().as_ref())
            .map(|(_, purpose)| purpose)
    }

    /// The workspace the inbox lists first, none while it lists none.
    #[must_use]
    pub fn top_workspace(&self) -> Option<WorkspaceId> {
        self.app
            .inbox()
            .first()
            .map(|listed| listed.workspace.id.clone())
    }

    /// Its rows in reading order, each with whether `search` finds it: a workspace by its
    /// title, a task by its reference and title.
    pub(super) fn search_rows(self, search: &Search) -> Vec<(PanelRow, bool)> {
        let workspaces = self.app.inbox();
        entries(&workspaces, 0)
            .iter()
            .filter_map(|entry| {
                let found = match entry {
                    Entry::Workspace(listed) => search.finds(&listed.title),
                    Entry::Task(_, task) => search.finds_task(task),
                    _ => false,
                };
                row(entry).map(|row| (row, found))
            })
            .collect()
    }

    /// The row under the cursor, none while it lists none.
    pub(super) fn cursor_row(self) -> Option<PanelRow> {
        let workspaces = self.app.inbox();
        let rows: Vec<PanelRow> = entries(&workspaces, 0).iter().filter_map(row).collect();
        self.cursor(&rows).cloned()
    }

    /// The row under the cursor: the one picked while it is still listed, else the first.
    fn cursor(self, rows: &[PanelRow]) -> Option<&PanelRow> {
        let picked = self.app.panel_cursor();
        rows.iter()
            .find(|row| Some(*row) == picked)
            .or_else(|| rows.first())
    }

    /// How the title of the workspace `id` stands out while some are picked.
    fn emphasis(self, id: &WorkspaceId) -> Emphasis {
        let picked = self.app.picked_workspaces();
        if picked.is_empty() {
            Emphasis::Plain
        } else if picked.contains(id) {
            Emphasis::Marked
        } else {
            Emphasis::Muted
        }
    }

    /// How `task` of `listed` stands out while tasks are picked.
    fn task_emphasis(self, listed: &InboxWorkspace, task: &Task) -> Emphasis {
        if self.app.picked_tasks() == 0 {
            Emphasis::Plain
        } else if self.app.is_picked(listed.project.root(), &task.key) {
            Emphasis::Marked
        } else {
            Emphasis::Muted
        }
    }

    fn render_entry(self, entry: &Entry, selected: bool, area: Rect, buf: &mut Buffer) {
        let frame = self.app.frame();
        match entry {
            Entry::Workspace(listed) => {
                WorkspaceRow::new(listed, self.app.hue(listed.project).color(), frame)
                    .selected(selected)
                    .with_emphasis(self.emphasis(&listed.workspace.id))
                    .render(area, buf);
            }
            Entry::Task(listed, task) => {
                let emphasis = self.task_emphasis(listed, task);
                let row = TaskRow { task, selected, emphasis };
                row.render(frame, indented(area, DETAIL_INDENT), buf);
            }
            Entry::Step {
                task,
                step,
                stage,
                last,
                group,
            } => {
                let guide = if *last {
                    glyphs::TREE_LAST
                } else {
                    glyphs::TREE_BRANCH
                };
                PlanStepRow::new(step, *stage, plan_step::marker(task, frame), guide)
                    .at(*group)
                    .render(indented(area, STEP_INDENT), buf);
            }
            Entry::Question { indent, text } => Line::from(vec![
                Span::styled(glyphs::QUOTE, Tone::Faint),
                Span::raw(" "),
                Span::styled(text.as_str(), Style::new().fg(colors::SECONDARY)),
            ])
            .render(indented(area, *indent), buf),
            Entry::Gap => {}
        }
    }
}

impl StatefulWidget for Inbox<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        let panel = Panel::new(TITLE);
        panel.render(area, buf);
        let mut inner = panel.inner(area);
        if self.app.is_loading() {
            LOADING.render(inner, buf);
            return;
        }
        let workspaces = self.app.inbox();
        if workspaces.is_empty() {
            let [empty, _, rest] = Layout::vertical([
                Constraint::Length(EMPTY_HEIGHT),
                Constraint::Length(spacing::SECTION_GAP),
                Constraint::Fill(1),
            ])
            .areas(inner);
            EMPTY.render(empty, buf);
            inner = rest;
        }
        let entries = entries(&workspaces, inner.width);
        let rows: Vec<PanelRow> = entries.iter().filter_map(row).collect();
        let cursor = (self.app.focus() == Focus::Sessions)
            .then(|| self.cursor(&rows))
            .flatten();
        let is_cursor =
            |entry: &Entry| cursor.is_some_and(|cursor| row(entry).as_ref() == Some(cursor));
        let list = list(&entries);
        let mut page = list.page(inner);
        for (entry, y) in entries.iter().zip(0..) {
            let slot = Rect::new(inner.x, y, inner.width, 1);
            self.render_entry(entry, is_cursor(entry), slot, &mut page);
        }
        list.viewport(page, Vec::new(), cursor)
            .show(inner, buf, scroll);
        if let Some(search) = self.app.search().filter(|search| !search.query().is_empty()) {
            Found::new(search.query()).render(inner, buf);
        }
    }
}

/// The lines of `workspaces` on `width` columns: a blank line between two of a group, two
/// between groups. The archived ones a search found go last, a group of their own.
fn entries<'a>(workspaces: &'a [InboxWorkspace<'a>], width: u16) -> Vec<Entry<'a>> {
    let mut entries = Vec::new();
    let mut shown_group = None;
    for listed in workspaces {
        let group = (listed.workspace.archived, listed.urgency.group());
        if let Some(shown) = shown_group {
            entries.push(Entry::Gap);
            if shown != group {
                entries.push(Entry::Gap);
            }
        }
        shown_group = Some(group);
        entries.push(Entry::Workspace(listed));
        let question = |indent: u16| {
            listed.question.into_iter().flat_map(move |question| {
                let room = width.saturating_sub(indent + 1 + spacing::WORD_GAP);
                let lines = if room == 0 {
                    Vec::new()
                } else {
                    wrap(question.text, room, QUESTION_LINES)
                };
                lines
                    .into_iter()
                    .map(move |text| Entry::Question { indent, text })
            })
        };
        let asked = listed.question.and_then(|question| question.task);
        if asked.is_none() {
            entries.extend(question(DETAIL_INDENT));
        }
        for task in &listed.tasks {
            entries.push(Entry::Task(listed, task));
            entries.extend(steps(task, group.1));
            if asked == Some(&task.key) {
                entries.extend(question(QUESTION_INDENT));
            }
        }
    }
    entries
}

/// The steps left in the plan of `task` while a round codes it: the running one, then those
/// after it.
fn steps(task: &Task, group: InboxGroup) -> Vec<Entry<'_>> {
    let Some(plan) = &task.plan else {
        return Vec::new();
    };
    let shown: Vec<_> = plan_step::shown_steps(plan, false).collect();
    let last = shown.len().saturating_sub(1);
    shown
        .into_iter()
        .enumerate()
        .map(|(index, (step, stage))| Entry::Step {
            task,
            step,
            stage,
            last: index == last,
            group,
        })
        .collect()
}

/// A task under its workspace: whether the cursor stands on it, how it stands out among picks.
struct TaskRow<'a> {
    task: &'a Task,
    selected: bool,
    emphasis: Emphasis,
}

impl TaskRow<'_> {
    /// `○ #201 title`, dim once closed, `✓` or `✗` then, or while its board hasn't confirmed a
    /// change made here, spinning.
    fn render(self, frame: usize, area: Rect, buf: &mut Buffer) {
        let task = self.task;
        let (icon, tone) = match task.state {
            _ if task.pending.is_some() => (state_badge::pending(frame), Tone::Dim),
            TaskState::Done => (state_badge::FINISHED, Tone::Dim),
            TaskState::Canceled => (state_badge::CANCELED, Tone::Dim),
            _ => (state_badge::of_task(task, frame), Tone::Normal),
        };
        let reference = task.reference();
        let row = Row::new(icon, &task.title)
            .flush()
            .tight()
            .with_title_tone(tone)
            .with_emphasis(self.emphasis);
        let row = match &reference {
            Some(reference) => row.with_reference(reference),
            None => row,
        };
        let row = if self.selected { row.selected() } else { row };
        Widget::render(row, area, buf);
    }
}

fn indented(area: Rect, cells: u16) -> Rect {
    let [_, rest] = Layout::horizontal([Constraint::Length(cells), Constraint::Fill(1)]).areas(area);
    rest
}

/// The inbox line by line, its workspaces as sections: blank lines around them.
fn list(entries: &[Entry]) -> List<PanelRow> {
    List::new(
        entries
            .iter()
            .map(|entry| match (entry, row(entry)) {
                (Entry::Gap, _) => ListLine::Blank,
                (_, Some(row)) => ListLine::Row(row),
                (_, None) => ListLine::Text,
            })
            .collect(),
    )
}

/// The row the cursor stands on at `entry`: a workspace's title, or a task under it.
fn row(entry: &Entry) -> Option<PanelRow> {
    match entry {
        Entry::Workspace(listed) => Some(panel_row(listed)),
        Entry::Task(listed, task) => Some(PanelRow::Task(
            listed.project.root().to_path_buf(),
            task.key.clone(),
        )),
        _ => None,
    }
}

fn panel_row(listed: &InboxWorkspace) -> PanelRow {
    PanelRow::Workspace(listed.workspace.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Flow, Mode, TasksCursor, ConversationFocus, update},
        screens::ActiveScreen,
        domain::{
            Mark, Plan, Project, Session, SessionId, SessionStatus, TaskId, TaskKey, Workspaces,
        },
    };
    use ratatui::{Terminal, backend::TestBackend, buffer::Cell, crossterm::event::KeyModifiers};

    /// W15 an autopilot on #199 and #201, W16 on #42, W17 a grill of #31 at rest.
    const JOURNAL: &str = r#"{"event":"launch","ws":"W15","kind":"Code","command":"/wa-autopilot #199 #201","project":"/Users/me/Dev/whackagent"}
{"event":"job","ws":"W15","job":"auto"}
{"event":"claim","ws":"W15","task":199}
{"event":"claim","ws":"W15","task":201}
{"event":"launch","ws":"W16","kind":"Code","command":"/wa-code #42","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W16","task":42}"#;

    fn task(number: u32, title: &str, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, state)
    }

    fn session(job: &str, title: &str, status: SessionStatus) -> Session {
        Session {
            id: SessionId(job.to_owned()),
            title: title.to_owned(),
            status,
            ..Session::sample()
        }
    }

    fn app(tasks: Vec<Task>, sessions: Vec<Session>, journal: &str) -> App {
        let mut project = Project::new("/Users/me/Dev/whackagent");
        project.tasks = tasks;
        project.sessions = sessions;
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        app
    }

    /// W15 runs #199 and asks about #201, W16 left #42 to test.
    fn autopilot() -> App {
        let asking = Task {
            mark: Some(Mark::Asking),
            ..task(201, "Land lost inbox fixes", TaskState::Coding)
        };
        let question = Session {
            question: Some(
                "The 4 board snapshots moved. Regenerate them, or open the diffs first?".to_owned(),
            ),
            ..session("auto", "wa-autopilot #199-201", SessionStatus::Question)
        };
        app(
            vec![
                task(42, "Add workspace registry", TaskState::ToTest),
                task(199, "Cut TUI CPU usage", TaskState::Coding),
                asking,
            ],
            vec![question],
            JOURNAL,
        )
    }

    fn draw(app: &App, height: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(44, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(Inbox::new(app), frame.area(), &mut Scroll::default());
        })?;
        Ok(terminal.backend().clone())
    }

    fn press(app: &App, code: KeyCode) -> PanelKey {
        Inbox::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn line(backend: &TestBackend, y: u16) -> String {
        (0..backend.buffer().area.width)
            .map(|x| backend.buffer()[(x, y)].symbol())
            .collect()
    }

    fn text(backend: &TestBackend) -> String {
        (0..backend.buffer().area.height)
            .map(|y| line(backend, y) + "\n")
            .collect()
    }

    /// The first cell of `text` on any line, none when none shows it.
    fn cell<'b>(backend: &'b TestBackend, text: &str) -> Option<&'b Cell> {
        let buffer = backend.buffer();
        let width = buffer.area.width;
        (0..buffer.area.height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                text.chars()
                    .zip(x..width)
                    .filter(|&(letter, at)| buffer[(at, y)].symbol() == letter.to_string())
                    .count()
                    == text.chars().count()
            })
            .map(|at| &buffer[at])
    }

    fn id(ws: &str) -> WorkspaceId {
        WorkspaceId(ws.to_owned())
    }

    #[test]
    fn the_newest_action_comes_first_with_the_question_under_its_task() -> anyhow::Result<()> {
        let backend = draw(&autopilot(), 16)?;
        insta::assert_snapshot!(backend);
        let text = text(&backend);
        let at = |part: &str| text.find(part);
        assert!(at("/wa-code #42") < at("wa-autopilot #199-201"));
        assert!(at("#201 Land") < at("The 4 board"));
        assert!(at("The 4 board") < at("#199 Cut"));
        assert_eq!(
            cell(&backend, "The 4").map(|cell| cell.fg),
            Some(colors::SECONDARY)
        );
        assert_eq!(
            cell(&backend, glyphs::QUOTE).map(|cell| cell.fg),
            Some(colors::FAINT)
        );
        assert!(!text.contains("W15") && !text.contains("W16"));
        Ok(())
    }

    #[test]
    fn a_task_coded_alone_shows_its_plan_from_the_running_step() -> anyhow::Result<()> {
        let journal = r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-autopilot #42","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W1","task":42}"#;
        let step = |title: &str, done: bool| PlanStep {
            title: title.to_owned(),
            done,
        };
        let coded = Task {
            plan: Some(Plan {
                steps: vec![
                    step("Read the journal", true),
                    step("Show the plan", false),
                    step("Test it", false),
                ],
                current: Some(1),
            }),
            ..task(42, "Add plan progress", TaskState::Coding)
        };
        let backend = draw(&app(vec![coded], Vec::new(), journal), 8)?;
        let text = text(&backend);
        let line_of = |part: &str| text.lines().find(|line| line.contains(part)).unwrap_or("");
        assert!(!text.contains("Read the journal"));
        assert!(text.find("#42") < text.find("Show the plan"));
        assert!(text.find("Show the plan") < text.find("Test it"));
        assert!(line_of("Show the plan").contains(glyphs::TREE_BRANCH));
        assert!(line_of("Show the plan").contains(glyphs::PLAN_CURRENT));
        assert!(line_of("Test it").contains(glyphs::TREE_LAST));
        Ok(())
    }

    #[test]
    fn groups_go_two_blank_lines_apart_without_a_label() -> anyhow::Result<()> {
        let journal = r#"{"event":"launch","ws":"W1","command":"/wa-task","kind":"Grill","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W1","task":1}
{"event":"launch","ws":"W2","command":"/wa-close #2","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W2","task":2}
{"event":"launch","ws":"W3","command":"/wa-code #3","kind":"Code","project":"/Users/me/Dev/whackagent"}
{"event":"claim","ws":"W3","task":3}"#;
        let app = app(
            vec![
                task(1, "Grill me", TaskState::Todo),
                task(2, "Close me", TaskState::ToClose),
                task(3, "Code me", TaskState::Coding),
            ],
            Vec::new(),
            journal,
        );
        let backend = draw(&app, 16)?;
        insta::assert_snapshot!(backend);
        let text = text(&backend);
        for label in ["Action", "En cours", "En attente"] {
            assert!(!text.contains(label), "{label}");
        }
        assert!(text.contains(glyphs::GRILL));
        assert!(text.contains(glyphs::WORKSPACE_CODE));
        assert_eq!(
            cell(&backend, "/wa-task").map(|cell| cell.fg),
            Some(colors::FAINT)
        );
        Ok(())
    }

    #[test]
    fn a_conversation_at_work_shows_growing_dots_instead_of_its_icon() -> anyhow::Result<()> {
        let journal = r#"{"event":"launch","ws":"W1","kind":"Request","command":"","project":"/Users/me/Dev/whackagent"}
{"event":"job","ws":"W1","job":"req"}"#;
        let working = app(
            Vec::new(),
            vec![session("req", "Pics d'usage CPU", SessionStatus::Running)],
            journal,
        );
        let shown = text(&draw(&working, 6)?);
        assert!(shown.contains(glyphs::thinking(working.frame())), "{shown}");
        assert!(!shown.contains(glyphs::REQUEST), "{shown}");
        assert_ne!(glyphs::thinking(0), glyphs::thinking(4));
        let idle = app(
            Vec::new(),
            vec![session("req", "Pics d'usage CPU", SessionStatus::Idle)],
            journal,
        );
        let rested = text(&draw(&idle, 6)?);
        assert!(rested.contains(glyphs::REQUEST), "{rested}");
        Ok(())
    }

    #[test]
    fn enter_opens_the_session_of_the_workspace_under_the_cursor() {
        let mut app = autopilot();
        update(&mut app, Msg::SelectPanel(PanelRow::Workspace(id("W15"))));
        assert_eq!(
            press(&app, KeyCode::Enter),
            PanelKey::Taken(Some(Msg::OpenSession(SessionId("auto".to_owned()))))
        );
    }

    fn task_row(number: u32) -> PanelRow {
        PanelRow::Task(
            "/Users/me/Dev/whackagent".into(),
            TaskKey::Number(TaskId(number)),
        )
    }

    #[test]
    fn the_cursor_walks_the_tasks_and_braces_jump_workspace_to_workspace() {
        let app = autopilot();
        assert_eq!(
            press(&app, KeyCode::Down),
            PanelKey::Taken(Some(Msg::SelectPanel(task_row(42))))
        );
        assert_eq!(
            press(&app, KeyCode::Char('}')),
            PanelKey::Taken(Some(Msg::SelectPanel(PanelRow::Workspace(id("W15")))))
        );
        assert_eq!(
            press(&app, KeyCode::Up),
            PanelKey::Taken(Some(Msg::Focus(Focus::Projects)))
        );
    }

    #[test]
    fn esc_from_a_task_opened_in_the_inbox_puts_the_cursor_back_on_it() {
        let mut app = autopilot();
        let mut projects = app.projects().to_vec();
        projects[0].sessions[0].job = Some(SessionId("auto".to_owned()).job());
        update(&mut app, Msg::Projects(projects));
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::SelectPanel(task_row(201)));
        let PanelKey::Taken(Some(open)) = press(&app, KeyCode::Enter) else {
            panic!("↵ opens the workspace of #201");
        };
        assert_eq!(
            open,
            Msg::OpenSessionOn(SessionId("auto".to_owned()), TaskKey::Number(TaskId(201)))
        );
        update(&mut app, open);
        assert_eq!(app.mode(), Mode::Conversation);
        assert_eq!(app.conversation_focus(), ConversationFocus::Tasks);
        assert_eq!(
            app.tasks_cursor(),
            Some(&TasksCursor::Task(TaskKey::Number(TaskId(201))))
        );
        let esc = ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(esc, Some(Msg::Back));
        update(&mut app, Msg::Back);
        assert_eq!(app.mode(), Mode::Board);
        assert_eq!(app.focus(), Focus::Sessions);
        assert_eq!(app.panel_cursor(), Some(&task_row(201)));
    }

    #[test]
    fn x_archives_the_workspace_under_the_cursor_at_once() {
        let mut app = autopilot();
        let PanelKey::Taken(Some(msg)) = press(&app, KeyCode::Char('x')) else {
            panic!("x takes the workspace under the cursor");
        };
        assert_eq!(
            update(&mut app, msg),
            Flow::Journal(crate::domain::Reversible::Archive(vec![id("W16")]))
        );
        assert_eq!(Inbox::new(&app).top_workspace(), Some(id("W15")));
    }

    #[test]
    fn x_archives_every_picked_workspace() {
        let mut app = autopilot();
        for ws in ["W15", "W16"] {
            update(&mut app, Msg::ToggleWorkspaceSelection(id(ws)));
        }
        assert_eq!(
            press(&app, KeyCode::Char('x')),
            PanelKey::Taken(Some(Msg::ArchiveWorkspaces(vec![id("W15"), id("W16")])))
        );
    }

    #[test]
    fn x_leaves_a_task_its_board_cannot_change_alone() {
        let slug = TaskKey::Slug("add-login".to_owned());
        let mut project = Project::new("/repo");
        project.backend = crate::domain::Backend::Github;
        project.tasks = vec![Task::new(slug.clone(), "Add login", TaskState::Todo)];
        let mut app = App::new(vec![project]);
        let journal = r#"{"event":"launch","ws":"W1","project":"/repo"}
{"event":"claim","ws":"W1","task":"add-login"}"#;
        update(&mut app, Msg::Workspaces(Workspaces::fold(journal)));
        update(&mut app, Msg::SelectPanel(PanelRow::Task("/repo".into(), slug.clone())));
        assert_eq!(press(&app, KeyCode::Char('x')), PanelKey::Taken(None));
        update(&mut app, Msg::ToggleTaskSelection("/repo".into(), slug));
        assert_eq!(press(&app, KeyCode::Char('x')), PanelKey::Taken(None));
    }

    #[test]
    fn a_session_at_work_shows_dots_over_its_task_to_test_not_over_a_question()
    -> anyhow::Result<()> {
        let journal = r#"{"event":"launch","ws":"W1","project":"/Users/me/Dev/whackagent"}
{"event":"job","ws":"W1","job":"auto"}
{"event":"claim","ws":"W1","task":42}"#;
        let of = |task: Task| {
            let mut app = app(
                vec![task],
                vec![session("auto", "wa-autopilot", SessionStatus::Running)],
                journal,
            );
            update(&mut app, Msg::Progress(None));
            app
        };
        let working = of(task(42, "Add workspace registry", TaskState::ToTest));
        let titled = |app: &App| -> anyhow::Result<String> {
            let shown = text(&draw(app, 8)?);
            let of_workspace = |line: &&str| line.contains("wa-autopilot");
            Ok(shown.lines().find(of_workspace).unwrap_or_default().to_owned())
        };
        let shown = titled(&working)?;
        assert!(shown.contains(glyphs::thinking(working.frame())), "{shown}");
        assert!(working.is_animating());
        let asking = of(Task {
            mark: Some(Mark::Asking),
            ..task(42, "Add workspace registry", TaskState::Coding)
        });
        let shown = titled(&asking)?;
        assert!(shown.contains(glyphs::QUESTION), "{shown}");
        Ok(())
    }

    /// Presses `code` in the inbox of `app` and applies what it asks.
    fn apply(app: &mut App, code: KeyCode) {
        if let PanelKey::Taken(Some(msg)) = press(app, code) {
            update(app, msg);
        }
    }

    #[test]
    fn a_workspace_is_never_picked_beside_a_task() {
        let mut app = autopilot();
        update(&mut app, Msg::Focus(Focus::Sessions));
        update(&mut app, Msg::SelectPanel(task_row(42)));
        apply(&mut app, KeyCode::Char(' '));
        assert_eq!(app.picked_tasks(), 1);
        assert_eq!(app.panel_cursor(), Some(&task_row(42)), "espace never moves");
        update(&mut app, Msg::SelectPanel(PanelRow::Workspace(id("W15"))));
        apply(&mut app, KeyCode::Char(' '));
        assert!(app.picked_workspaces().is_empty());
        assert_eq!(app.notice(), Some("sélection : tâches seulement"));
        assert_eq!(app.panel_cursor(), Some(&PanelRow::Workspace(id("W15"))));
        update(&mut app, Msg::SelectPanel(task_row(199)));
        apply(&mut app, KeyCode::Char(' '));
        assert_eq!((app.picked_tasks(), app.notice()), (2, None));
        update(&mut app, Msg::SelectPanel(PanelRow::Workspace(id("W15"))));
        apply(&mut app, KeyCode::Char(' '));
        assert!(app.notice().is_some());
        apply(&mut app, KeyCode::Esc);
        assert_eq!((app.picked_tasks(), app.notice()), (0, None));
        apply(&mut app, KeyCode::Char(' '));
        assert_eq!(app.picked_workspaces().len(), 1);
        update(&mut app, Msg::SelectPanel(task_row(42)));
        apply(&mut app, KeyCode::Char(' '));
        assert_eq!(app.picked_tasks(), 0);
        assert_eq!(app.notice(), Some("sélection : workspaces seulement"));
    }

    #[test]
    fn says_it_is_empty_and_offers_n() -> anyhow::Result<()> {
        let backend = draw(&App::new(vec![Project::new("/repo")]), 6)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn n_starts_a_request_from_the_board() {
        assert_eq!(press(&autopilot(), KeyCode::Char('n')), PanelKey::Passed);
    }
}
