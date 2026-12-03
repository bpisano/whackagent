use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// What the file watcher saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// These paths changed.
    Paths(Vec<PathBuf>),
    /// The watcher lost track: anything may have changed.
    Unknown,
}

/// A watch that could not start.
#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    /// The system watcher refused.
    #[error("watching files")]
    Notify(#[from] notify::Error),
}

/// Watches task folders and git refs, and tells which project a change belongs to.
pub struct Watch {
    watcher: RecommendedWatcher,
    projects: HashMap<PathBuf, PathBuf>,
}

impl Watch {
    /// A watch reporting each change to `on_change`, from the watcher's own thread.
    ///
    /// # Errors
    /// [`WatchError::Notify`] when the system watcher can't start.
    pub fn new(on_change: impl Fn(Change) + Send + 'static) -> Result<Self, WatchError> {
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            on_change(event.map_or(Change::Unknown, |event| Change::Paths(event.paths)));
        })?;
        Ok(Self {
            watcher,
            projects: HashMap::new(),
        })
    }

    /// Watches `path` and what it holds, for the project at `project`. A missing path or one
    /// already watched is left as is.
    ///
    /// # Errors
    /// [`WatchError::Notify`] when the system watcher refuses the path.
    pub fn add(&mut self, path: &Path, project: &Path) -> Result<(), WatchError> {
        self.watch(path, project, RecursiveMode::Recursive)
    }

    /// Watches the folder `path` and its files, not its sub-folders, for the project at
    /// `project`. A missing path or one already watched is left as is.
    ///
    /// # Errors
    /// [`WatchError::Notify`] when the system watcher refuses the path.
    pub fn add_shallow(&mut self, path: &Path, project: &Path) -> Result<(), WatchError> {
        self.watch(path, project, RecursiveMode::NonRecursive)
    }

    /// The project a changed `path` belongs to: the one of the deepest watched path holding it.
    #[must_use]
    pub fn project_of(&self, path: &Path) -> Option<&Path> {
        self.projects
            .iter()
            .filter(|(watched, _)| path.starts_with(watched))
            .max_by_key(|(watched, _)| watched.components().count())
            .map(|(_, project)| project.as_path())
    }

    fn watch(
        &mut self,
        path: &Path,
        project: &Path,
        mode: RecursiveMode,
    ) -> Result<(), WatchError> {
        let Ok(path) = path.canonicalize() else {
            return Ok(());
        };
        if self.projects.contains_key(&path) {
            return Ok(());
        }
        self.watcher.watch(&path, mode)?;
        self.projects.insert(path, project.to_path_buf());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc, time::Duration};

    #[test]
    fn reports_a_task_file_write_within_a_second() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let tasks = dir.path().join("tasks");
        fs::create_dir_all(&tasks)?;
        let (sender, changes) = mpsc::channel();
        let mut watch = Watch::new(move |change| {
            let _ = sender.send(change);
        })?;
        watch.add(&tasks, Path::new("/repo"))?;
        fs::write(tasks.join("10-x.md"), "---\nstatus: to-test\n---\n")?;
        let Change::Paths(paths) = changes.recv_timeout(Duration::from_secs(1))? else {
            anyhow::bail!("the watcher lost track");
        };
        let project = paths.iter().find_map(|path| watch.project_of(path));
        assert_eq!(project, Some(Path::new("/repo")));
        Ok(())
    }

    #[test]
    fn a_path_belongs_to_the_deepest_watched_folder() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let repo = dir.path().join("repo");
        let worktree = repo.join(".wa-worktrees/tui-test");
        fs::create_dir_all(&worktree)?;
        let mut watch = Watch::new(|_| {})?;
        watch.add(&repo, Path::new("/repo"))?;
        watch.add(&worktree, Path::new("/worktree"))?;
        let changed = worktree.canonicalize()?.join("x.md");
        assert_eq!(watch.project_of(&changed), Some(Path::new("/worktree")));
        Ok(())
    }

    #[test]
    fn a_missing_folder_is_skipped() -> anyhow::Result<()> {
        let mut watch = Watch::new(|_| {})?;
        watch.add(Path::new("/nowhere/tasks"), Path::new("/repo"))?;
        assert_eq!(watch.project_of(Path::new("/nowhere/tasks/x.md")), None);
        Ok(())
    }
}
