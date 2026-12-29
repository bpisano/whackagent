use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::{App, Flow, Focus, Mode};
use crate::domain::{Folder, FolderListing, FolderRow, Folders, ProjectTab};

/// What happens to the view adding a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportMsg {
    /// Show it, the home folder read again in the background.
    Open,
    /// Back to the board, nothing added.
    Close,
    /// Put its cursor on this row.
    Select(ImportRow),
    /// Hide what this folder holds.
    Fold(PathBuf),
    /// Show what this folder holds, out of the search.
    Unfold(PathBuf),
    /// Give the project at this root a tab, or go to the one it has.
    Add(PathBuf),
    /// The scan found these folders.
    Listed(Vec<FolderListing>),
    /// The scan ended.
    Scanned,
}

/// A row the cursor of the import view can stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRow {
    /// A configured project without a tab, at this root.
    Suggestion(PathBuf),
    /// The folder at this path, in the tree.
    Folder(PathBuf),
}

impl ImportRow {
    /// The folder it stands for.
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::Suggestion(path) | Self::Folder(path) => path,
        }
    }
}

/// The view adding a project: the folders of the home as the last scan found them, and where
/// the user is in them. Kept while it is closed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    folders: Folders,
    /// What the scan running found so far, when an earlier one already filled `folders`: it
    /// takes their place once whole.
    rescan: Option<Folders>,
    scanning: bool,
    unfolded: BTreeSet<PathBuf>,
    cursor: Option<ImportRow>,
}

impl Import {
    /// The folders found so far.
    #[must_use]
    pub const fn folders(&self) -> &Folders {
        &self.folders
    }

    /// The row under the cursor, none before the user moves it.
    #[must_use]
    pub const fn cursor(&self) -> Option<&ImportRow> {
        self.cursor.as_ref()
    }

    pub(super) fn select(&mut self, row: ImportRow) {
        self.cursor = Some(row);
    }

    /// Unfolds what leads to the folder under the cursor: it stays in view once the search ends.
    pub(super) fn reveal_cursor(&mut self) {
        if let Some(ImportRow::Folder(path)) = &self.cursor {
            self.unfolded
                .extend(path.ancestors().skip(1).map(Path::to_path_buf));
        }
    }

    /// Starts a scan, unless one runs. Whether it did.
    fn start_scan(&mut self) -> bool {
        if self.scanning {
            return false;
        }
        self.scanning = true;
        self.rescan = (!self.folders.is_empty()).then(Folders::default);
        true
    }

    fn listed(&mut self, listings: Vec<FolderListing>) {
        let folders = self.rescan.as_mut().unwrap_or(&mut self.folders);
        for listing in listings {
            folders.insert(listing);
        }
    }

    fn scanned(&mut self) {
        self.scanning = false;
        if let Some(folders) = self.rescan.take() {
            self.folders = folders;
        }
    }
}

impl App {
    /// The view adding a project.
    #[must_use]
    pub const fn import(&self) -> &Import {
        &self.import
    }

    /// Whether the project at `root` has a tab.
    #[must_use]
    pub fn is_added(&self, root: &Path) -> bool {
        self.tab_order.iter().any(|tab| tab == root)
    }

    /// The configured projects found that have no tab yet, by name.
    #[must_use]
    pub fn suggestions(&self) -> Vec<&Folder> {
        let mut found = self.import.folders.configured();
        found.retain(|folder| !self.is_added(&folder.path));
        found
    }

    /// The folders of the import view as they show: those a search with a query found under
    /// their parents, else the tree as the user unfolded it.
    #[must_use]
    pub fn folder_rows(&self) -> Vec<FolderRow<'_>> {
        let query = self.search.as_ref().map_or("", |search| search.query());
        if query.is_empty() {
            self.import.folders.tree(&self.import.unfolded)
        } else {
            self.import.folders.tree_finding(query)
        }
    }

    pub(super) fn import_changed(&mut self, msg: ImportMsg) -> Flow {
        match msg {
            ImportMsg::Open => {
                self.mode = Mode::Import;
                if self.import.start_scan() {
                    return Flow::ScanFolders;
                }
            }
            ImportMsg::Close => self.leave_import(),
            ImportMsg::Select(row) => self.import.select(row),
            ImportMsg::Fold(path) => {
                self.import.unfolded.remove(&path);
            }
            ImportMsg::Unfold(path) => {
                self.search = None;
                self.import.unfolded.insert(path.clone());
                self.import.select(ImportRow::Folder(path));
                self.import.reveal_cursor();
            }
            ImportMsg::Add(root) => return self.add_project(root),
            ImportMsg::Listed(listings) => self.import.listed(listings),
            ImportMsg::Scanned => self.import.scanned(),
        }
        Flow::Continue
    }

    /// Opens the board of the project at `root`, its tab added last when it has none.
    fn add_project(&mut self, root: PathBuf) -> Flow {
        self.notice = None;
        self.leave_import();
        self.put_in_tab(&ProjectTab {
            root,
            at: self.tab_order.len(),
        });
        self.move_focus(Focus::Board);
        Flow::SaveTabs
    }

    fn leave_import(&mut self) {
        self.mode = Mode::Board;
        self.import.cursor = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Msg, SearchMsg, update},
        components::Edit,
        domain::Project,
    };

    fn listing(parent: &str, names: &[&str]) -> FolderListing {
        FolderListing {
            parent: parent.into(),
            folders: names
                .iter()
                .map(|name| Folder {
                    path: Path::new(parent).join(name),
                    name: (*name).to_owned(),
                    is_configured: *name == "weathr",
                    is_linked_worktree: false,
                })
                .collect(),
        }
    }

    fn import(app: &mut App, msg: ImportMsg) -> Flow {
        update(app, Msg::Import(msg))
    }

    /// `/me/api` added, the import view open on `~/Dev/weathr` and `~/Dev/web`.
    fn importing() -> App {
        let mut app = App::new(vec![Project::new("/me/api")]);
        import(&mut app, ImportMsg::Open);
        let found = vec![
            listing("/me", &["Dev", "api"]),
            listing("/me/Dev", &["weathr", "web"]),
        ];
        import(&mut app, ImportMsg::Listed(found));
        app
    }

    fn shown(app: &App) -> Vec<&str> {
        let rows = app.folder_rows();
        rows.into_iter().map(|row| row.folder.name.as_str()).collect()
    }

    #[test]
    fn opening_scans_the_home_one_scan_at_a_time() {
        let mut app = App::new(Vec::new());
        assert_eq!(import(&mut app, ImportMsg::Open), Flow::ScanFolders);
        import(&mut app, ImportMsg::Close);
        assert_eq!(import(&mut app, ImportMsg::Open), Flow::Continue);
        import(&mut app, ImportMsg::Scanned);
        import(&mut app, ImportMsg::Close);
        assert_eq!(import(&mut app, ImportMsg::Open), Flow::ScanFolders);
    }

    #[test]
    fn a_new_scan_takes_the_place_of_the_last_one_once_whole() {
        let mut app = importing();
        import(&mut app, ImportMsg::Scanned);
        import(&mut app, ImportMsg::Close);
        import(&mut app, ImportMsg::Open);
        import(&mut app, ImportMsg::Listed(vec![listing("/me", &["Music"])]));
        assert_eq!(shown(&app), ["api", "Dev"]);
        import(&mut app, ImportMsg::Scanned);
        assert_eq!(shown(&app), ["Music"]);
    }

    #[test]
    fn adding_opens_the_new_tab_last_and_a_project_added_is_never_twice() {
        let mut app = importing();
        let add = ImportMsg::Add("/me/Dev/weathr".into());
        assert_eq!(import(&mut app, add.clone()), Flow::SaveTabs);
        assert_eq!((app.mode(), app.open()), (Mode::Board, Some(1)));
        assert_eq!(app.suggestions(), Vec::<&Folder>::new());
        update(&mut app, Msg::OpenTab(0));
        import(&mut app, ImportMsg::Open);
        import(&mut app, add);
        assert_eq!((app.open(), app.projects().len()), (Some(1), 2));
    }

    #[test]
    fn leaving_the_search_keeps_the_cursor_folder_in_view() {
        let mut app = importing();
        update(&mut app, Msg::Search(SearchMsg::Open));
        "web".chars().for_each(|letter| {
            update(&mut app, Msg::Search(SearchMsg::Edit(Edit::Insert(letter))));
        });
        assert_eq!(shown(&app), ["Dev", "web"]);
        import(&mut app, ImportMsg::Select(ImportRow::Folder("/me/Dev/web".into())));
        update(&mut app, Msg::Search(SearchMsg::Close));
        assert_eq!(shown(&app), ["api", "Dev", "weathr", "web"]);
    }

    #[test]
    fn leaving_the_view_ends_its_search() {
        let mut app = importing();
        update(&mut app, Msg::Search(SearchMsg::Open));
        import(&mut app, ImportMsg::Close);
        assert_eq!(app.search(), None);
    }
}
