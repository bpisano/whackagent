use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

mod footer;
mod sections;
mod task_list;

use footer::Footer;
pub(super) use footer::{
    ADD_PROJECT, BROWSE_SHORTCUTS, CANCEL, CLEAR_SELECTION, HIDE, NEW_CONVERSATION, OPEN, PICK,
    PLAN, PROJECT, RELEASE, SEARCH_SHORTCUTS, SPRINT, TYPE_AGAIN, next_label,
};
use sections::{Offer, Sections};
use task_list::TaskList;

use super::{Inbox, ScreenState, prompt::Prompt, search};
use crate::{
    actions::{Action, INSTALL_STEPS},
    app::{App, BoardRow, Field, Focus, ImportMsg, Msg, Purpose, ReleaseMsg, Search, Side, JobProgress},
    components::{
        Badge, EmptyState, Found, ListMove, Muted, NavBar, Panel, Progress, Shortcut, Tab, TabBar,
        TabState,
    },
    domain::{Mark, NextStep, Project, Selection, SyncTrouble, Task, TaskKey},
    theme::{Tone, glyphs, spacing},
};

/// The nav bar's title while no other screen covers the board.
pub(super) const TITLE: &str = "whackagent";
const SYNC_LABEL: &str = "synchro";
const INSTALL_LABEL: &str = "Mise à jour";
/// The key installing a newer release, shown in its offer: `u` undoes.
pub(super) const INSTALL_KEY: char = 'U';

const EMPTY: EmptyState =
    EmptyState::new("Rien en cours.").with_next(Shortcut::new("n", "pour ouvrir une conversation"));
const NO_PROJECT: EmptyState = EmptyState::new("Aucun projet.").with_next(ADD_PROJECT);
const LOADING: EmptyState = EmptyState::new("Chargement des projets…");
/// `+`: opens the view adding a project.
const ADD: Msg = Msg::Import(ImportMsg::Open);
/// The key fetching every source now: `r` redoes.
pub(super) const REFRESH_KEY: &str = "ctrl+r";
const RETRY: Shortcut = Shortcut::new(REFRESH_KEY, "pour réessayer");

/// The open project's board, with the nav bar, the project tabs and the toolbar.
///
/// Drawn as a [`StatefulWidget`], it scrolls its lists from where they were and adds the PR
/// links it shows to the frame's.
#[derive(Debug)]
pub struct Board<'a> {
    app: &'a App,
    sections: Option<Sections<'a>>,
}

impl<'a> Board<'a> {
    /// The board of `app`.
    #[must_use]
    pub fn new(app: &'a App) -> Self {
        Self {
            app,
            sections: app.open_project().map(Sections::of),
        }
    }

    /// The message `key` asks for on the board. Actions take the picked tasks, else the
    /// cursor's.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if let Some(to) = ListMove::from_key(key) {
            let moved = self.moved(to).map(Msg::Select);
            return match to {
                ListMove::Up => Some(moved.unwrap_or(Msg::Focus(Focus::Projects))),
                ListMove::Down | ListMove::SectionUp | ListMove::SectionDown => moved,
            };
        }
        if let Some(msg) = shared_key(key) {
            return Some(msg);
        }
        match key.code {
            KeyCode::Char('?') => Some(Msg::ShowHelp),
            KeyCode::Char('q') => Some(Msg::Quit),
            KeyCode::Char(']') => Some(Msg::SwitchTab(Side::Right)),
            KeyCode::Char('[') => Some(Msg::SwitchTab(Side::Left)),
            KeyCode::Char(')') => Some(Msg::MoveTab(Side::Right)),
            KeyCode::Char('(') => Some(Msg::MoveTab(Side::Left)),
            KeyCode::Char(digit @ '1'..='9') => tab_index(digit).map(Msg::OpenTab),
            KeyCode::Char('0') => self.top_workspace(),
            KeyCode::Right | KeyCode::Char('l') => self
                .app
                .shows_sessions_panel()
                .then_some(Msg::Focus(Focus::Sessions)),
            KeyCode::Enter => self.cursor().and_then(|row| match row {
                BoardRow::Task(task) => Some(Msg::Open(task)),
                BoardRow::DoneSection => Some(Msg::ToggleDone),
                BoardRow::Setup => Some(Msg::SetUp),
                BoardRow::Update => match self.app.update_progress() {
                    None => Some(Msg::Act(Action::Update)),
                    Some(JobProgress::Running) => None,
                    Some(JobProgress::Asking(session)) => {
                        Some(Msg::OpenSession(session.clone()))
                    }
                },
            }),
            KeyCode::Char(' ') => pick(self.cursor_task()),
            KeyCode::Esc => self.app.selection().map(|_| Msg::ClearSelection),
            KeyCode::Char('o') => self
                .cursor_task()
                .filter(|task| task.plan.is_some())
                .map(|task| Msg::TogglePlan(task.key.clone())),
            KeyCode::Tab => self.next_step().map(run_next),
            KeyCode::Char('n') => self.app.open_project().map(|_| Msg::NewConversation),
            KeyCode::Char('p') => (self.app.focus() == Focus::Board)
                .then(|| self.project_details())
                .flatten(),
            KeyCode::Char('+') => (self.app.focus() == Focus::Board).then_some(ADD),
            KeyCode::Char('s') => self
                .changeable_targets()
                .map(|tasks| Msg::OpenField(Purpose::Sprint(tasks))),
            KeyCode::Char('x') => self.cancel(),
            KeyCode::Char('m') => self.move_targets(),
            KeyCode::Char('R') => self.release_purpose().map(Msg::OpenField),
            KeyCode::Char(INSTALL_KEY) => self.install_release(),
            _ => None,
        }
    }

    /// The message `key` asks for while a text field is open: every key goes to it.
    #[must_use]
    pub fn on_field_key(key: KeyEvent) -> Option<Msg> {
        Footer::on_field_key(key)
    }

    /// The message `key` asks for while the project tabs have the keys: ←/→ or [/] open the next
    /// project, (/) move it, x removes it, + adds one, ↓ goes back to the area the keys came from.
    #[must_use]
    pub fn on_tabs_key(&self, key: KeyEvent) -> Option<Msg> {
        if let Some(msg) = shared_key(key) {
            return Some(msg);
        }
        match key.code {
            KeyCode::Right | KeyCode::Char('l' | ']') => Some(Msg::SwitchTab(Side::Right)),
            KeyCode::Left | KeyCode::Char('h' | '[') => Some(Msg::SwitchTab(Side::Left)),
            KeyCode::Char(')') => Some(Msg::MoveTab(Side::Right)),
            KeyCode::Char('(') => Some(Msg::MoveTab(Side::Left)),
            KeyCode::Char(digit @ '1'..='9') => tab_index(digit).map(Msg::OpenTab),
            KeyCode::Char('0') => self.top_workspace(),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Enter | KeyCode::Esc => {
                Some(Msg::Focus(self.app.focus_below()))
            }
            KeyCode::Char('?') => Some(Msg::ShowHelp),
            KeyCode::Char('p') => self.project_details(),
            KeyCode::Char('x') => self.app.open_project().map(|_| Msg::RemoveProject),
            KeyCode::Char('+') => Some(ADD),
            KeyCode::Char('q') => Some(Msg::Quit),
            KeyCode::Char(INSTALL_KEY) => self.install_release(),
            _ => None,
        }
    }

    /// `p`: the open project's details, when a project is open.
    fn project_details(&self) -> Option<Msg> {
        self.app.open_project().map(|_| Msg::ShowProjectDetails)
    }

    /// Installs the newer release, when there is one.
    fn install_release(&self) -> Option<Msg> {
        self.app
            .new_release()
            .map(|_| Msg::Release(ReleaseMsg::Install))
    }

    /// `0`: the keys to the inbox, its cursor on its top workspace. Nothing while the inbox
    /// hides or lists none.
    fn top_workspace(&self) -> Option<Msg> {
        self.app
            .shows_sessions_panel()
            .then(|| Inbox::new(self.app).top_workspace())
            .flatten()
            .map(Msg::FocusWorkspace)
    }

    /// The task under the cursor, none on the done section.
    fn cursor_task(&self) -> Option<&'a Task> {
        let BoardRow::Task(key) = self.cursor()? else {
            return None;
        };
        self.app
            .open_project()?
            .tasks
            .iter()
            .find(|task| task.key == key)
    }

    /// The picked tasks, else the cursor's live task.
    fn targets(&self) -> Option<Vec<TaskKey>> {
        targets(self.app, self.cursor_task())
    }

    /// What ⇥ runs on [`Self::targets`], none when none of them has a next step.
    fn next_step(&self) -> Option<NextStep> {
        next_step(self.app, self.cursor_task())
    }

    /// The footer of the area that has the keys: the inbox's row under the cursor, or the
    /// board's. `next` is what ⇥ runs there.
    fn footer<'b>(&'b self, next: Option<&'b NextStep>) -> Footer<'b> {
        if self.app.focus() == Focus::Sessions {
            let inbox = Inbox::new(self.app);
            return Footer::new(self.app, inbox.release().is_some())
                .on_inbox(inbox.cursor_row())
                .with_next(next);
        }
        let on_board = self.app.focus() == Focus::Board;
        Footer::new(self.app, self.release_purpose().is_some())
            .on_board(on_board.then(|| self.cursor()).flatten())
            .with_next(next)
            .with_plan(on_board && self.cursor_task().is_some_and(|task| task.plan.is_some()))
    }

    /// The [`Self::targets`] the project can change: every one in task files, only the
    /// numbered ones on a board, whose script knows no slug.
    fn changeable_targets(&self) -> Option<Vec<TaskKey>> {
        let project = self.app.open_project()?;
        let tasks: Vec<TaskKey> = self
            .targets()?
            .into_iter()
            .filter(|task| can_change(project, task))
            .collect();
        (!tasks.is_empty()).then_some(tasks)
    }

    /// `x`: cancels [`Self::changeable_targets`].
    fn cancel(&self) -> Option<Msg> {
        let root = self.app.open_project()?.root();
        let tasks = self.changeable_targets()?;
        Some(Msg::Cancel(
            tasks.into_iter().map(|task| (root.to_path_buf(), task)).collect(),
        ))
    }

    /// `m`: asks where to move [`Self::targets`].
    fn move_targets(&self) -> Option<Msg> {
        let root = self.app.open_project()?.root();
        let tasks = self.targets()?;
        Some(Msg::ShowMoveDialog(
            tasks.into_iter().map(|task| (root.to_path_buf(), task)).collect(),
        ))
    }

    /// Releasing the cursor task's lock, when it can be.
    fn release_purpose(&self) -> Option<Purpose> {
        release_of(self.app.open_project()?, self.cursor_task()?)
    }

    /// The tasks of the field's project whose pull request the merge confirm merges, in merge
    /// order; none while it doesn't show.
    fn merged_tasks(&self) -> Option<Vec<&'a Task>> {
        let Some(Purpose::Next(step)) = self.app.field().map(Field::purpose) else {
            return None;
        };
        let tasks = &self.app.field_project()?.tasks;
        Some(
            step.merges()
                .iter()
                .filter_map(|number| {
                    tasks.iter().find(|task| {
                        task.pr.as_ref().is_some_and(|pr| pr.number == *number)
                    })
                })
                .collect(),
        )
    }

    /// Its task rows in reading order, each with whether `search` finds it.
    pub(super) fn search_rows(&self, search: &Search) -> Vec<(BoardRow, bool)> {
        let (Some(sections), Some(project)) = (&self.sections, self.app.open_project()) else {
            return Vec::new();
        };
        sections
            .rows(self.app.is_done_unfolded())
            .into_iter()
            .filter_map(|row| {
                let BoardRow::Task(key) = &row else {
                    return None;
                };
                let task = project.tasks.iter().find(|task| task.key == *key)?;
                let found = search.finds_task(task);
                Some((row, found))
            })
            .collect()
    }

    /// The row of the cursor: the first row until the user moves it, or once its row is gone.
    pub(super) fn cursor(&self) -> Option<BoardRow> {
        let rows = self.sections.as_ref()?.rows(self.app.is_done_unfolded());
        let cursor = self.app.cursor();
        rows.iter()
            .find(|row| Some(*row) == cursor)
            .or_else(|| rows.first())
            .cloned()
    }

    /// The row `to` moves the cursor to, as the list draws its rows.
    fn moved(&self, to: ListMove) -> Option<BoardRow> {
        let list = task_list::list(
            self.sections.as_ref()?,
            self.app.is_done_unfolded(),
            self.app.unfolded_plans(),
        );
        list.moved(&self.cursor()?, to).cloned()
    }

    /// The nav bar, titled in the open project's hue, offering a newer release with `offer`.
    fn nav_bar<'b>(&'b self, offer: Option<&'b str>) -> NavBar<'b> {
        let mut nav_bar = NavBar::new(TITLE);
        if let Some(project) = self.app.open_project() {
            nav_bar = nav_bar.in_hue(self.app.hue(project).color());
        }
        if let Some(offer) = offer {
            nav_bar = nav_bar.with_offer(Badge::new(offer, Tone::Success));
        }
        if let Some(trouble) = self
            .app
            .open_project()
            .filter(|project| !is_empty(project))
            .and_then(|project| project.trouble)
        {
            nav_bar = nav_bar
                .with_notice(Badge::new(trouble.text(), Tone::Warning).with_symbol(glyphs::STALE));
        }
        let progress = match (self.app.install_step(), self.app.progress()) {
            (Some(step), _) => Some(Progress::new(INSTALL_LABEL, step, INSTALL_STEPS)),
            (None, Some(sync)) => Some(Progress::new(SYNC_LABEL, sync.done, sync.total)),
            (None, None) => None,
        };
        if let Some(progress) = progress {
            nav_bar =
                nav_bar.with_progress(progress.with_spinner(glyphs::spinner(self.app.frame())));
        }
        nav_bar
    }

    /// The board column, capped at its widest; with the inbox, the board fills what the
    /// panel leaves and the panel sits at the right end.
    fn columns(&self, area: Rect) -> (Rect, Option<Rect>) {
        if !self.app.shows_sessions_panel() {
            let [column] = Layout::horizontal([Constraint::Max(spacing::BOARD_MAX_WIDTH)])
                .flex(Flex::Start)
                .areas(area);
            return (column, None);
        }
        let [column, _, panel] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_GAP),
            Constraint::Length(Panel::width(area.width)),
        ])
        .areas(area);
        (column, Some(panel))
    }

    fn tabs(&self) -> Vec<Tab<'a>> {
        self.app
            .projects()
            .iter()
            .enumerate()
            .map(|(index, project)| {
                let open = Some(index) == self.app.open();
                let state = if open {
                    TabState::Open
                } else if project.is_active() {
                    TabState::Busy
                } else {
                    TabState::Quiet
                };
                let tab = Tab::new(project.name(), self.app.hue(project).color(), state);
                if open && self.app.focus() == Focus::Projects {
                    tab.focused()
                } else {
                    tab
                }
            })
            .collect()
    }
}

impl StatefulWidget for Board<'_> {
    type State = ScreenState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let next_step = if self.app.focus() == Focus::Sessions {
            Inbox::new(self.app).next_step()
        } else {
            self.next_step()
        };
        let merged = self.merged_tasks();
        let searching = self.app.search();
        let prompt = merged
            .as_ref()
            .map(|tasks| Prompt::Merge {
                prs: tasks.iter().filter_map(|task| task.pr.as_ref()).collect(),
                frame: self.app.frame(),
            })
            .or_else(|| {
                searching.map(|search| Prompt::Search {
                    search,
                    found: search::found(self.app, search),
                })
            });
        // While the merge confirm waits, its tasks stand out as if picked: none of the board's
        // when they are another project's.
        let on_board = self.app.field_project().map(Project::root)
            == self.app.open_project().map(Project::root);
        let concerned = merged.as_ref().map(|tasks| {
            let mut concerned = Selection::default();
            for task in tasks.iter().filter(|_| on_board) {
                concerned.toggle(task.key.clone());
            }
            concerned
        });
        let footer = self.footer(next_step.as_ref()).with_prompt(prompt);
        let [nav, _, content, _, footer_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(footer.height()),
        ])
        .areas(area);
        let (column, panel) = self.columns(content);
        let [tabs, _, body] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
        ])
        .areas(column);

        let offer = self
            .app
            .new_release()
            .map(|tag| format!("{tag} disponible · {INSTALL_KEY} installer"));
        self.nav_bar(offer.as_deref()).render(nav, buf);
        TabBar::new(&self.tabs(), self.app.open())
            .with_add(glyphs::ADD_TAB)
            .render(tabs, buf, &mut state.tabs);
        match self.app.open_project().zip(self.sections.as_ref()) {
            _ if self.app.is_loading() => LOADING.render(body, buf),
            None => NO_PROJECT.render(body, buf),
            Some((project, _)) if is_empty(project) => match project.trouble {
                Some(trouble) => {
                    let reason = troubled_reason(trouble);
                    let empty = EmptyState::new(&reason);
                    if trouble.can_retry() {
                        empty.with_next(RETRY)
                    } else {
                        empty
                    }
                    .render(body, buf);
                }
                None => EMPTY.render(body, buf),
            },
            Some((project, sections)) => {
                let cursor = (self.app.focus() == Focus::Board)
                    .then(|| self.cursor())
                    .flatten();
                TaskList::new(
                    project,
                    sections,
                    cursor.as_ref(),
                    self.app.is_done_unfolded(),
                    self.app.frame(),
                )
                .with_selection(concerned.as_ref().or(self.app.selection()))
                .with_unfolded_plans(self.app.unfolded_plans())
                .with_offer_progress(self.app.offer_progress())
                .render(body, buf, state);
            }
        }
        if let Some(search) = searching.filter(|search| !search.query().is_empty()) {
            Found::new(search.query()).render(body, buf);
        }
        if let Some(panel) = panel {
            Inbox::new(self.app).render(panel, buf, &mut state.sessions);
        }
        if merged.is_some() {
            for area in [Some(nav), Some(tabs), panel].into_iter().flatten() {
                Muted.render(area, buf);
            }
        }
        footer.render(footer_area, buf);
    }
}

/// The tasks of the open project the actions take: the picked ones, else `cursor` while it is
/// live.
fn targets(app: &App, cursor: Option<&Task>) -> Option<Vec<TaskKey>> {
    match app.selection() {
        Some(selection) => Some(selection.tasks().cloned().collect()),
        None => cursor
            .filter(|task| task.state.is_live())
            .map(|task| vec![task.key.clone()]),
    }
}

/// What ⇥ runs on the [`targets`] of `cursor` in the open project, none when none of them has
/// a next step.
pub(super) fn next_step(app: &App, cursor: Option<&Task>) -> Option<NextStep> {
    next_step_of(app.open_project()?, &targets(app, cursor)?)
}

/// What ⇥ runs on the tasks of `project` keyed in `targets`, none when none of them has a next
/// step.
pub(super) fn next_step_of(project: &Project, targets: &[TaskKey]) -> Option<NextStep> {
    NextStep::of(
        project
            .tasks
            .iter()
            .filter(|task| targets.contains(&task.key)),
    )
}

/// Whether `project` can change the state or the sprint of its task `key`: every one in task
/// files, only a numbered one on a board, whose script knows no slug.
pub(super) fn can_change(project: &Project, key: &TaskKey) -> bool {
    !project.backend.has_board() || matches!(key, TaskKey::Number(_))
}

/// Releasing the lock of `task` of `project`, only when it is orphan and the board has a script.
pub(super) fn release_of(project: &Project, task: &Task) -> Option<Purpose> {
    if !project.backend.has_board() || !matches!(task.mark, Some(Mark::Orphan(_))) {
        return None;
    }
    Some(Purpose::Release {
        task: task.id()?,
        phase: task.lock.as_ref()?.phase,
    })
}

/// What ⇥ sends to run `step`: a step merging pull requests asks first.
pub(super) fn run_next(step: NextStep) -> Msg {
    if step.merges().is_empty() {
        Msg::Act(Action::Next(step))
    } else {
        Msg::OpenField(Purpose::Next(step))
    }
}

/// What `espace` sends on `task`: pick it or take it out, while it is live.
pub(super) fn pick(task: Option<&Task>) -> Option<Msg> {
    task.filter(|task| task.state.is_live())
        .map(|task| Msg::ToggleSelection(task.key.clone()))
}

/// The keys the board, the project tabs and the workspace panel share: `u` undoes, `r` redoes,
/// `ctrl+r` fetches every source now.
pub(super) fn shared_key(key: KeyEvent) -> Option<Msg> {
    match key.code {
        KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Msg::Refresh),
        KeyCode::Char('u') => Some(Msg::Undo),
        KeyCode::Char('r') => Some(Msg::Redo),
        _ => None,
    }
}

/// Tab index of a digit key, `1` being the first tab.
fn tab_index(digit: char) -> Option<usize> {
    digit
        .to_digit(10)
        .and_then(|digit| usize::try_from(digit).ok())
        .and_then(|digit| digit.checked_sub(1))
}

/// Why a project shows no task: nothing cached, and its trouble with what to do when `r`
/// can't fix it.
fn troubled_reason(trouble: SyncTrouble) -> String {
    let said = if trouble.can_retry() {
        trouble.cause()
    } else {
        trouble.text()
    };
    format!("Rien en cache : {said}.")
}

fn is_empty(project: &Project) -> bool {
    project.tasks.is_empty() && Offer::of(project).is_none()
}

#[cfg(test)]
mod fixture {
    use std::time::{Duration, SystemTime};

    use crate::domain::{PrState, Project, PullRequest, Task, TaskId, TaskKey, TaskState};

    fn task(number: u32, title: &str, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, state)
    }

    fn done(number: u32, title: &str) -> Task {
        Task {
            done_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(u64::from(number))),
            ..task(number, title, TaskState::Done)
        }
    }

    fn with_pr(task: Task, number: u32, state: PrState) -> Task {
        Task {
            pr: Some(PullRequest {
                number,
                state,
                url: format!("https://github.com/acme/weathr/pull/{number}"),
                merged_at: None,
                head: String::new(),
                base: String::new(),
            }),
            ..task
        }
    }

    fn in_sprint(task: Task, sprint: &str) -> Task {
        Task {
            sprint: Some(sprint.to_owned()),
            ..task
        }
    }

    /// The weathr board of the prototype: two sprints, tasks in no sprint, four done.
    pub(super) fn weathr() -> Project {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.tasks = vec![
            in_sprint(
                with_pr(
                    task(
                        194,
                        "Ajouter les badges de jours de visite",
                        TaskState::ToClose,
                    ),
                    195,
                    PrState::Open,
                ),
                "1.9",
            ),
            in_sprint(
                task(
                    220,
                    "Corriger le fond de la météo la nuit",
                    TaskState::Coding,
                ),
                "1.9",
            ),
            in_sprint(
                task(219, "Afficher la pluie heure par heure", TaskState::Coding),
                "1.9",
            ),
            in_sprint(
                Task {
                    blockers: vec!["#194".to_owned()],
                    ..task(218, "Agrandir le feu d'artifice", TaskState::Todo)
                },
                "1.9",
            ),
            in_sprint(
                with_pr(
                    task(120, "Ajouter l'écran secret", TaskState::ToTest),
                    121,
                    PrState::Draft,
                ),
                "Le secret",
            ),
            in_sprint(
                task(125, "Cacher l'œuf de Pâques", TaskState::Draft),
                "Le secret",
            ),
            with_pr(
                task(230, "Mettre à jour les icônes", TaskState::ToClose),
                231,
                PrState::Merged,
            ),
            task(232, "Ajouter la vue semaine", TaskState::Todo),
            task(233, "Partager une ville", TaskState::Draft),
            done(190, "Corriger le crash au lancement"),
            done(188, "Ajouter Paris par défaut"),
            in_sprint(done(185, "Changer la police des degrés"), "1.9"),
            done(180, "Ajouter le widget"),
        ];
        project
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::update,
        domain::{Backend, SessionTarget, TaskId, TaskKey, TaskState},
    };
    use ratatui::{backend::TestBackend, crossterm::event::KeyModifiers};

    fn press(app: &App, code: KeyCode) -> Option<Msg> {
        Board::new(app).on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn question_mark_shows_the_legend() {
        assert_eq!(
            press(&App::new(Vec::new()), KeyCode::Char('?')),
            Some(Msg::ShowHelp)
        );
    }

    #[test]
    fn right_moves_the_focus_to_the_agents_when_the_panel_shows() {
        let mut app = App::new(Vec::new());
        assert_eq!(press(&app, KeyCode::Right), None);
        crate::app::update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        assert_eq!(
            press(&app, KeyCode::Right),
            Some(Msg::Focus(Focus::Sessions))
        );
        assert_eq!(press(&app, KeyCode::Tab), None);
    }

    #[test]
    fn up_on_the_first_row_focuses_the_project_tabs() {
        assert_eq!(
            press(&weathr_then_quiet(), KeyCode::Up),
            Some(Msg::Focus(Focus::Projects))
        );
    }

    #[test]
    fn the_focused_tabs_switch_projects_and_go_back_down() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Focus(Focus::Projects));
        let tabs = |code| Board::new(&app).on_tabs_key(KeyEvent::new(code, KeyModifiers::NONE));
        assert_eq!(tabs(KeyCode::Right), Some(Msg::SwitchTab(Side::Right)));
        assert_eq!(tabs(KeyCode::Left), Some(Msg::SwitchTab(Side::Left)));
        assert_eq!(tabs(KeyCode::Down), Some(Msg::Focus(Focus::Board)));
    }

    #[test]
    fn the_focused_tabs_switch_with_brackets_and_move_with_parentheses() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Focus(Focus::Projects));
        let tabs = |code| Board::new(&app).on_tabs_key(KeyEvent::new(code, KeyModifiers::NONE));
        assert_eq!(tabs(KeyCode::Char(']')), Some(Msg::SwitchTab(Side::Right)));
        assert_eq!(tabs(KeyCode::Char('[')), Some(Msg::SwitchTab(Side::Left)));
        assert_eq!(tabs(KeyCode::Char(')')), Some(Msg::MoveTab(Side::Right)));
        assert_eq!(tabs(KeyCode::Char('(')), Some(Msg::MoveTab(Side::Left)));
    }

    #[test]
    fn the_focused_tabs_fill_the_open_tab_white_and_hide_the_cursor() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Focus(Focus::Projects));
        let (buffer, _) = draw(&app, 80, 24)?;
        assert!(crate::components::snapshot::styled(
            &buffer[(0, 2)],
            crate::theme::styles::focused_tab()
        ));
        assert_ne!(buffer[(4, 5)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn tab_does_nothing_while_the_panel_is_hidden() {
        assert_eq!(press(&App::new(Vec::new()), KeyCode::Tab), None);
    }

    #[test]
    fn ctrl_r_refreshes_u_undoes_r_redoes() {
        let app = App::new(Vec::new());
        let ctrl_r = KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL);
        assert_eq!(Board::new(&app).on_key(ctrl_r), Some(Msg::Refresh));
        assert_eq!(press(&app, KeyCode::Char('u')), Some(Msg::Undo));
        assert_eq!(press(&app, KeyCode::Char('r')), Some(Msg::Redo));
    }

    #[test]
    fn q_quits() {
        assert_eq!(
            press(&App::new(Vec::new()), KeyCode::Char('q')),
            Some(Msg::Quit)
        );
    }

    fn weathr_then_quiet() -> App {
        App::new(vec![
            fixture::weathr(),
            Project::new("/Users/me/Dev/MacSnow"),
        ])
    }

    const PR_194: TaskKey = TaskKey::Number(TaskId(194));
    const TASK_219: TaskKey = TaskKey::Number(TaskId(219));

    #[test]
    fn enter_opens_the_session_of_the_task_never_the_pr() {
        let start = SessionTarget::Start {
            cwd: "/Users/me/Dev/weathr".into(),
            prompt: None,
        };
        let mut weathr = fixture::weathr();
        for task in &mut weathr.tasks {
            task.target = Some(start.clone());
        }
        let mut app = App::new(vec![weathr]);
        let msg = press(&app, KeyCode::Enter);
        assert_eq!(msg, Some(Msg::Open(PR_194)));
        let flow = msg.map(|msg| crate::app::update(&mut app, msg));
        assert_eq!(flow, Some(crate::app::Flow::Open(start)));
    }

    #[test]
    fn down_moves_the_cursor_to_the_next_row() {
        assert_eq!(
            press(&weathr_then_quiet(), KeyCode::Down),
            Some(Msg::Select(BoardRow::Task(TASK_219)))
        );
    }

    #[test]
    fn the_cursor_comes_back_with_its_project() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::Task(TASK_219)));
        for key in [KeyCode::Char('2'), KeyCode::Char('1')] {
            if let Some(msg) = press(&app, key) {
                crate::app::update(&mut app, msg);
            }
        }
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Open(TASK_219)));
    }

    #[test]
    fn enter_on_the_done_section_unfolds_it() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::DoneSection));
        let msg = press(&app, KeyCode::Enter);
        assert_eq!(msg, Some(Msg::ToggleDone));
        if let Some(msg) = msg {
            crate::app::update(&mut app, msg);
        }
        assert_eq!(
            press(&app, KeyCode::Down),
            Some(Msg::Select(BoardRow::Task(TaskKey::Number(TaskId(185)))))
        );
    }

    #[test]
    fn brackets_open_the_next_tab() {
        let app = weathr_then_quiet();
        assert_eq!(
            press(&app, KeyCode::Char(']')),
            Some(Msg::SwitchTab(Side::Right))
        );
        assert_eq!(
            press(&app, KeyCode::Char('[')),
            Some(Msg::SwitchTab(Side::Left))
        );
    }

    #[test]
    fn parentheses_move_the_open_tab() {
        let app = weathr_then_quiet();
        assert_eq!(
            press(&app, KeyCode::Char(')')),
            Some(Msg::MoveTab(Side::Right))
        );
        assert_eq!(
            press(&app, KeyCode::Char('(')),
            Some(Msg::MoveTab(Side::Left))
        );
    }

    #[test]
    fn digits_open_the_project_at_their_tab() {
        let app = weathr_then_quiet();
        assert_eq!(press(&app, KeyCode::Char('1')), Some(Msg::OpenTab(0)));
        assert_eq!(press(&app, KeyCode::Char('9')), Some(Msg::OpenTab(8)));
        assert_eq!(press(&app, KeyCode::Char('0')), None);
    }

    fn task(number: u32) -> BoardRow {
        BoardRow::Task(TaskKey::Number(TaskId(number)))
    }

    fn walk_sections(app: &mut App, code: KeyCode) -> Vec<BoardRow> {
        let mut seen = Vec::new();
        while let Some(msg) = press(app, code) {
            if let Msg::Select(row) = &msg {
                seen.push(row.clone());
            }
            crate::app::update(app, msg);
        }
        seen
    }

    #[test]
    fn closing_brace_jumps_to_each_next_section_and_stops_at_the_last() {
        let mut app = weathr_then_quiet();
        assert_eq!(
            walk_sections(&mut app, KeyCode::Char('}')),
            [
                task(120),
                task(230),
                task(232),
                task(233),
                BoardRow::DoneSection
            ]
        );
    }

    #[test]
    fn opening_brace_goes_to_its_section_start_first_then_back() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(task(125)));
        assert_eq!(
            walk_sections(&mut app, KeyCode::Char('{')),
            [task(120), BoardRow::Task(PR_194)]
        );
        crate::app::update(&mut app, Msg::Select(BoardRow::DoneSection));
        assert_eq!(
            walk_sections(&mut app, KeyCode::Char('{')),
            [
                task(233),
                task(232),
                task(230),
                task(120),
                BoardRow::Task(PR_194)
            ]
        );
    }

    #[test]
    fn closing_brace_enters_the_unfolded_done_sections() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::DoneSection));
        assert_eq!(press(&app, KeyCode::Char('}')), None);
        crate::app::update(&mut app, Msg::ToggleDone);
        assert_eq!(
            press(&app, KeyCode::Char('}')),
            Some(Msg::Select(task(185)))
        );
    }

    fn draw(
        app: &App,
        width: u16,
        height: u16,
    ) -> anyhow::Result<(Buffer, Vec<crate::components::PlacedLink>)> {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))?;
        let mut state = ScreenState::default();
        terminal.draw(|frame| {
            frame.render_stateful_widget(Board::new(app), frame.area(), &mut state);
        })?;
        Ok((terminal.backend().buffer().clone(), state.links))
    }

    #[test]
    fn a_quiet_project_shows_a_grey_tab() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(buffer[(11, 2)].fg, crate::theme::colors::DIM);
        crate::app::update(&mut app, Msg::SwitchTab(Side::Right));
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(
            buffer[(1, 2)].fg,
            crate::theme::ProjectHue::for_name("weathr").color()
        );
        Ok(())
    }

    #[test]
    fn the_nav_bar_title_takes_the_open_project_hue() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::ShiftHue(Side::Right));
        let hue = app.open_project().map(|project| app.hue(project).color());
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(Some(buffer[(7, 0)].fg), hue);
        Ok(())
    }

    #[test]
    fn places_the_pr_link_of_the_rows() -> anyhow::Result<()> {
        let (_, links) = draw(&weathr_then_quiet(), 80, 24)?;
        let pr = crate::components::Link::new("#195", "https://github.com/acme/weathr/pull/195");
        assert_eq!(
            links.first(),
            Some(&pr.placed_at(ratatui::layout::Position::new(76, 5)))
        );
        Ok(())
    }

    /// Updates `app` with what each key asks for.
    fn press_all(app: &mut App, codes: &[KeyCode]) {
        for &code in codes {
            let key = KeyEvent::new(code, KeyModifiers::NONE);
            if let Some(msg) = crate::screens::ActiveScreen::new(app).on_key(key) {
                crate::app::update(app, msg);
            }
        }
    }

    fn weathr_on_github() -> App {
        let mut project = fixture::weathr();
        project.backend = Backend::Github;
        App::new(vec![project])
    }

    #[test]
    fn a_canceled_task_spins_in_its_place_until_its_board_answers() -> anyhow::Result<()> {
        let mut app = weathr_on_github();
        let root = std::path::PathBuf::from("/Users/me/Dev/weathr");
        let line_of = |app: &App, text: &str| -> anyhow::Result<Option<(u16, String)>> {
            let (buffer, _) = draw(app, 100, 30)?;
            let line = |y: u16| -> String { (0..100).map(|x| buffer[(x, y)].symbol()).collect() };
            Ok((0..30).map(|y| (y, line(y))).find(|(_, line)| line.contains(text)))
        };
        let before = line_of(&app, "#232")?.map(|(y, _)| y);
        let canceled = vec![(root.clone(), TaskKey::Number(TaskId(232)))];
        update(&mut app, Msg::Cancel(canceled));
        let (y, line) = line_of(&app, "#232")?.unwrap_or_default();
        assert_eq!(Some(y), before);
        assert!(line.contains(glyphs::spinner(app.frame())), "{line}");
        update(
            &mut app,
            Msg::Settled {
                change: crate::domain::ChangeId(0),
                root,
                tasks: vec![TaskKey::Number(TaskId(232))],
                failure: None,
            },
        );
        assert_eq!(line_of(&app, "#232")?, None, "folded with the done tasks");
        Ok(())
    }

    #[test]
    fn space_picks_the_row_without_moving_the_cursor() {
        let mut app = weathr_then_quiet();
        press_all(&mut app, &[KeyCode::Char(' ')]);
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Open(PR_194)));
        assert!(
            app.selection()
                .is_some_and(|selection| selection.contains(&PR_194))
        );
    }

    fn pick(app: &mut App, numbers: &[u32]) {
        for &number in numbers {
            update(app, Msg::ToggleSelection(TaskKey::Number(TaskId(number))));
        }
    }

    #[test]
    fn tab_runs_the_next_step_of_the_picked_tasks() {
        let mut app = weathr_then_quiet();
        pick(&mut app, &[194, 220, 120]);
        let (launched, merged): (Vec<String>, Vec<u32>) = match press(&app, KeyCode::Tab) {
            Some(Msg::OpenField(Purpose::Next(step))) => (
                step.launches().iter().map(ToString::to_string).collect(),
                step.merges().to_vec(),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        assert_eq!(launched, ["/wa-close #120"]);
        assert_eq!(merged, [195]);
    }

    #[test]
    fn tab_asks_before_a_merge() {
        let mut app = weathr_on_github();
        pick(&mut app, &[194]);
        assert!(matches!(
            press(&app, KeyCode::Tab),
            Some(Msg::OpenField(Purpose::Next(_)))
        ));
    }

    /// The footer's last line on a screen 120 wide.
    fn footer_line(app: &App) -> anyhow::Result<String> {
        let screen = snapshot(app, 120, 8)?;
        Ok((0..120).map(|x| screen.buffer()[(x, 7)].symbol()).collect())
    }

    /// weathr, task 218 working on a plan of 4 steps, the first done.
    fn weathr_with_a_plan() -> App {
        let mut project = fixture::weathr();
        if let Some(task) = project.tasks.iter_mut().find(|task| task.key == TASK_218) {
            task.mark = Some(Mark::Working);
            task.plan = Some(crate::domain::Plan {
                steps: (1..=4)
                    .map(|place| crate::domain::PlanStep {
                        title: format!("Plan step {place}"),
                        done: place == 1,
                    })
                    .collect(),
                current: Some(1),
            });
        }
        App::new(vec![project])
    }

    const TASK_218: TaskKey = TaskKey::Number(TaskId(218));

    /// Lines of the board 120 wide naming a step of the plan.
    fn step_lines(app: &App) -> anyhow::Result<usize> {
        let screen = snapshot(app, 120, 40)?;
        let buffer = screen.buffer();
        Ok((0..40)
            .map(|y| {
                (0..120)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .filter(|line| line.contains("Plan step"))
            .count())
    }

    #[test]
    fn o_unfolds_the_cursor_plan_then_folds_it() -> anyhow::Result<()> {
        let mut app = weathr_with_a_plan();
        update(&mut app, Msg::Select(task(218)));
        assert_eq!(
            press(&app, KeyCode::Char('o')),
            Some(Msg::TogglePlan(TASK_218))
        );
        assert_eq!(step_lines(&app)?, 3);
        press_all(&mut app, &[KeyCode::Char('o')]);
        assert_eq!(step_lines(&app)?, 4);
        press_all(&mut app, &[KeyCode::Char('o')]);
        assert_eq!(step_lines(&app)?, 3);
        assert_eq!(app.unfolded_plans(), None);
        Ok(())
    }

    #[test]
    fn o_on_a_row_without_plan_does_nothing() {
        let mut app = weathr_with_a_plan();
        update(&mut app, Msg::Select(task(220)));
        assert_eq!(press(&app, KeyCode::Char('o')), None);
    }

    #[test]
    fn the_footer_offers_o_only_on_a_planned_row() -> anyhow::Result<()> {
        let mut app = weathr_with_a_plan();
        update(&mut app, Msg::Select(task(218)));
        assert!(footer_line(&app)?.contains("o plan"));
        update(&mut app, Msg::Select(task(220)));
        assert!(!footer_line(&app)?.contains("o plan"));
        Ok(())
    }

    #[test]
    fn the_footer_names_the_next_step_of_the_cursor_task() -> anyhow::Result<()> {
        let mut app = weathr_on_github();
        for (number, label) in [
            (194, "merger"),
            (218, "coder"),
            (120, "close"),
            (125, "griller"),
        ] {
            update(&mut app, Msg::Select(task(number)));
            let footer = footer_line(&app)?;
            assert!(
                footer.contains(&format!("{} {label}", glyphs::TAB)),
                "{footer}"
            );
        }
        update(&mut app, Msg::Select(task(220)));
        assert!(!footer_line(&app)?.contains(glyphs::TAB));
        assert_eq!(press(&app, KeyCode::Tab), None);
        Ok(())
    }

    #[test]
    fn a_mixed_selection_offers_its_next_step_with_a_count() -> anyhow::Result<()> {
        let mut app = weathr_on_github();
        pick(&mut app, &[194, 218, 120]);
        insta::assert_snapshot!(snapshot(&app, 80, 6)?);
        Ok(())
    }

    /// weathr on GitHub, the pull request of #194 bringing in `wa/194-ajouter-les-badges`
    /// onto `main`.
    fn weathr_with_branches() -> App {
        let mut project = fixture::weathr();
        project.backend = Backend::Github;
        if let Some(pr) = project
            .tasks
            .iter_mut()
            .find(|task| task.key == PR_194)
            .and_then(|task| task.pr.as_mut())
        {
            "wa/194-ajouter-les-badges".clone_into(&mut pr.head);
            "main".clone_into(&mut pr.base);
        }
        App::new(vec![project])
    }

    #[test]
    fn the_merge_confirm_starts_the_rest_and_asks_in_the_toolbar() -> anyhow::Result<()> {
        let mut app = weathr_with_branches();
        pick(&mut app, &[194, 218, 120]);
        press_all(&mut app, &[KeyCode::Tab]);
        let Some(Purpose::Next(step)) = app.field().map(Field::purpose) else {
            panic!("the merge confirm shows");
        };
        assert_eq!((step.launches(), step.merges()), (&[][..], &[195][..]));
        insta::assert_snapshot!(snapshot(&app, 80, 10)?);
        Ok(())
    }

    #[test]
    fn the_merge_confirm_dims_all_but_its_tasks() -> anyhow::Result<()> {
        let mut app = weathr_with_branches();
        crate::app::update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        crate::app::update(&mut app, Msg::Select(BoardRow::Task(PR_194)));
        press_all(&mut app, &[KeyCode::Tab]);
        let (buffer, _) = draw(&app, 120, 24)?;
        let row = |y: u16| -> String { (0..120).map(|x| buffer[(x, y)].symbol()).collect() };
        let found = |text: &str| (0..24).find(|&y| row(y).contains(text));
        let (Some(merged), Some(other)) = (found("#194"), found("#220")) else {
            panic!("both tasks show");
        };
        let bright = |y: u16| {
            (0..70).any(|x| buffer[(x, y)].fg == crate::theme::colors::FOREGROUND)
        };
        assert!(bright(merged));
        assert!(!bright(other));
        assert!(!bright(0), "the nav bar goes secondary");
        let toolbar = row(22);
        assert!(
            toolbar.contains("?  Merger PR #195  wa/194-ajouter-les-badges → main"),
            "{toolbar}"
        );
        Ok(())
    }

    #[test]
    fn esc_on_the_merge_confirm_merges_nothing() {
        let mut app = weathr_with_branches();
        crate::app::update(&mut app, Msg::Select(BoardRow::Task(PR_194)));
        press_all(&mut app, &[KeyCode::Tab]);
        let esc = crate::screens::ActiveScreen::new(&app).on_key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(esc, Some(Msg::CloseField));
        assert_eq!(crate::app::update(&mut app, Msg::CloseField), crate::app::Flow::Continue);
        assert_eq!(app.field(), None);
    }

    #[test]
    fn space_on_the_done_section_picks_nothing() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::DoneSection));
        assert_eq!(press(&app, KeyCode::Char(' ')), None);
    }

    #[test]
    fn picked_rows_keep_their_colors_until_escape() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        press_all(
            &mut app,
            &[
                KeyCode::Down,
                KeyCode::Char(' '),
                KeyCode::Down,
                KeyCode::Char(' '),
            ],
        );
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(buffer[(4, 5)].fg, crate::theme::colors::DIM);
        assert_eq!(buffer[(4, 6)].fg, crate::theme::colors::RUNNING);
        press_all(&mut app, &[KeyCode::Esc]);
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(buffer[(4, 5)].fg, crate::theme::colors::SUCCESS);
        assert_eq!(app.selection(), None);
        Ok(())
    }

    #[test]
    fn the_toolbar_counts_the_picked_tasks() -> anyhow::Result<()> {
        let mut app = weathr_on_github();
        press_all(
            &mut app,
            &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
        );
        let backend = snapshot(&app, 80, 6)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn the_sprint_field_sits_above_its_keys() -> anyhow::Result<()> {
        let mut app = weathr_on_github();
        press_all(&mut app, &[KeyCode::Char('s'), KeyCode::Char('l')]);
        insta::assert_snapshot!(snapshot(&app, 80, 7)?);
        Ok(())
    }

    #[test]
    fn task_files_offer_sprint_and_cancel() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        insta::assert_snapshot!(snapshot(&app, 120, 6)?);
        press_all(&mut app, &[KeyCode::Char(' ')]);
        insta::assert_snapshot!(snapshot(&app, 120, 6)?);
        Ok(())
    }

    #[test]
    fn s_and_x_on_task_files_take_slugs() {
        let mut project = Project::new("/Users/me/Dev/notes");
        let login = TaskKey::Slug("add-login".to_owned());
        project.tasks = vec![Task::new(login.clone(), "Add login", TaskState::Todo)];
        let app = App::new(vec![project]);
        assert_eq!(
            press(&app, KeyCode::Char('s')),
            Some(Msg::OpenField(Purpose::Sprint(vec![login.clone()])))
        );
        assert_eq!(
            press(&app, KeyCode::Char('x')),
            Some(Msg::Cancel(vec![(std::path::PathBuf::from("/Users/me/Dev/notes"), login)]))
        );
    }

    /// Weathr on GitHub, its first task's lock left by `alice-mbp` 3 days ago.
    fn weathr_with_an_orphan() -> App {
        let holder = crate::domain::Holder {
            agent: "alice-mbp:/Users/alice/Dev/weathr".to_owned(),
            since: std::time::SystemTime::now() - std::time::Duration::from_hours(72),
        };
        let mut project = fixture::weathr();
        project.backend = crate::domain::Backend::Github;
        project.tasks[0].lock = Some(crate::domain::Lock {
            phase: crate::domain::LockPhase::Coding,
            holder: holder.clone(),
        });
        project.tasks[0].mark = Some(Mark::Orphan(holder));
        App::new(vec![project])
    }

    #[test]
    fn r_asks_to_release_an_orphan_lock() -> anyhow::Result<()> {
        let mut app = weathr_with_an_orphan();
        let toolbar = snapshot(&app, 120, 7)?;
        insta::assert_snapshot!(toolbar);
        press_all(&mut app, &[KeyCode::Char('R')]);
        insta::assert_snapshot!(snapshot(&app, 80, 8)?);
        Ok(())
    }

    #[test]
    fn r_off_an_orphan_row_does_nothing() {
        let mut app = weathr_with_an_orphan();
        press_all(&mut app, &[KeyCode::Down]);
        assert_eq!(press(&app, KeyCode::Char('R')), None);
        assert_eq!(press(&weathr_on_github(), KeyCode::Char('R')), None);
    }

    fn weathr_behind() -> App {
        let mut project = fixture::weathr();
        project.versions = Some(crate::domain::PluginVersions {
            stamp: None,
            installed: Some("0.42.1".to_owned()),
        });
        App::new(vec![project])
    }

    #[test]
    fn the_update_row_tops_the_board_and_enter_runs_it() -> anyhow::Result<()> {
        let app = weathr_behind();
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Act(Action::Update)));
        assert_eq!(press(&app, KeyCode::Char(' ')), None);
        insta::assert_snapshot!(snapshot(&app, 80, 8)?);
        Ok(())
    }

    #[test]
    fn a_pending_update_spins_and_takes_no_enter() -> anyhow::Result<()> {
        let mut app = weathr_behind();
        press_all(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.update_progress(), Some(JobProgress::Running));
        assert!(app.is_animating());
        assert_eq!(press(&app, KeyCode::Enter), None);
        insta::assert_snapshot!(snapshot(&app, 80, 8)?);
        Ok(())
    }

    #[test]
    fn a_project_without_config_offers_its_setup_until_it_asks() -> anyhow::Result<()> {
        let mut project = Project::new("/Users/me/Dev/weathr");
        project.needs_setup = true;
        let mut app = App::new(vec![project]);
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::SetUp));
        insta::assert_snapshot!(snapshot(&app, 90, 8)?);
        press_all(&mut app, &[KeyCode::Enter]);
        crate::app::update(&mut app, Msg::Detach);
        assert!(app.is_animating());
        let screen = format!("{}", snapshot(&app, 90, 8)?);
        assert!(screen.contains("⠋  Configurer whackagent"), "{screen}");
        Ok(())
    }

    #[test]
    fn the_focused_tabs_offer_their_own_keys() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        press_all(&mut app, &[KeyCode::Up]);
        assert_eq!(app.focus(), Focus::Projects);
        let screen = format!("{}", snapshot(&app, 90, 8)?);
        assert!(screen.contains("← → projet   x retirer   + ajouter un projet"), "{screen}");
        assert_eq!(
            crate::screens::ActiveScreen::new(&app).on_key(KeyCode::Char('x').into()),
            Some(Msg::RemoveProject)
        );
        Ok(())
    }

    #[test]
    fn without_a_project_the_board_offers_to_add_one() -> anyhow::Result<()> {
        let app = App::new(Vec::new());
        assert_eq!(
            press(&app, KeyCode::Char('+')),
            Some(Msg::Import(ImportMsg::Open))
        );
        insta::assert_snapshot!(snapshot(&app, 80, 8)?);
        Ok(())
    }

    /// Weathr behind, its update asked here and running as a job in a session at `status`: the
    /// app, and the project without that session.
    fn weathr_updating(status: crate::domain::SessionStatus) -> (App, Project) {
        let mut app = weathr_behind();
        press_all(&mut app, &[KeyCode::Enter]);
        let project = app.projects()[0].clone();
        let job = crate::domain::SessionId("c0fb7be2".to_owned()).job();
        crate::app::update(
            &mut app,
            Msg::UpdateStarted {
                root: project.root().to_path_buf(),
                job: Some(job.clone()),
            },
        );
        let mut running = project.clone();
        running.sessions = vec![crate::domain::Session {
            job: Some(job),
            status,
            ..crate::domain::Session::sample()
        }];
        crate::app::update(&mut app, Msg::Projects(vec![running]));
        (app, project)
    }

    fn with_status(app: &mut App, status: crate::domain::SessionStatus) {
        let mut project = app.projects()[0].clone();
        project.sessions[0].status = status;
        crate::app::update(app, Msg::Projects(vec![project]));
    }

    #[test]
    fn a_running_update_session_spins_and_takes_no_enter() {
        let (app, _) = weathr_updating(crate::domain::SessionStatus::Running);
        assert_eq!(app.update_progress(), Some(JobProgress::Running));
        assert_eq!(press(&app, KeyCode::Enter), None);
    }

    #[test]
    fn an_update_session_asking_shows_a_question_and_enter_opens_it() -> anyhow::Result<()> {
        let (mut app, _) = weathr_updating(crate::domain::SessionStatus::Running);
        with_status(&mut app, crate::domain::SessionStatus::Question);
        let session = crate::domain::Session::sample().id;
        assert_eq!(
            app.update_progress(),
            Some(JobProgress::Asking(&session))
        );
        assert_eq!(
            press(&app, KeyCode::Enter),
            Some(Msg::OpenSession(session.clone()))
        );
        let screen = snapshot(&app, 80, 8)?;
        let footer: String = (0..80).map(|x| screen.buffer()[(x, 7)].symbol()).collect();
        assert!(footer.contains("répondre"));
        insta::assert_snapshot!(screen);
        assert_eq!(
            crate::app::update(&mut app, Msg::OpenSession(session)),
            crate::app::Flow::Open(SessionTarget::Attach {
                job: crate::domain::SessionId("c0fb7be2".to_owned()).job()
            })
        );
        Ok(())
    }

    #[test]
    fn an_update_session_asking_pulses_its_question_mark() -> anyhow::Result<()> {
        let (mut app, _) = weathr_updating(crate::domain::SessionStatus::Question);
        let mark = |app: &App| -> anyhow::Result<_> {
            let screen = snapshot(app, 80, 8)?;
            let cell = &screen.buffer()[(4, 4)];
            Ok((cell.symbol().to_owned(), cell.fg))
        };
        assert_eq!(
            mark(&app)?,
            (
                crate::theme::glyphs::QUESTION.to_owned(),
                crate::theme::colors::QUESTION
            )
        );
        for _ in 0..5 {
            crate::app::update(&mut app, Msg::Tick);
        }
        assert_eq!(
            mark(&app)?,
            (
                crate::theme::glyphs::QUESTION.to_owned(),
                crate::theme::colors::QUESTION_DIM
            )
        );
        Ok(())
    }

    #[test]
    fn a_blocked_update_session_shows_a_question_too() {
        let (app, _) = weathr_updating(crate::domain::SessionStatus::Blocked);
        let session = crate::domain::Session::sample().id;
        assert_eq!(
            app.update_progress(),
            Some(JobProgress::Asking(&session))
        );
    }

    #[test]
    fn an_update_session_idle_before_its_prompt_stays_pending() {
        let (mut app, _) = weathr_updating(crate::domain::SessionStatus::Idle);
        assert_eq!(app.update_progress(), Some(JobProgress::Running));
        assert_eq!(press(&app, KeyCode::Enter), None);
        with_status(&mut app, crate::domain::SessionStatus::Running);
        with_status(&mut app, crate::domain::SessionStatus::Idle);
        assert_eq!(app.update_progress(), None);
    }

    #[test]
    fn the_update_is_offered_again_once_its_session_idles_without_a_task() {
        let (mut app, _) = weathr_updating(crate::domain::SessionStatus::Running);
        with_status(&mut app, crate::domain::SessionStatus::Idle);
        assert_eq!(app.update_progress(), None);
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Act(Action::Update)));
    }

    #[test]
    fn the_update_is_offered_again_once_its_job_ends_without_a_task() {
        let (mut app, project) = weathr_updating(crate::domain::SessionStatus::Running);
        let root = project.root().to_path_buf();
        crate::app::update(&mut app, Msg::Projects(vec![project]));
        assert_eq!(app.update_progress(), None);
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Act(Action::Update)));
        press_all(&mut app, &[KeyCode::Enter]);
        crate::app::update(&mut app, Msg::UpdateStarted { root, job: None });
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Act(Action::Update)));
    }

    #[test]
    fn off_the_update_row_enter_opens_the_conversation() -> anyhow::Result<()> {
        let mut app = weathr_behind();
        press_all(&mut app, &[KeyCode::Down]);
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Open(PR_194)));
        let toolbar = snapshot(&app, 80, 8)?;
        let footer: String = (0..80).map(|x| toolbar.buffer()[(x, 7)].symbol()).collect();
        assert!(footer.contains("conversation"));
        Ok(())
    }

    /// Weathr, the first sync over, whackagent `v1.1.0` out.
    fn weathr_with_a_release() -> App {
        let mut app = App::new(vec![fixture::weathr()]);
        update(&mut app, Msg::Progress(None));
        update(
            &mut app,
            Msg::Release(ReleaseMsg::Found("v1.1.0".to_owned())),
        );
        app
    }

    #[test]
    fn a_newer_release_shows_its_offer_and_shift_u_installs_it() -> anyhow::Result<()> {
        let app = weathr_with_a_release();
        assert_eq!(
            press(&app, KeyCode::Char(INSTALL_KEY)),
            Some(Msg::Release(ReleaseMsg::Install))
        );
        insta::assert_snapshot!(snapshot(&app, 80, 6)?);
        Ok(())
    }

    #[test]
    fn no_newer_release_shows_no_offer_and_shift_u_does_nothing() -> anyhow::Result<()> {
        let mut app = App::new(vec![fixture::weathr()]);
        update(&mut app, Msg::Progress(None));
        assert_eq!(press(&app, KeyCode::Char(INSTALL_KEY)), None);
        insta::assert_snapshot!(snapshot(&app, 80, 6)?);
        Ok(())
    }

    #[test]
    fn the_install_shows_its_step_in_place_of_the_sync() -> anyhow::Result<()> {
        let mut app = weathr_with_a_release();
        update(&mut app, Msg::Release(ReleaseMsg::Install));
        update(&mut app, Msg::Release(ReleaseMsg::Step(2)));
        update(&mut app, Msg::Refresh);
        update(&mut app, Msg::RefreshStarted);
        update(
            &mut app,
            Msg::Progress(Some(crate::app::SyncProgress { done: 1, total: 4 })),
        );
        assert!(matches!(press(&app, KeyCode::Down), Some(Msg::Select(_))));
        let backend = snapshot(&app, 100, 6)?;
        insta::assert_snapshot!(backend);
        let nav: String = (0..100)
            .map(|x| backend.buffer()[(x, 0)].symbol())
            .collect();
        assert!(nav.contains("Mise à jour") && nav.contains("2/3"));
        assert!(!nav.contains(SYNC_LABEL));
        Ok(())
    }

    fn snapshot(app: &App, width: u16, height: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = ratatui::Terminal::new(TestBackend::new(width, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                Board::new(app),
                frame.area(),
                &mut ScreenState::default(),
            );
        })?;
        Ok(terminal.backend().clone())
    }
}
