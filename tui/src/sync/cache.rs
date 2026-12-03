use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use super::Merge;
use crate::domain::Project;

const SNAPSHOT: &str = ".cache/whackagent/snapshot.json";

#[derive(Serialize)]
struct SnapshotRef<'a> {
    saved_at: SystemTime,
    projects: &'a [Project],
    merges: &'a BTreeMap<&'a Path, &'a Merge>,
}

/// The projects last shown, and when.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Snapshot {
    /// When it was written.
    pub saved_at: SystemTime,
    /// The projects, as shown then.
    pub projects: Vec<Project>,
    /// Each project's board answer and the local states it didn't show yet, by main checkout.
    #[serde(default)]
    pub merges: BTreeMap<PathBuf, Merge>,
}

/// A snapshot that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// The file system refused.
    #[error("accessing {}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file holds something else than a snapshot, such as one from an older build.
    #[error("reading the snapshot")]
    Format(#[from] serde_json::Error),
}

/// The last projects shown, on disk: drawn at launch before any source answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    path: PathBuf,
}

impl Cache {
    /// The snapshot file at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The snapshot in the user's cache folder, `home` being their home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(SNAPSHOT))
    }

    /// The last snapshot, none before the first one.
    ///
    /// # Errors
    /// [`CacheError`] when the file can't be read or isn't a snapshot.
    pub fn load(&self) -> Result<Option<Snapshot>, CacheError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(self.io_error(source)),
        };
        Ok(Some(serde_json::from_str(&text)?))
    }

    /// Writes `projects` and their `merges` as the snapshot, whole or not at all: a reader never
    /// sees half a file.
    ///
    /// # Errors
    /// [`CacheError`] when the file can't be written.
    pub fn save(
        &self,
        projects: &[Project],
        merges: &BTreeMap<&Path, &Merge>,
    ) -> Result<(), CacheError> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| self.io_error(source))?;
        }
        let text = serde_json::to_string(&SnapshotRef {
            saved_at: SystemTime::now(),
            projects,
            merges,
        })?;
        let draft = self.path.with_extension("json.tmp");
        fs::write(&draft, text).map_err(|source| self.io_error(source))?;
        fs::rename(&draft, &self.path).map_err(|source| self.io_error(source))
    }

    fn io_error(&self, source: io::Error) -> CacheError {
        CacheError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{Session, Task, TaskId, TaskKey, TaskState},
        sync::Board,
    };
    use std::time::{Duration, Instant};

    const SNAPSHOT_BUDGET: Duration = Duration::from_millis(100);

    fn busy_project(index: usize) -> Project {
        let mut project = Project::new(format!("/Users/me/Dev/project-{index}"));
        project.tasks = (0..60)
            .map(|number| Task {
                sprint: Some("TUI".to_owned()),
                ..Task::new(
                    TaskKey::Number(TaskId(number)),
                    "Add conversation and task collection",
                    TaskState::Coding,
                )
            })
            .collect();
        project.sessions = vec![Session::sample(); 5];
        project
    }

    #[test]
    fn gives_back_what_it_saved() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let cache = Cache::new(dir.path().join("whackagent/snapshot.json"));
        let projects = vec![busy_project(0)];
        let merge = Merge::from(Board::new(
            projects[0].tasks.clone(),
            SystemTime::UNIX_EPOCH,
        ));
        let merges = BTreeMap::from([(projects[0].root(), &merge)]);
        cache.save(&projects, &merges)?;
        let snapshot = cache.load()?;
        assert_eq!(
            snapshot.map(|snapshot| (snapshot.projects, snapshot.merges)),
            Some((
                projects.clone(),
                BTreeMap::from([(projects[0].root().to_path_buf(), merge)])
            ))
        );
        Ok(())
    }

    #[test]
    fn reads_a_snapshot_saved_before_merges_were_kept() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("snapshot.json");
        fs::write(
            &path,
            r#"{"saved_at": {"secs_since_epoch": 0, "nanos_since_epoch": 0}, "projects": []}"#,
        )?;
        assert_eq!(
            Cache::new(path).load()?.map(|snapshot| snapshot.merges),
            Some(BTreeMap::new())
        );
        Ok(())
    }

    #[test]
    fn has_nothing_before_the_first_save() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(Cache::new(dir.path().join("snapshot.json")).load()?, None);
        Ok(())
    }

    #[test]
    fn refuses_a_file_from_another_format() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("snapshot.json");
        fs::write(&path, r#"[{"name": "weathr", "items": []}]"#)?;
        assert!(matches!(
            Cache::new(path).load(),
            Err(CacheError::Format(_))
        ));
        Ok(())
    }

    #[test]
    fn loads_a_large_snapshot_within_its_budget() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let cache = Cache::new(dir.path().join("snapshot.json"));
        let projects: Vec<Project> = (0..20).map(busy_project).collect();
        let boards: Vec<Merge> = projects
            .iter()
            .map(|project| Merge::from(Board::new(project.tasks.clone(), SystemTime::now())))
            .collect();
        let merges = projects.iter().map(Project::root).zip(&boards).collect();
        cache.save(&projects, &merges)?;
        let start = Instant::now();
        let snapshot = cache.load()?;
        assert!(
            start.elapsed() < SNAPSHOT_BUDGET,
            "loaded in {:?}",
            start.elapsed()
        );
        assert_eq!(snapshot.map(|snapshot| snapshot.projects.len()), Some(20));
        Ok(())
    }
}
