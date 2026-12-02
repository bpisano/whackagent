use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

mod footer;
mod sections;
mod task_list;
mod task_row;

use footer::Footer;
use sections::Sections;
use task_list::TaskList;

use super::SessionsPanel;
use crate::{
    actions::Action,
    app::{App, BoardRow, Focus, Msg, Purpose, Side},
    components::{
        Badge, EmptyState, NavBar, PlacedLink, Progress, Shortcut, Tab, TabBar, TabState,
    },
    domain::{Project, Task, TaskId, TaskKey, TaskState},
    theme::{Tone, glyphs, spacing},
};

const TITLE: &str = "whackagent";
const SYNC_LABEL: &str = "synchro";

const EMPTY: EmptyState =
    EmptyState::new("Rien en cours.").with_next(Shortcut::new("n", "pour noter une idée"));
const LOADING: EmptyState = EmptyState::new("Chargement des projets…");
const UNREACHABLE: EmptyState =
    EmptyState::new("Tâches injoignables : board hors ligne, rien en cache.")
        .with_next(Shortcut::new("r", "pour réessayer"));
const STALE: Badge =
    Badge::new("données en cache · r réessayer", Tone::Warning).with_symbol(glyphs::STALE);

/// The open project's board, with the nav bar, the project tabs and the toolbar.
///
/// Drawn as a [`StatefulWidget`], it adds the PR links it shows to the links placed on the frame.
#[derive(Debug, Clone, Copy)]
pub struct Board<'a> {
    app: &'a App,
}

impl<'a> Board<'a> {
    /// The board of `app`.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on the board. Actions take the picked tasks, else the
    /// cursor's.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if self.app.field().is_some() {
            return Footer::on_field_key(key);
        }
        match key.code {
            KeyCode::Char('?') => Some(Msg::ShowHelp),
            KeyCode::Char('r') => Some(Msg::Refresh),
            KeyCode::Char('q') => Some(Msg::Quit),
            KeyCode::Tab => self.app.shows_sessions_panel().then_some(Msg::SwitchFocus),
            KeyCode::Char(']' | 'l') | KeyCode::Right => Some(Msg::SwitchTab(Side::Right)),
            KeyCode::Char('[' | 'h') | KeyCode::Left => Some(Msg::SwitchTab(Side::Left)),
            KeyCode::Char('}') => Some(Msg::MoveTab(Side::Right)),
            KeyCode::Char('{') => Some(Msg::MoveTab(Side::Left)),
            KeyCode::Down | KeyCode::Char('j') => self.row_near(1).map(Msg::Select),
            KeyCode::Up | KeyCode::Char('k') => self.row_near(-1).map(Msg::Select),
            KeyCode::Enter => self.row_near(0).map(|row| match row {
                BoardRow::Task(task) => Msg::Open(task),
                BoardRow::DoneSection => Msg::ToggleDone,
            }),
            KeyCode::Char('o') => match self.row_near(0)? {
                BoardRow::Task(task) => Some(Msg::ShowHistory(task)),
                BoardRow::DoneSection => None,
            },
            KeyCode::Char(' ') => self
                .cursor_task()
                .filter(|task| task.state.is_live())
                .map(|task| Msg::ToggleSelection(task.key.clone())),
            KeyCode::Esc => self.app.selection().map(|_| Msg::ClearSelection),
            KeyCode::Char('n') => self
                .app
                .open_project()
                .map(|_| Msg::OpenField(Purpose::Idea)),
            KeyCode::Char('s') => self
                .board_targets()
                .map(|tasks| Msg::OpenField(Purpose::Sprint(tasks))),
            KeyCode::Char('x') => self
                .board_targets()
                .map(|tasks| Msg::OpenField(Purpose::Cancel(tasks))),
            KeyCode::Char('a') => self
                .targets()
                .map(|tasks| Msg::Act(Action::Autopilot(tasks))),
            KeyCode::Char('g') => self.targets().map(|tasks| Msg::Act(Action::Grill(tasks))),
            KeyCode::Char('c') => self
                .cursor_task()
                .filter(|task| task.state == TaskState::ToClose)
                .map(|task| Msg::Act(Action::Close(task.key.clone()))),
            _ => None,
        }
    }

    /// The task under the cursor, none on the done section.
    fn cursor_task(self) -> Option<&'a Task> {
        let BoardRow::Task(key) = self.row_near(0)? else {
            return None;
        };
        self.app
            .open_project()?
            .tasks
            .iter()
            .find(|task| task.key == key)
    }

    /// The picked tasks, else the cursor's live task.
    fn targets(self) -> Option<Vec<TaskKey>> {
        match self.app.selection() {
            Some(selection) => Some(selection.tasks().cloned().collect()),
            None => self
                .cursor_task()
                .filter(|task| task.state.is_live())
                .map(|task| vec![task.key.clone()]),
        }
    }

    /// The numbers of [`Self::targets`], none without a board script to change them.
    fn board_targets(self) -> Option<Vec<TaskId>> {
        let has_board = self
            .app
            .open_project()
            .is_some_and(|project| project.backend.has_board());
        let tasks: Vec<TaskId> = self
            .targets()
            .filter(|_| has_board)?
            .iter()
            .filter_map(|task| match task {
                TaskKey::Number(id) => Some(*id),
                TaskKey::Slug(_) => None,
            })
            .collect();
        (!tasks.is_empty()).then_some(tasks)
    }

    /// The row `offset` rows from the cursor's.
    fn row_near(self, offset: isize) -> Option<BoardRow> {
        let rows = self.rows();
        let row = self.cursor_row(&rows)?.checked_add_signed(offset)?;
        rows.get(row).cloned()
    }

    fn rows(self) -> Vec<BoardRow> {
        self.app.open_project().map_or_else(Vec::new, |project| {
            Sections::of(project).rows(self.app.is_done_unfolded())
        })
    }

    /// Row of the cursor: on the first row until the user moves it, or once its row is gone.
    fn cursor_row(self, rows: &[BoardRow]) -> Option<usize> {
        if rows.is_empty() {
            return None;
        }
        let cursor = self.app.cursor();
        Some(
            rows.iter()
                .position(|row| Some(row) == cursor)
                .unwrap_or_default(),
        )
    }

    fn nav_bar(self) -> NavBar<'a> {
        let mut nav_bar = NavBar::new(TITLE);
        if self
            .app
            .open_project()
            .is_some_and(|project| project.stale && !is_empty(project))
        {
            nav_bar = nav_bar.with_notice(STALE);
        }
        if let Some(notice) = self.app.notice() {
            nav_bar = nav_bar.with_notice(Badge::new(notice, Tone::Danger));
        }
        if let Some(progress) = self.app.progress() {
            nav_bar = nav_bar.with_progress(
                Progress::new(SYNC_LABEL, progress.done, progress.total)
                    .with_spinner(glyphs::spinner(self.app.frame())),
            );
        }
        nav_bar
    }

    /// The board column, capped at its widest; with the agents panel, the board fills what the
    /// panel leaves and the panel sits at the right end.
    fn columns(self, area: Rect) -> (Rect, Option<Rect>) {
        if !self.app.shows_sessions_panel() {
            let [column] = Layout::horizontal([Constraint::Max(spacing::BOARD_MAX_WIDTH)])
                .flex(Flex::Start)
                .areas(area);
            return (column, None);
        }
        let [column, _, panel] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spacing::PANEL_GAP),
            Constraint::Length(panel_width(area.width)),
        ])
        .areas(area);
        (column, Some(panel))
    }

    fn tabs(self) -> Vec<Tab<'a>> {
        self.app
            .projects()
            .iter()
            .enumerate()
            .map(|(index, project)| {
                let state = if Some(index) == self.app.open() {
                    TabState::Open
                } else if project.is_active() {
                    TabState::Busy
                } else {
                    TabState::Quiet
                };
                Tab::new(project.name(), state)
            })
            .collect()
    }
}

impl StatefulWidget for Board<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let footer = Footer::new(self.app);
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

        self.nav_bar().render(nav, buf);
        TabBar::new(&self.tabs()).render(tabs, buf);
        match self.app.open_project() {
            _ if self.app.is_loading() => LOADING.render(body, buf),
            None => EMPTY.render(body, buf),
            Some(project) if is_empty(project) && project.stale => UNREACHABLE.render(body, buf),
            Some(project) if is_empty(project) => EMPTY.render(body, buf),
            Some(project) => {
                let cursor = (self.app.focus() == Focus::Board)
                    .then(|| self.row_near(0))
                    .flatten();
                TaskList::new(
                    project,
                    cursor.as_ref(),
                    self.app.is_done_unfolded(),
                    self.app.frame(),
                )
                .with_selection(self.app.selection())
                .render(body, buf, links);
            }
        }
        if let Some(panel) = panel {
            SessionsPanel::new(self.app).render(panel, buf);
        }
        footer.render(footer_area, buf);
    }
}

/// The agents panel's share of `width`, within its bounds.
fn panel_width(width: u16) -> u16 {
    let share = (u32::from(width) * u32::from(spacing::PANEL_WIDTH_PERCENT) + 50) / 100;
    u16::try_from(share)
        .unwrap_or(u16::MAX)
        .clamp(spacing::PANEL_MIN_WIDTH, spacing::PANEL_MAX_WIDTH)
}

fn is_empty(project: &Project) -> bool {
    project.tasks.is_empty()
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
    use crate::domain::{SessionTarget, TaskId, TaskKey};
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
    fn tab_moves_the_focus_when_the_panel_shows() {
        let mut app = App::new(Vec::new());
        crate::app::update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        assert_eq!(press(&app, KeyCode::Tab), Some(Msg::SwitchFocus));
    }

    #[test]
    fn the_panel_takes_its_share_of_the_screen_within_bounds() {
        assert_eq!(panel_width(102), spacing::PANEL_MIN_WIDTH);
        assert_eq!(panel_width(158), 44);
        assert_eq!(panel_width(400), spacing::PANEL_MAX_WIDTH);
    }

    #[test]
    fn tab_does_nothing_while_the_panel_is_hidden() {
        assert_eq!(press(&App::new(Vec::new()), KeyCode::Tab), None);
    }

    #[test]
    fn r_refreshes() {
        assert_eq!(
            press(&App::new(Vec::new()), KeyCode::Char('r')),
            Some(Msg::Refresh)
        );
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
            command: "/wa-close #194".to_owned(),
            cwd: "/Users/me/Dev/weathr".into(),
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
    fn o_shows_the_history_of_the_task_under_the_cursor() {
        assert_eq!(
            press(&weathr_then_quiet(), KeyCode::Char('o')),
            Some(Msg::ShowHistory(PR_194))
        );
    }

    #[test]
    fn o_on_the_done_section_does_nothing() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::DoneSection));
        assert_eq!(press(&app, KeyCode::Char('o')), None);
    }

    #[test]
    fn down_moves_the_cursor_to_the_next_row() {
        assert_eq!(
            press(&weathr_then_quiet(), KeyCode::Down),
            Some(Msg::Select(BoardRow::Task(TASK_219)))
        );
    }

    #[test]
    fn up_on_the_first_row_stays() {
        assert_eq!(press(&weathr_then_quiet(), KeyCode::Up), None);
    }

    #[test]
    fn the_cursor_comes_back_with_its_project() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(BoardRow::Task(TASK_219)));
        for key in [KeyCode::Char(']'), KeyCode::Char('[')] {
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
    fn braces_move_the_open_tab() {
        let app = weathr_then_quiet();
        assert_eq!(
            press(&app, KeyCode::Char('}')),
            Some(Msg::MoveTab(Side::Right))
        );
        assert_eq!(
            press(&app, KeyCode::Char('{')),
            Some(Msg::MoveTab(Side::Left))
        );
    }

    fn draw(app: &App, width: u16, height: u16) -> anyhow::Result<(Buffer, Vec<PlacedLink>)> {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))?;
        let mut links = Vec::new();
        terminal.draw(|frame| {
            frame.render_stateful_widget(Board::new(app), frame.area(), &mut links);
        })?;
        Ok((terminal.backend().buffer().clone(), links))
    }

    #[test]
    fn a_quiet_project_shows_a_grey_tab() -> anyhow::Result<()> {
        let mut app = weathr_then_quiet();
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(buffer[(11, 2)].fg, crate::theme::colors::DIM);
        crate::app::update(&mut app, Msg::SwitchTab(Side::Right));
        let (buffer, _) = draw(&app, 80, 24)?;
        assert_eq!(buffer[(1, 2)].fg, crate::theme::colors::project("weathr"));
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
            if let Some(msg) = press(app, code) {
                crate::app::update(app, msg);
            }
        }
    }

    fn weathr_on_github() -> App {
        let mut project = fixture::weathr();
        project.backend = crate::domain::Backend::Github;
        App::new(vec![project])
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
        assert_eq!(buffer[(4, 7)].fg, crate::theme::colors::RUNNING);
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
    fn task_files_leave_out_sprint_and_cancel() -> anyhow::Result<()> {
        insta::assert_snapshot!(snapshot(&weathr_then_quiet(), 80, 6)?);
        Ok(())
    }

    fn snapshot(app: &App, width: u16, height: u16) -> anyhow::Result<TestBackend> {
        let mut terminal = ratatui::Terminal::new(TestBackend::new(width, height))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(Board::new(app), frame.area(), &mut Vec::new());
        })?;
        Ok(terminal.backend().clone())
    }
}
