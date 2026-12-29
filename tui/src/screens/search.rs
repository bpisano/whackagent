//! Search: the rows it walks on screen, top left first, and the keys it takes.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::{Board, Conversation, ImportProject, Inbox};
use crate::{
    app::{App, Focus, Mode, Msg, Search, SearchHit, SearchMsg, ConversationFocus},
    components::Edit,
};

/// What the search does with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SearchKey {
    /// The search takes the key, asking for this message if any.
    Taken(Option<Msg>),
    /// The search leaves the key to the screen.
    Passed,
}

/// What the search does with `key`. `/` opens it; while typing, it takes every key; while
/// walking the matches, `n`, `b`, `/` and `esc`.
pub(super) fn on_key(app: &App, key: KeyEvent) -> SearchKey {
    if app.field().is_some() || !searchable(app) {
        return SearchKey::Passed;
    }
    let Some(search) = app.search() else {
        return if key.code == KeyCode::Char('/') {
            SearchKey::Taken(Some(Msg::Search(SearchMsg::Open)))
        } else {
            SearchKey::Passed
        };
    };
    let msg = if search.is_browsing() {
        match key.code {
            KeyCode::Char('n') => next(app, search, false).map(SearchMsg::Focus),
            KeyCode::Char('b') => next(app, search, true).map(SearchMsg::Focus),
            KeyCode::Char('/') => Some(SearchMsg::Open),
            KeyCode::Esc => Some(SearchMsg::TypeAgain),
            _ => return SearchKey::Passed,
        }
    } else {
        match key.code {
            KeyCode::Esc => Some(SearchMsg::Close),
            KeyCode::Enter => Some(SearchMsg::Browse(
                scope(app, search)
                    .into_iter()
                    .find_map(|(row, found)| found.then_some(row)),
            )),
            KeyCode::Up => Some(SearchMsg::Older),
            KeyCode::Down => Some(SearchMsg::Newer),
            _ => Edit::from_key(key).map(SearchMsg::Edit),
        }
    };
    SearchKey::Taken(msg.map(Msg::Search))
}

/// How many rows on screen `search` finds.
pub(super) fn found(app: &App, search: &Search) -> usize {
    scope(app, search).iter().filter(|(_, found)| *found).count()
}

/// Where a search applies: the board and the inbox, the import view, or a conversation's panel
/// while it has the keys.
fn searchable(app: &App) -> bool {
    match app.mode() {
        Mode::Board | Mode::Import => true,
        Mode::Conversation => app.conversation_focus() == ConversationFocus::Tasks,
        Mode::Help | Mode::ProjectDetails | Mode::MoveTasks => false,
    }
}

/// The rows the search walks on screen in reading order, each with whether `search` finds it:
/// the board then the inbox, the import view, or the conversation's panel.
fn scope(app: &App, search: &Search) -> Vec<(SearchHit, bool)> {
    if app.mode() == Mode::Conversation {
        return Conversation::new(app, None)
            .search_rows(search)
            .into_iter()
            .map(|(row, found)| (SearchHit::Panel(row), found))
            .collect();
    }
    if app.mode() == Mode::Import {
        return ImportProject::new(app)
            .search_rows(search)
            .into_iter()
            .map(|(row, found)| (SearchHit::Import(row), found))
            .collect();
    }
    let board = Board::new(app)
        .search_rows(search)
        .into_iter()
        .map(|(row, found)| (SearchHit::Board(row), found));
    let inbox = if app.shows_sessions_panel() {
        Inbox::new(app).search_rows(search)
    } else {
        Vec::new()
    };
    let inbox = inbox
        .into_iter()
        .map(|(row, found)| (SearchHit::Inbox(row), found));
    board.chain(inbox).collect()
}

/// The row under the cursor of the list that has the keys.
fn here(app: &App) -> Option<SearchHit> {
    match (app.mode(), app.focus()) {
        (Mode::Conversation, _) => Conversation::new(app, None)
            .cursor_row()
            .map(SearchHit::Panel),
        (Mode::Import, _) => ImportProject::new(app).cursor().map(SearchHit::Import),
        (_, Focus::Sessions) => Inbox::new(app).cursor_row().map(SearchHit::Inbox),
        _ => Board::new(app).cursor().map(SearchHit::Board),
    }
}

/// The match after the cursor, or before it when `back`, around the end; none when the search
/// finds nothing.
fn next(app: &App, search: &Search, back: bool) -> Option<SearchHit> {
    let rows = scope(app, search);
    let count = rows.len();
    let at = here(app).and_then(|here| rows.iter().position(|(row, _)| *row == here));
    // Off every row, the walk starts from the first one, or the last one going back.
    let at = at.unwrap_or(if back { 0 } else { count.saturating_sub(1) });
    (1..=count)
        .map(|step| {
            if back {
                (at + count - step) % count
            } else {
                (at + step) % count
            }
        })
        .find_map(|index| {
            let (row, found) = &rows[index];
            found.then(|| row.clone())
        })
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::{
        app::{BoardRow, PanelRow, update},
        components::snapshot::styled,
        domain::{
            Project, Session, SessionId, SessionStatus, Task, TaskId, TaskKey, TaskState,
            WorkspaceId, Workspaces,
        },
        screens::{ActiveScreen, ScreenState},
        theme::{spacing, styles},
    };

    const JOURNAL: &str = r#"{"event":"launch","ws":"W1","command":"/wa-task","project":"/repo"}
{"event":"job","ws":"W1","job":"s1"}"#;

    fn task(number: u32, title: &str) -> Task {
        Task::new(TaskKey::Number(TaskId(number)), title, TaskState::Todo)
    }

    fn row(number: u32) -> BoardRow {
        BoardRow::Task(TaskKey::Number(TaskId(number)))
    }

    /// `/repo` with `tasks` on its board, and in the inbox W1, whose background session speeds
    /// up timing.
    fn searched(tasks: Vec<Task>) -> App {
        let mut project = Project::new("/repo");
        project.tasks = tasks;
        project.sessions = vec![Session {
            id: SessionId("s1".to_owned()),
            title: "Speed up timing".to_owned(),
            status: SessionStatus::Idle,
            job: Some(SessionId("s1".to_owned()).job()),
            ..Session::sample()
        }];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Workspaces(Workspaces::fold(JOURNAL)));
        update(&mut app, Msg::Resize(spacing::PANEL_MIN_SCREEN_WIDTH));
        app
    }

    /// `#1 Add timeline` and `#2 Fix login` on the board.
    fn two_found() -> App {
        searched(vec![task(1, "Add timeline"), task(2, "Fix login")])
    }

    fn press(app: &mut App, key: impl Into<KeyEvent>) {
        if let Some(msg) = ActiveScreen::new(app).on_key(key.into()) {
            update(app, msg);
        }
    }

    fn type_in(app: &mut App, text: &str) {
        text.chars().for_each(|letter| press(app, KeyCode::Char(letter)));
    }

    fn draw(app: &App) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(spacing::PANEL_MIN_SCREEN_WIDTH, 12))?;
        terminal.draw(|frame| {
            let screen = ActiveScreen::new(app);
            frame.render_stateful_widget(screen, frame.area(), &mut ScreenState::default());
        })?;
        Ok(terminal.backend().clone())
    }

    fn line(backend: &TestBackend, y: u16) -> String {
        let width = backend.buffer().area.width;
        (0..width).map(|x| backend.buffer()[(x, y)].symbol()).collect()
    }

    /// Where `text` first shows, none when it doesn't.
    fn place(backend: &TestBackend, text: &str) -> Option<(u16, u16)> {
        (0..backend.buffer().area.height).find_map(|y| {
            let line = line(backend, y);
            let at = line.find(text)?;
            Some((u16::try_from(line[..at].chars().count()).ok()?, y))
        })
    }

    #[test]
    fn slash_opens_the_search_with_no_count_until_a_query_finds_rows() -> anyhow::Result<()> {
        let mut app = two_found();
        press(&mut app, KeyCode::Char('/'));
        let backend = draw(&app)?;
        assert_eq!(line(&backend, 9).trim_end(), " Search :");
        type_in(&mut app, "tim");
        let backend = draw(&app)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        let Some((x, y)) = place(&backend, "timeline") else {
            panic!("#1 shows");
        };
        assert!(styled(&buffer[(x, y)], styles::FOUND));
        assert!(!styled(&buffer[(x + 3, y)], styles::FOUND));
        let Some((x, y)) = place(&backend, "timing") else {
            panic!("W1 shows");
        };
        assert!(styled(&buffer[(x + 2, y)], styles::FOUND));
        Ok(())
    }

    #[test]
    fn enter_goes_to_the_first_match_then_n_and_b_walk_them_into_the_inbox() {
        let mut app = searched(vec![task(1, "Add timeline"), task(2, "Fix login"), task(3, "Tidy timeouts")]);
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "tim");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.focus(), app.cursor()), (Focus::Board, Some(&row(1))));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(app.cursor(), Some(&row(3)));
        press(&mut app, KeyCode::Char('n'));
        let w1 = PanelRow::Workspace(WorkspaceId("W1".to_owned()));
        assert_eq!((app.focus(), app.panel_cursor()), (Focus::Sessions, Some(&w1)));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!((app.focus(), app.cursor()), (Focus::Board, Some(&row(1))));
        press(&mut app, KeyCode::Char('b'));
        assert_eq!(app.focus(), Focus::Sessions);
    }

    #[test]
    fn esc_while_walking_types_the_query_again_and_esc_again_closes() {
        let mut app = two_found();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "tim");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        let search = app.search().map(|search| (search.query(), search.is_browsing()));
        assert_eq!(search, Some(("tim", false)));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.search(), None);
    }

    #[test]
    fn up_brings_back_the_last_query() {
        let mut app = two_found();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "tim");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Up);
        assert_eq!(app.search().map(Search::query), Some("tim"));
    }

    #[test]
    fn enter_on_a_workspace_while_searching_closes_the_search() {
        let mut app = two_found();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "timing");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.focus(), Focus::Sessions);
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.mode(), app.search()), (Mode::Conversation, None));
    }

    #[test]
    fn a_search_finds_archived_workspaces_too() {
        let mut app = two_found();
        let archived = format!("{JOURNAL}\n{{\"event\":\"archive\",\"ws\":\"W1\"}}");
        update(&mut app, Msg::Workspaces(Workspaces::fold(&archived)));
        assert_eq!(app.inbox(), Vec::new());
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "timing");
        assert_eq!(app.inbox().len(), 1);
        assert_eq!(app.search().map(|search| found(&app, search)), Some(1));
    }
}
