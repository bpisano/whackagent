use std::{
    collections::VecDeque,
    fs, mem,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use super::is_configured;
use crate::domain::{Folder, FolderListing};

/// Time between two answers: the folders show as they come, not each one its own frame.
const EVERY: Duration = Duration::from_millis(100);
/// Holds no project, at the top of the home.
const LIBRARY: &str = "Library";
/// Dependencies and build outputs, wherever they are.
const SKIPPED: [&str; 8] = [
    "node_modules",
    "target",
    "build",
    "dist",
    "DerivedData",
    "Pods",
    "venv",
    "__pycache__",
];

/// Tells `tell` the folders under `home`, level by level, a few at a time, until it says no.
/// Hidden folders, `~/Library`, dependencies, build outputs, symlinks and folders that can't be
/// read are left out.
pub fn scan_folders(home: &Path, mut tell: impl FnMut(Vec<FolderListing>) -> bool) {
    let mut left = VecDeque::from([home.to_path_buf()]);
    let mut found = Vec::new();
    let mut told_at: Option<Instant> = None;
    while let Some(parent) = left.pop_front() {
        let is_home = parent == home;
        let folders = subfolders(&parent, is_home);
        if folders.is_empty() {
            continue;
        }
        left.extend(folders.iter().map(|folder| folder.path.clone()));
        found.push(FolderListing { parent, folders });
        if told_at.is_none_or(|at| at.elapsed() >= EVERY) {
            told_at = Some(Instant::now());
            if !tell(mem::take(&mut found)) {
                return;
            }
        }
    }
    if !found.is_empty() {
        tell(found);
    }
}

fn subfolders(parent: &Path, is_home: bool) -> Vec<Folder> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    entries
        .flatten()
        // The type of the entry itself: a symlink is no folder.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let skipped = name.starts_with('.')
                || SKIPPED.contains(&name.as_str())
                || is_home && name == LIBRARY;
            (!skipped).then(|| folder(entry.path(), name))
        })
        .collect()
}

fn folder(path: PathBuf, name: String) -> Folder {
    let is_configured = is_configured(&path);
    Folder {
        name,
        is_configured,
        // Git keeps a folder in a main checkout, a file in a linked worktree.
        is_linked_worktree: is_configured && path.join(".git").is_file(),
        path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// The folders told under `home`, relative to it.
    fn scanned(home: &Path) -> Vec<Folder> {
        let mut found = Vec::new();
        scan_folders(home, |listings| {
            found.extend(listings.into_iter().flat_map(|listing| listing.folders));
            true
        });
        found.sort_by(|left, right| left.path.cmp(&right.path));
        found
    }

    #[test]
    fn leaves_out_what_holds_no_project() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        for folder in [
            "Dev/weathr/src",
            "Dev/weathr/target/debug",
            "Dev/web/node_modules/left-pad",
            "Dev/Library",
            "Library/Caches",
            ".cache/deep",
        ] {
            fs::create_dir_all(home.path().join(folder))?;
        }
        symlink(home.path().join("Dev"), home.path().join("Linked"))?;
        fs::write(home.path().join("notes.md"), "")?;
        let found = scanned(home.path());
        let paths: Vec<&Path> = found
            .iter()
            .filter_map(|folder| folder.path.strip_prefix(home.path()).ok())
            .collect();
        assert_eq!(
            paths,
            ["Dev", "Dev/Library", "Dev/weathr", "Dev/weathr/src", "Dev/web"].map(Path::new)
        );
        Ok(())
    }

    #[test]
    fn tells_a_configured_main_checkout_from_a_linked_worktree() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        for name in ["weathr", "weathr-fix"] {
            fs::create_dir_all(home.path().join(name).join(".whackagent"))?;
            fs::write(home.path().join(name).join(".whackagent/config.md"), "")?;
        }
        fs::create_dir_all(home.path().join("weathr/.git"))?;
        fs::write(home.path().join("weathr-fix/.git"), "gitdir: elsewhere")?;
        let found: Vec<(bool, bool)> = scanned(home.path())
            .iter()
            .map(|folder| (folder.is_configured, folder.is_linked_worktree))
            .collect();
        assert_eq!(found, [(true, false), (true, true)]);
        Ok(())
    }

    #[test]
    fn stops_once_nobody_listens() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("a/b/c"))?;
        let mut told = 0;
        scan_folders(home.path(), |_| {
            told += 1;
            false
        });
        assert_eq!(told, 1);
        Ok(())
    }
}
