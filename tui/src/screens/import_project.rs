use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    text::{Line, Span},
    widgets::{StatefulWidget, Widget},
};
use unicode_width::UnicodeWidthStr;

use super::{
    board::{BROWSE_SHORTCUTS, SEARCH_SHORTCUTS, TITLE, TYPE_AGAIN},
    prompt::Prompt,
    search,
};
use crate::{
    app::{App, ImportMsg, ImportRow, Msg, Search},
    components::{Badge, Found, List, ListLine, ListMove, NavBar, Row, Scroll, Shortcut, Toolbar},
    domain::{Folder, FolderRow},
    theme::{Tone, glyphs, spacing},
};

const SUBTITLE: &str = "Ajouter un projet";
const SUGGESTIONS: &str = "Suggestions";
const FOLDERS: &str = "Dossiers";
const NOTHING_FOUND: &str = "Aucun résultat";
const ADDED: &str = "ajouté";
const CONFIGURED: &str = ".whackagent";

const ADD: Shortcut = Shortcut::new("+", "ajouter");
const GO: Shortcut = Shortcut::new("+", "ouvrir");
const UNFOLD: Shortcut = Shortcut::new(glyphs::ENTER, "déplier");
const FOLD: Shortcut = Shortcut::new(glyphs::ENTER, "replier");
const SEARCH: Shortcut = Shortcut::new("/", "search");
const CLOSE: Shortcut = Shortcut::new("esc", "fermer");

/// The view adding a project, over the whole screen: the configured projects without a tab,
/// then the folders of the home, on one page that scrolls.
#[derive(Debug)]
pub struct ImportProject<'a> {
    app: &'a App,
    suggestions: Vec<&'a Folder>,
    folders: Vec<FolderRow<'a>>,
}

/// One line of the page.
#[derive(Debug, Clone, Copy)]
enum PageLine<'a> {
    Blank,
    Title(&'static str),
    NothingFound,
    Suggestion(&'a Folder),
    Folder(&'a FolderRow<'a>),
}

impl PageLine<'_> {
    fn row(&self) -> Option<ImportRow> {
        match self {
            Self::Blank | Self::Title(_) | Self::NothingFound => None,
            Self::Suggestion(folder) => Some(ImportRow::Suggestion(folder.path.clone())),
            Self::Folder(row) => Some(ImportRow::Folder(row.folder.path.clone())),
        }
    }

    fn list_line(&self) -> ListLine<ImportRow> {
        match (self, self.row()) {
            (_, Some(row)) => ListLine::Row(row),
            (Self::Blank, None) => ListLine::Blank,
            (_, None) => ListLine::Text,
        }
    }
}

impl<'a> ImportProject<'a> {
    /// The view of `app`.
    #[must_use]
    pub fn new(app: &'a App) -> Self {
        Self {
            app,
            suggestions: app.suggestions(),
            folders: app.folder_rows(),
        }
    }

    /// The message `key` asks for.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        if key.code == KeyCode::Esc {
            return Some(Msg::Import(ImportMsg::Close));
        }
        let cursor = self.cursor()?;
        let msg = if let Some(to) = ListMove::from_key(key) {
            let list = List::new(self.lines().iter().map(PageLine::list_line).collect());
            ImportMsg::Select(list.moved(&cursor, to)?.clone())
        } else {
            match key.code {
                KeyCode::Char('+') => ImportMsg::Add(cursor.path().to_path_buf()),
                KeyCode::Enter => self.enter(&cursor)?,
                KeyCode::Right | KeyCode::Char('l') => self.go_in(&cursor)?,
                KeyCode::Left | KeyCode::Char('h') => self.go_out(&cursor)?,
                _ => return None,
            }
        };
        Some(Msg::Import(msg))
    }

    /// `↵`: adds a suggestion; folds or unfolds a folder, unfolding it out of a search.
    fn enter(&self, cursor: &ImportRow) -> Option<ImportMsg> {
        let path = cursor.path().to_path_buf();
        let Some(folder) = self.folder(cursor) else {
            return Some(ImportMsg::Add(path));
        };
        if self.is_searching() {
            return Some(ImportMsg::Unfold(path));
        }
        Some(if folder.unfolded? {
            ImportMsg::Fold(path)
        } else {
            ImportMsg::Unfold(path)
        })
    }

    /// `→`: unfolds a folder, goes to the first one it holds once unfolded.
    fn go_in(&self, cursor: &ImportRow) -> Option<ImportMsg> {
        let at = self.place(cursor)?;
        if self.folders[at].unfolded? {
            let first = self.folders.get(at + 1)?;
            Some(ImportMsg::Select(ImportRow::Folder(first.folder.path.clone())))
        } else {
            // A search shows every way to what it found: the rest stays folded.
            (!self.is_searching()).then(|| ImportMsg::Unfold(cursor.path().to_path_buf()))
        }
    }

    /// `←`: folds a folder, goes to the one holding it once folded.
    fn go_out(&self, cursor: &ImportRow) -> Option<ImportMsg> {
        let folder = self.folder(cursor)?;
        if folder.unfolded == Some(true) && !self.is_searching() {
            return Some(ImportMsg::Fold(cursor.path().to_path_buf()));
        }
        let parent = ImportRow::Folder(cursor.path().parent()?.to_path_buf());
        self.place(&parent)?;
        Some(ImportMsg::Select(parent))
    }

    /// Its rows in reading order, each with whether `search` finds it.
    pub(super) fn search_rows(&self, search: &Search) -> Vec<(ImportRow, bool)> {
        let suggestions = self.suggestions.iter().map(|folder| {
            let row = ImportRow::Suggestion(folder.path.clone());
            (row, search.finds(&folder.name))
        });
        let folders = self
            .folders
            .iter()
            .map(|row| (ImportRow::Folder(row.folder.path.clone()), row.is_found));
        suggestions.chain(folders).collect()
    }

    /// The row of the cursor: the first row until the user moves it, or once its row is gone.
    pub(super) fn cursor(&self) -> Option<ImportRow> {
        let kept = self.app.import().cursor().filter(|row| match row {
            ImportRow::Suggestion(path) => {
                self.suggestions.iter().any(|folder| folder.path == *path)
            }
            ImportRow::Folder(_) => self.place(row).is_some(),
        });
        kept.cloned()
            .or_else(|| self.lines().iter().find_map(PageLine::row))
    }

    /// The place of `row` among the folders, none for a suggestion or a folder not shown.
    fn place(&self, row: &ImportRow) -> Option<usize> {
        let ImportRow::Folder(path) = row else {
            return None;
        };
        self.folders.iter().position(|row| row.folder.path == *path)
    }

    fn folder(&self, row: &ImportRow) -> Option<&FolderRow<'a>> {
        self.folders.get(self.place(row)?)
    }

    fn search(&self) -> Option<&'a Search> {
        self.app.search().filter(|search| !search.query().is_empty())
    }

    fn is_searching(&self) -> bool {
        self.search().is_some()
    }

    fn lines(&self) -> Vec<PageLine<'_>> {
        let mut lines = Vec::new();
        if !self.suggestions.is_empty() {
            lines.extend([PageLine::Title(SUGGESTIONS), PageLine::Blank]);
            lines.extend(self.suggestions.iter().map(|folder| PageLine::Suggestion(folder)));
            lines.extend([PageLine::Blank, PageLine::Blank]);
        }
        lines.extend([PageLine::Title(FOLDERS), PageLine::Blank]);
        if self.folders.is_empty() && self.is_searching() {
            lines.push(PageLine::NothingFound);
        }
        lines.extend(self.folders.iter().map(PageLine::Folder));
        lines
    }

    fn shortcuts(&self, cursor: Option<&ImportRow>) -> Vec<Shortcut<'static>> {
        let browsing = match self.app.search() {
            Some(search) if !search.is_browsing() => return SEARCH_SHORTCUTS.to_vec(),
            search => search.is_some(),
        };
        let add = cursor.map(|row| if self.app.is_added(row.path()) { GO } else { ADD });
        let fold = cursor.and_then(|row| self.folder(row)).and_then(|row| {
            row.unfolded
                .map(|unfolded| if unfolded && !browsing { FOLD } else { UNFOLD })
        });
        let mut shortcuts = Vec::new();
        if browsing {
            shortcuts.extend(BROWSE_SHORTCUTS);
        }
        shortcuts.extend(add.into_iter().chain(fold));
        shortcuts.extend(if browsing {
            vec![TYPE_AGAIN]
        } else {
            vec![SEARCH, CLOSE]
        });
        shortcuts
    }

    fn draw_line(&self, line: &PageLine, cursor: Option<&ImportRow>, area: Rect, buf: &mut Buffer) {
        match line {
            PageLine::Blank => {}
            PageLine::Title(title) => {
                let holds_cursor =
                    matches!(cursor, Some(ImportRow::Suggestion(_))) == (*title == SUGGESTIONS);
                let tone = if holds_cursor { Tone::Strong } else { Tone::Dim };
                Span::styled(*title, tone).render(area, buf);
            }
            PageLine::NothingFound => {
                Line::styled(NOTHING_FOUND, Tone::Dim).render(inset(area, spacing::ROW_INDENT), buf);
            }
            PageLine::Suggestion(folder) => {
                let row = Row::new(Badge::new(" ", Tone::Dim), &folder.name).flush().tight();
                let selected = line.row().as_ref() == cursor;
                draw_row(&row, selected, area, buf);
                if self.search().is_some_and(|search| search.finds(&folder.name)) {
                    self.mark(&folder.name, spacing::ROW_INDENT, area, buf);
                }
                let widest = self.suggestions.iter().map(|folder| folder.name.width()).max();
                let column = count(widest.unwrap_or_default())
                    .saturating_add(spacing::ROW_INDENT + spacing::PATH_GAP);
                let parent = folder.path.parent().unwrap_or(&folder.path);
                Span::styled(self.app.import().folders().shortened(parent), Tone::Dim)
                    .render(inset(area, column), buf);
            }
            PageLine::Folder(row) => {
                self.draw_folder(row, line.row().as_ref() == cursor, area, buf);
            }
        }
    }

    fn draw_folder(&self, row: &FolderRow, selected: bool, area: Rect, buf: &mut Buffer) {
        let glyph = match row.unfolded {
            Some(true) => glyphs::UNFOLDED,
            Some(false) => glyphs::FOLDED,
            None => " ",
        };
        let is_added = self.app.is_added(&row.folder.path);
        let tone = if is_added || self.is_searching() && !row.is_found {
            Tone::Dim
        } else {
            Tone::Normal
        };
        let badges: Vec<Badge> = if is_added {
            vec![Badge::new(ADDED, Tone::Dim)]
        } else if row.folder.is_configured {
            vec![Badge::new(CONFIGURED, Tone::Dim)]
        } else {
            Vec::new()
        };
        let guide = guide(&row.lasts);
        let mut lead = spacing::ROW_INDENT + 1 + spacing::WORD_GAP;
        let mut shown = Row::new(Badge::new(glyph, Tone::Dim), &row.folder.name)
            .tight()
            .with_title_tone(tone)
            .with_badges(&badges);
        if !guide.is_empty() {
            shown = shown.with_guide(&guide);
            lead += count(guide.width()) + spacing::WORD_GAP;
        }
        draw_row(&shown, selected, area, buf);
        if row.is_found {
            self.mark(&row.folder.name, lead, area, buf);
        }
    }

    /// Marks what the search found in `name`, drawn `lead` cells in `area`.
    fn mark(&self, name: &str, lead: u16, area: Rect, buf: &mut Buffer) {
        if let Some(search) = self.search() {
            let shown = inset(area, lead);
            let width = shown.width.min(count(name.width()));
            Found::new(search.query()).mark(Rect { width, ..shown }, buf);
        }
    }
}

impl StatefulWidget for ImportProject<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Self::State) {
        let prompt = self.app.search().map(|search| Prompt::Search {
            search,
            found: search::found(self.app, search),
        });
        let [nav, _, content, _, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Fill(1),
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(if prompt.is_some() { 2 } else { 1 }),
        ])
        .areas(area);
        let [page] = Layout::horizontal([Constraint::Max(spacing::BOARD_MAX_WIDTH)])
            .flex(Flex::Start)
            .areas(content);
        NavBar::new(TITLE).with_subtitle(SUBTITLE).render(nav, buf);

        let cursor = self.cursor();
        let lines = self.lines();
        let list = List::new(lines.iter().map(PageLine::list_line).collect());
        let cursor_line = cursor.as_ref().and_then(|row| list.line_of(row));
        // Only the lines in view are drawn: a search may find thousands of folders.
        let top = scroll.follow(cursor_line, page.height, list.height());
        for (line, row) in lines.iter().skip(usize::from(top)).zip(page.rows()) {
            self.draw_line(line, cursor.as_ref(), row, buf);
        }

        let [bar, hints] = Prompt::split(prompt.as_ref(), footer);
        if let Some(prompt) = &prompt {
            prompt.render(bar, buf);
        }
        Toolbar::new(&self.shortcuts(cursor.as_ref())).render(hints, buf);
    }
}

fn draw_row(row: &Row, selected: bool, area: Rect, buf: &mut Buffer) {
    let row = if selected { row.selected() } else { *row };
    StatefulWidget::render(row, area, buf, &mut Vec::new());
}

/// The wires leading to a folder: `│  ├─`. None at the top level.
fn guide(lasts: &[bool]) -> String {
    let Some((is_last, above)) = lasts.split_last() else {
        return String::new();
    };
    let rails = above.iter().map(|&is_last| {
        if is_last {
            glyphs::TREE_SPACE
        } else {
            glyphs::TREE_RAIL
        }
    });
    let end = if *is_last {
        glyphs::TREE_LAST
    } else {
        glyphs::TREE_BRANCH
    };
    rails.chain([end]).collect()
}

/// `area` less its first `cells` columns.
fn inset(area: Rect, cells: u16) -> Rect {
    let [_, inset] =
        Layout::horizontal([Constraint::Length(cells), Constraint::Fill(1)]).areas(area);
    inset
}

fn count(cells: usize) -> u16 {
    u16::try_from(cells).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Focus, Mode, update},
        components::snapshot::styled,
        domain::{FolderListing, Project},
        screens::{ActiveScreen, ScreenState},
        theme::styles,
    };
    use ratatui::{Terminal, backend::TestBackend};
    use std::path::{Path, PathBuf};

    fn listing(parent: &str, names: &[&str], configured: &[&str]) -> FolderListing {
        FolderListing {
            parent: parent.into(),
            folders: names
                .iter()
                .map(|name| Folder {
                    path: Path::new(parent).join(name),
                    name: (*name).to_owned(),
                    is_configured: configured.contains(name),
                    is_linked_worktree: false,
                })
                .collect(),
        }
    }

    /// `~/Dev/weathr` added, the board shown, then `+`; the scan told every folder but still runs.
    fn importing() -> App {
        let mut app = App::new(vec![Project::new("/me/Dev/weathr")]);
        press(&mut app, KeyCode::Char('+'));
        let found = vec![
            listing("/me", &["Dev", "Music"], &[]),
            listing("/me/Dev", &["Apps", "weathr", "whackagent"], &["weathr", "whackagent"]),
            listing("/me/Dev/Apps", &["Courriel", "MacSnow"], &["Courriel"]),
            listing("/me/Dev/Apps/MacSnow", &["Sources"], &[]),
        ];
        update(&mut app, Msg::Import(ImportMsg::Listed(found)));
        app
    }

    fn press(app: &mut App, code: KeyCode) {
        if let Some(msg) = ActiveScreen::new(app).on_key(code.into()) {
            update(app, msg);
        }
    }

    fn type_in(app: &mut App, text: &str) {
        text.chars().for_each(|letter| press(app, KeyCode::Char(letter)));
    }

    fn suggestion(path: &str) -> ImportRow {
        ImportRow::Suggestion(path.into())
    }

    fn folder(path: &str) -> ImportRow {
        ImportRow::Folder(path.into())
    }

    fn cursor(app: &App) -> Option<ImportRow> {
        ImportProject::new(app).cursor()
    }

    fn draw(app: &App) -> anyhow::Result<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(70, 24))?;
        terminal.draw(|frame| {
            let area = frame.area();
            frame.render_stateful_widget(ActiveScreen::new(app), area, &mut ScreenState::default());
        })?;
        Ok(terminal.backend().clone())
    }

    /// Puts the cursor on `Dev`, then unfolds it.
    fn unfold_dev(app: &mut App) {
        press(app, KeyCode::Char('}'));
        press(app, KeyCode::Enter);
    }

    #[test]
    fn plus_opens_the_view_on_the_first_suggestion() -> anyhow::Result<()> {
        let app = importing();
        assert_eq!(app.mode(), Mode::Import);
        assert_eq!(cursor(&app), Some(suggestion("/me/Dev/Apps/Courriel")));
        insta::assert_snapshot!(draw(&app)?);
        Ok(())
    }

    #[test]
    fn enter_unfolds_a_folder_under_wires_then_folds_it() -> anyhow::Result<()> {
        let mut app = importing();
        unfold_dev(&mut app);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        assert_eq!(cursor(&app), Some(folder("/me/Dev/Apps/Courriel")));
        insta::assert_snapshot!(draw(&app)?);
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Left);
        assert_eq!(cursor(&app), Some(folder("/me/Dev/Apps")));
        press(&mut app, KeyCode::Left);
        assert_eq!(cursor(&app), Some(folder("/me/Dev")));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.folder_rows().len(), 2);
        Ok(())
    }

    #[test]
    fn a_search_keeps_the_suggestions_and_shows_a_deep_folder_under_its_parents()
    -> anyhow::Result<()> {
        let mut app = importing();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "our");
        let backend = draw(&app)?;
        insta::assert_snapshot!(backend);
        let found: Vec<(u16, u16)> = (0..24)
            .flat_map(|y| (0..70).map(move |x| (x, y)))
            .filter(|at| styled(&backend.buffer()[*at], styles::FOUND))
            .collect();
        assert_eq!(found.len(), 3 * "our".len(), "Courriel twice, Sources once");
        Ok(())
    }

    #[test]
    fn n_walks_the_suggestions_then_the_folders_and_enter_leaves_the_search() {
        let mut app = importing();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "our");
        press(&mut app, KeyCode::Enter);
        assert_eq!(cursor(&app), Some(suggestion("/me/Dev/Apps/Courriel")));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(cursor(&app), Some(folder("/me/Dev/Apps/Courriel")));
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(cursor(&app), Some(folder("/me/Dev/Apps/MacSnow/Sources")));
        press(&mut app, KeyCode::Char('b'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.search(), None);
        assert_eq!(cursor(&app), Some(folder("/me/Dev/Apps/Courriel")));
        assert_eq!(app.folder_rows().len(), 7);
    }

    #[test]
    fn a_search_finding_nothing_says_so() -> anyhow::Result<()> {
        let mut app = importing();
        press(&mut app, KeyCode::Char('/'));
        type_in(&mut app, "zzz");
        let shown = format!("{}", draw(&app)?);
        assert!(shown.contains(NOTHING_FOUND), "{shown}");
        assert!(shown.contains("Courriel"), "{shown}");
        Ok(())
    }

    #[test]
    fn plus_adds_the_folder_and_goes_to_the_tab_of_an_added_one() {
        let mut app = importing();
        unfold_dev(&mut app);
        press(&mut app, KeyCode::Char('+'));
        assert_eq!((app.mode(), app.focus()), (Mode::Board, Focus::Board));
        assert_eq!(app.open_project().map(Project::root), Some(Path::new("/me/Dev")));
        press(&mut app, KeyCode::Char('+'));
        update(
            &mut app,
            Msg::Import(ImportMsg::Select(ImportRow::Folder("/me/Dev/weathr".into()))),
        );
        press(&mut app, KeyCode::Char('+'));
        let roots = ["/me/Dev/weathr", "/me/Dev"].map(PathBuf::from);
        assert_eq!((app.open(), app.tabs().order.as_slice()), (Some(0), roots.as_slice()));
    }

    #[test]
    fn enter_on_a_suggestion_adds_it_and_escape_adds_nothing() {
        let mut app = importing();
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode(), app.projects().len()), (Mode::Board, 1));
        press(&mut app, KeyCode::Char('+'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.open_project().map(Project::name), Some("Courriel"));
    }

    #[test]
    fn the_view_takes_keys_before_the_scan_told_anything() -> anyhow::Result<()> {
        let mut app = App::new(Vec::new());
        press(&mut app, KeyCode::Char('+'));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char('+'));
        assert_eq!(app.mode(), Mode::Import);
        let shown = format!("{}", draw(&app)?);
        assert!(shown.contains(FOLDERS) && !shown.contains(SUGGESTIONS), "{shown}");
        Ok(())
    }
}
