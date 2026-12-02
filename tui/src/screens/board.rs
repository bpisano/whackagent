use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

mod sections;
mod task_list;
mod task_row;

use sections::Sections;
use task_list::TaskList;

use crate::{
    app::{App, Msg, Side},
    components::{
        Badge, EmptyState, NavBar, PlacedLink, Progress, Shortcut, Tab, TabBar, TabState, Toolbar,
    },
    domain::{Project, Task, TaskKey},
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

const SHORTCUTS: [Shortcut; 12] = [
    Shortcut::new(glyphs::ENTER, "conversation"),
    Shortcut::new("n", "idée"),
    Shortcut::new("g", "griller"),
    Shortcut::new("a", "autopilot"),
    Shortcut::new("s", "sprint"),
    Shortcut::new("c", "close"),
    Shortcut::new("x", "annuler"),
    Shortcut::new("espace", "sélection"),
    Shortcut::new("[ ]", "projet"),
    Shortcut::new("{ }", "déplacer"),
    Shortcut::new(glyphs::TAB, "agents"),
    Shortcut::new("?", "aide"),
];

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

    /// The message `key` asks for on the board.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Char('?') => Some(Msg::ShowHelp),
            KeyCode::Char('r') => Some(Msg::Refresh),
            KeyCode::Char('q') => Some(Msg::Quit),
            KeyCode::Char(']' | 'l') | KeyCode::Right => Some(Msg::SwitchTab(Side::Right)),
            KeyCode::Char('[' | 'h') | KeyCode::Left => Some(Msg::SwitchTab(Side::Left)),
            KeyCode::Char('}') => Some(Msg::MoveTab(Side::Right)),
            KeyCode::Char('{') => Some(Msg::MoveTab(Side::Left)),
            KeyCode::Down | KeyCode::Char('j') => self.task_near(1).map(Msg::Select),
            KeyCode::Up | KeyCode::Char('k') => self.task_near(-1).map(Msg::Select),
            KeyCode::Enter => self.task_near(0).map(Msg::Open),
            _ => None,
        }
    }

    /// The key of the task `offset` rows from the cursor's.
    fn task_near(self, offset: isize) -> Option<TaskKey> {
        let tasks = self.tasks();
        let row = self.cursor_row(&tasks)?.checked_add_signed(offset)?;
        tasks.get(row).map(|task| task.key.clone())
    }

    fn tasks(self) -> Vec<&'a Task> {
        self.app
            .open_project()
            .map_or_else(Vec::new, |project| Sections::of(project).tasks().collect())
    }

    /// Row of the cursor: on the first task until the user moves it, or once its task is gone.
    fn cursor_row(self, tasks: &[&Task]) -> Option<usize> {
        if tasks.is_empty() {
            return None;
        }
        let cursor = self.app.cursor();
        Some(
            tasks
                .iter()
                .position(|task| Some(&task.key) == cursor)
                .unwrap_or_default(),
        )
    }

    fn cursor(self) -> Option<&'a TaskKey> {
        let tasks = self.tasks();
        let row = self.cursor_row(&tasks)?;
        tasks.get(row).map(|task| &task.key)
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
        if let Some(progress) = self.app.progress() {
            nav_bar =
                nav_bar.with_progress(Progress::new(SYNC_LABEL, progress.done, progress.total));
        }
        nav_bar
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
        let [nav, _, content, _, toolbar] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ])
        .areas(area);
        let [column] = Layout::horizontal([Constraint::Max(spacing::BOARD_MAX_WIDTH)])
            .flex(Flex::Start)
            .areas(content);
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
            Some(project) => TaskList::new(project, self.cursor()).render(body, buf, links),
        }
        Toolbar::new(&SHORTCUTS).render(toolbar, buf);
    }
}

fn is_empty(project: &Project) -> bool {
    project.tasks.is_empty()
}

#[cfg(test)]
mod fixture {
    use crate::domain::{PrState, Project, PullRequest, Task, TaskId, TaskKey, TaskState};

    fn task(number: u32, title: &str, state: TaskState) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, state)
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

    /// The weathr board of the prototype: two sprints, tasks in no sprint, five done.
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
            task(190, "Corriger le crash au lancement", TaskState::Done),
            task(188, "Ajouter Paris par défaut", TaskState::Done),
            task(185, "Changer la police des degrés", TaskState::Done),
            task(180, "Ajouter le widget", TaskState::Done),
        ];
        project
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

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

    const PR_194: TaskKey = TaskKey::Number(crate::domain::TaskId(194));
    const TASK_220: TaskKey = TaskKey::Number(crate::domain::TaskId(220));

    #[test]
    fn enter_opens_the_conversation_never_the_pr() {
        let mut app = weathr_then_quiet();
        let msg = press(&app, KeyCode::Enter);
        assert_eq!(msg, Some(Msg::Open(PR_194)));
        let flow = msg.map(|msg| crate::app::update(&mut app, msg));
        assert_eq!(flow, Some(crate::app::Flow::Open(PR_194)));
    }

    #[test]
    fn down_moves_the_cursor_to_the_next_row() {
        assert_eq!(
            press(&weathr_then_quiet(), KeyCode::Down),
            Some(Msg::Select(TASK_220))
        );
    }

    #[test]
    fn up_on_the_first_row_stays() {
        assert_eq!(press(&weathr_then_quiet(), KeyCode::Up), None);
    }

    #[test]
    fn the_cursor_comes_back_with_its_project() {
        let mut app = weathr_then_quiet();
        crate::app::update(&mut app, Msg::Select(TASK_220));
        for key in [KeyCode::Char(']'), KeyCode::Char('[')] {
            if let Some(msg) = press(&app, key) {
                crate::app::update(&mut app, msg);
            }
        }
        assert_eq!(press(&app, KeyCode::Enter), Some(Msg::Open(TASK_220)));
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
}
