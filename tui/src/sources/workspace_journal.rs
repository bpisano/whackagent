use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::domain::{JournalEvent, Reversible, TaskKey, WorkspaceId, Workspaces};

const JOURNAL: &str = ".cache/whackagent/workspaces.jsonl";

/// The workspace journal could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum JournalError {
    /// The file system refused.
    #[error("reading {}", .path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file system refused a new line.
    #[error("writing {}", .path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

/// The journal the TUI, the board scripts and the board hook append to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceJournal {
    path: PathBuf,
}

impl WorkspaceJournal {
    /// The journal at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The journal in the user's cache folder, `home` being their home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(JOURNAL))
    }

    /// The journal file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The workspaces the journal tells of, none before its first line.
    ///
    /// # Errors
    /// [`JournalError`] when the file can't be read.
    pub fn read(&self) -> Result<Workspaces, JournalError> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(fold(&bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Workspaces::default()),
            Err(source) => Err(JournalError::Read {
                path: self.path.clone(),
                source,
            }),
        }
    }

    /// Archives the workspaces `pick` draws from the journal as it is, those already archived
    /// left alone. Nothing to archive leaves the file untouched.
    ///
    /// # Errors
    /// [`JournalError`] when the file can't be read or written.
    pub fn archive(
        &self,
        pick: impl Fn(&Workspaces) -> Vec<WorkspaceId>,
    ) -> Result<(), JournalError> {
        let events = |workspaces: &Workspaces| -> Vec<JournalEvent> {
            pick(workspaces)
                .into_iter()
                .filter(|id| workspaces.get(id).is_some_and(|found| !found.archived))
                .map(|ws| JournalEvent::Archive { ws })
                .collect()
        };
        if events(&self.read()?).is_empty() {
            return Ok(());
        }
        self.write(|workspaces| (events(workspaces), ()))
    }

    /// Appends the lines telling `action`, taken in the TUI.
    ///
    /// # Errors
    /// [`JournalError`] when the file can't be read or written.
    pub fn record(&self, action: &Reversible) -> Result<(), JournalError> {
        self.write(|_| (action.journal(), ()))
    }

    /// Appends that the canceled `tasks` of the project at `project` are asked back, those no
    /// workspace holds left out: their workspaces leave the archive until the board answers.
    ///
    /// # Errors
    /// [`JournalError`] when the file can't be read or written.
    pub fn restoring(&self, project: &Path, tasks: &[TaskKey]) -> Result<(), JournalError> {
        self.write(|workspaces| {
            let held = tasks
                .iter()
                .filter(|task| workspaces.holder(project, task).is_some());
            let events = held.map(|task| JournalEvent::restoring(project, task));
            (events.collect(), ())
        })
    }

    /// Appends the events `decide` draws from the workspaces as they are, each stamped `at`. The
    /// file stays locked meanwhile, as the board scripts lock it: no other writer comes in
    /// between, so two TUIs never take one id.
    ///
    /// # Errors
    /// [`JournalError`] when the file can't be read or written.
    pub(crate) fn write<T>(
        &self,
        decide: impl FnOnce(&Workspaces) -> (Vec<JournalEvent>, T),
    ) -> Result<T, JournalError> {
        let failed = |source| JournalError::Write {
            path: self.path.clone(),
            source,
        };
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        let mut file = fs::File::options()
            .read(true)
            .append(true)
            .create(true)
            .open(&self.path)
            .map_err(failed)?;
        // Released when the file closes.
        file.lock().map_err(failed)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| JournalError::Read {
                path: self.path.clone(),
                source,
            })?;
        let (events, decided) = decide(&fold(&bytes));
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let mut lines = String::new();
        for event in &events {
            let mut line = serde_json::to_value(event).map_err(|error| failed(error.into()))?;
            line["at"] = at.into();
            lines.push_str(&line.to_string());
            lines.push('\n');
        }
        file.write_all(lines.as_bytes()).map_err(failed)?;
        Ok(decided)
    }
}

/// The workspaces of the journal holding `bytes`. Lossy: a line torn inside a character must not
/// lose the others.
fn fold(bytes: &[u8]) -> Workspaces {
    Workspaces::fold(&String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;
    use crate::domain::TaskId;

    const WRITTEN: &str = r#"{"event":"launch","ws":"W1","kind":"Code","command":"/wa-code #42","session":"s1","project":"/p","at":1}
{"event":"claim","task":42,"phase":"coding","from":"todo","to":"coding","ws":"W1","project":"/p","at":2}
"#;

    #[test]
    fn a_missing_journal_holds_no_workspace() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let journal = WorkspaceJournal::new(folder.path().join("none.jsonl"));
        assert_eq!(journal.read()?, Workspaces::default());
        Ok(())
    }

    #[test]
    fn archives_a_workspace_once() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("workspaces.jsonl");
        fs::write(&path, WRITTEN)?;
        let journal = WorkspaceJournal::new(&path);
        let w1 = WorkspaceId("W1".to_owned());
        for _ in 0..2 {
            journal.archive(|_| vec![w1.clone(), WorkspaceId("W9".to_owned())])?;
        }
        assert_eq!(fs::read_to_string(&path)?.lines().count(), 3);
        assert_eq!(journal.read()?.get(&w1).map(|w1| w1.archived), Some(true));
        Ok(())
    }

    #[test]
    fn a_task_asked_back_unarchives_its_workspace_one_outside_writes_nothing() -> anyhow::Result<()>
    {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("workspaces.jsonl");
        fs::write(&path, WRITTEN)?;
        let journal = WorkspaceJournal::new(&path);
        let w1 = WorkspaceId("W1".to_owned());
        journal.archive(|_| vec![w1.clone()])?;
        let tasks = [42, 43].map(|number| TaskKey::Number(TaskId(number)));
        journal.restoring(Path::new("/p"), &tasks)?;
        assert_eq!(journal.read()?.get(&w1).map(|w1| w1.archived), Some(false));
        assert_eq!(fs::read_to_string(&path)?.lines().count(), 4);
        Ok(())
    }

    #[test]
    fn a_move_and_its_undo_put_the_task_back() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("workspaces.jsonl");
        let launch_w2 = r#"{"event":"launch","ws":"W2","kind":"Request","command":"","project":"/p","at":3}"#;
        fs::write(&path, format!("{WRITTEN}{launch_w2}\n"))?;
        let journal = WorkspaceJournal::new(&path);
        let (w1, w2) = (WorkspaceId("W1".to_owned()), WorkspaceId("W2".to_owned()));
        let moved = Reversible::Move(vec![crate::domain::TaskMove {
            task: TaskKey::Number(TaskId(42)),
            from: Some(w1.clone()),
            to: Some(w2.clone()),
        }]);
        let holder = |journal: &WorkspaceJournal| -> anyhow::Result<Option<WorkspaceId>> {
            Ok(journal
                .read()?
                .holder(Path::new("/p"), &TaskKey::Number(TaskId(42)))
                .cloned())
        };
        journal.record(&moved)?;
        assert_eq!(holder(&journal)?, Some(w2));
        journal.record(&moved.inverse())?;
        assert_eq!(holder(&journal)?, Some(w1));
        Ok(())
    }

    #[test]
    fn reads_and_folds_the_journal() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let path = home.path().join(JOURNAL);
        fs::create_dir_all(path.parent().context("journal folder")?)?;
        // Then a line torn inside a character.
        fs::write(&path, [WRITTEN.as_bytes(), b"{\"event\":\"\xc3"].concat())?;
        let workspaces = WorkspaceJournal::in_home(home.path()).read()?;
        assert_eq!(workspaces, Workspaces::fold(WRITTEN));
        let w1 = workspaces
            .get(&WorkspaceId("W1".to_owned()))
            .context("no W1")?;
        assert_eq!(w1.tasks, [TaskKey::Number(TaskId(42))]);
        Ok(())
    }
}
