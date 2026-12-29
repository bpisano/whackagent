use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};

/// A folder of the user's home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// Where it is.
    pub path: PathBuf,
    /// Its name.
    pub name: String,
    /// Whether it has a whackagent config.
    pub is_configured: bool,
    /// Whether it is a worktree linked to a main checkout elsewhere.
    pub is_linked_worktree: bool,
}

/// The subfolders of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderListing {
    /// The folder.
    pub parent: PathBuf,
    /// Its subfolders, at least one.
    pub folders: Vec<Folder>,
}

/// The folders of the user's home found so far, each one listed after its parent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    home: Option<PathBuf>,
    nodes: Vec<Node>,
    /// The folders right under the home, by name.
    top: Vec<usize>,
    places: HashMap<PathBuf, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Node {
    folder: Folder,
    /// Its name in lowercase, read by each search.
    searched: String,
    parent: Option<usize>,
    /// Its subfolders, by name.
    children: Vec<usize>,
}

/// A folder of the tree as it shows, unfolded folders followed by what they hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow<'a> {
    /// The folder.
    pub folder: &'a Folder,
    /// Whether each folder on the way down from the top level, itself last, is the last one
    /// shown of its parent. Empty at the top level.
    pub lasts: Vec<bool>,
    /// Whether what it holds shows under it, none without a subfolder.
    pub unfolded: Option<bool>,
    /// Whether the search found it, false without one.
    pub is_found: bool,
}

impl Folders {
    /// Adds the subfolders `listing` tells. The first one is the home's; one whose parent was
    /// never listed is dropped.
    pub fn insert(&mut self, listing: FolderListing) {
        let home = self.home.get_or_insert_with(|| listing.parent.clone());
        let parent = self.places.get(&listing.parent).copied();
        if parent.is_none() && *home != listing.parent {
            return;
        }
        let mut children: Vec<Node> = listing
            .folders
            .into_iter()
            .map(|folder| Node {
                searched: folder.name.to_lowercase(),
                folder,
                parent,
                children: Vec::new(),
            })
            .collect();
        children.sort_by(|left, right| left.searched.cmp(&right.searched));
        let first = self.nodes.len();
        let places = (first..first + children.len()).collect();
        for (place, node) in (first..).zip(&children) {
            self.places.insert(node.folder.path.clone(), place);
        }
        self.nodes.extend(children);
        match parent {
            Some(parent) => self.nodes[parent].children = places,
            None => self.top = places,
        }
    }

    /// Whether none was found yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The main checkouts with a whackagent config, by name.
    #[must_use]
    pub fn configured(&self) -> Vec<&Folder> {
        let mut found: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|node| node.folder.is_configured && !node.folder.is_linked_worktree)
            .collect();
        found.sort_by(|left, right| {
            let key = |node: &Node| (node.searched.clone(), node.folder.path.clone());
            key(left).cmp(&key(right))
        });
        found.into_iter().map(|node| &node.folder).collect()
    }

    /// `path` as the user reads it, the home folder written `~`.
    #[must_use]
    pub fn shortened(&self, path: &Path) -> String {
        match self.home.as_ref().and_then(|home| path.strip_prefix(home).ok()) {
            Some(inside) if inside.as_os_str().is_empty() => "~".to_owned(),
            Some(inside) => format!("~/{}", inside.display()),
            None => path.display().to_string(),
        }
    }

    /// The tree from the top level, showing what the folders at `unfolded` hold.
    #[must_use]
    pub fn tree(&self, unfolded: &BTreeSet<PathBuf>) -> Vec<FolderRow<'_>> {
        self.rows(
            |_| true,
            |node| unfolded.contains(&node.folder.path),
            |_| false,
        )
    }

    /// The tree of the folders whose name holds `query`, case aside, and of the folders leading
    /// to them, all unfolded.
    #[must_use]
    pub fn tree_finding(&self, query: &str) -> Vec<FolderRow<'_>> {
        let query = query.to_lowercase();
        let is_found = |node: &Node| node.searched.contains(&query);
        let mut shown: Vec<bool> = self.nodes.iter().map(is_found).collect();
        // A folder comes after its parent: going up from the last one marks every way down.
        for place in (0..self.nodes.len()).rev() {
            if shown[place]
                && let Some(parent) = self.nodes[place].parent
            {
                shown[parent] = true;
            }
        }
        self.rows(
            |place| shown[place],
            |node| node.children.iter().any(|&child| shown[child]),
            is_found,
        )
    }

    fn rows(
        &self,
        is_shown: impl Fn(usize) -> bool,
        is_unfolded: impl Fn(&Node) -> bool,
        is_found: impl Fn(&Node) -> bool,
    ) -> Vec<FolderRow<'_>> {
        let shown = |places: &[usize]| -> Vec<usize> {
            let shown = places.iter().copied().filter(|&place| is_shown(place));
            shown.collect()
        };
        let mut rows = Vec::new();
        // What is left to show, the next one last.
        let mut left: Vec<(usize, Vec<bool>)> = shown(&self.top)
            .into_iter()
            .rev()
            .map(|place| (place, Vec::new()))
            .collect();
        while let Some((place, lasts)) = left.pop() {
            let node = &self.nodes[place];
            let unfolded = is_unfolded(node);
            if unfolded {
                let children = shown(&node.children);
                let with = |is_last: bool| [lasts.as_slice(), &[is_last]].concat();
                left.extend(
                    children
                        .iter()
                        .rev()
                        .enumerate()
                        .map(|(from_end, &child)| (child, with(from_end == 0))),
                );
            }
            rows.push(FolderRow {
                folder: &node.folder,
                lasts,
                unfolded: (!node.children.is_empty()).then_some(unfolded),
                is_found: is_found(node),
            });
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(path: &str) -> Folder {
        let path = PathBuf::from(path);
        Folder {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            path,
            is_configured: false,
            is_linked_worktree: false,
        }
    }

    fn listing(parent: &str, folders: &[&str]) -> FolderListing {
        FolderListing {
            parent: parent.into(),
            folders: folders
                .iter()
                .map(|name| folder(&format!("{parent}/{name}")))
                .collect(),
        }
    }

    /// `~` with `Dev`, holding `api` and `Weathr` with its `src`, and `Music`.
    fn folders() -> Folders {
        let mut folders = Folders::default();
        folders.insert(listing("/me", &["Music", "Dev"]));
        folders.insert(listing("/me/Dev", &["Weathr", "api"]));
        folders.insert(listing("/me/Dev/Weathr", &["src"]));
        folders
    }

    fn names<'a>(rows: &[FolderRow<'a>]) -> Vec<&'a str> {
        rows.iter().map(|row| row.folder.name.as_str()).collect()
    }

    #[test]
    fn a_folded_tree_shows_its_top_level_by_name() {
        let folders = folders();
        let tree = folders.tree(&BTreeSet::new());
        assert_eq!(names(&tree), ["Dev", "Music"]);
        assert_eq!(tree[0].unfolded, Some(false));
        assert_eq!(tree[1].unfolded, None);
    }

    #[test]
    fn an_unfolded_folder_shows_its_subfolders_under_it() {
        let folders = folders();
        let unfolded = ["/me/Dev", "/me/Dev/Weathr"].map(PathBuf::from).into();
        let tree = folders.tree(&unfolded);
        assert_eq!(names(&tree), ["Dev", "api", "Weathr", "src", "Music"]);
        let lasts: Vec<&[bool]> = tree.iter().map(|row| row.lasts.as_slice()).collect();
        assert_eq!(lasts, [&[] as &[bool], &[false], &[true], &[true, true], &[]]);
    }

    #[test]
    fn a_search_shows_what_it_finds_and_the_folders_leading_to_it() {
        let folders = folders();
        let tree = folders.tree_finding("SR");
        assert_eq!(names(&tree), ["Dev", "Weathr", "src"]);
        let found: Vec<bool> = tree.iter().map(|row| row.is_found).collect();
        assert_eq!(found, [false, false, true]);
        assert_eq!(folders.tree_finding("zzz"), Vec::new());
    }

    #[test]
    fn the_configured_folders_leave_the_linked_worktrees_out() {
        let mut folders = Folders::default();
        let configured = |path: &str, is_linked_worktree: bool| Folder {
            is_configured: true,
            is_linked_worktree,
            ..folder(path)
        };
        folders.insert(FolderListing {
            parent: "/me".into(),
            folders: vec![
                folder("/me/notes"),
                configured("/me/weathr", false),
                configured("/me/weathr-fix", true),
                configured("/me/Api", false),
            ],
        });
        let names: Vec<&str> = folders
            .configured()
            .into_iter()
            .map(|folder| folder.name.as_str())
            .collect();
        assert_eq!(names, ["Api", "weathr"]);
    }

    #[test]
    fn paths_are_told_from_the_home() {
        let folders = folders();
        assert_eq!(folders.shortened(Path::new("/me")), "~");
        assert_eq!(folders.shortened(Path::new("/me/Dev")), "~/Dev");
        assert_eq!(folders.shortened(Path::new("/opt")), "/opt");
    }
}
