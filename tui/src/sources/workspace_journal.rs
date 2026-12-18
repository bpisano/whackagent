use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::domain::Workspaces;

const JOURNAL: &str = ".cache/whackagent/workspaces.jsonl";

/// The workspace journal could not be read.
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
            // Lossy: a line torn inside a character must not lose the others.
            Ok(bytes) => Ok(Workspaces::fold(&String::from_utf8_lossy(&bytes))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Workspaces::default()),
            Err(source) => Err(JournalError::Read {
                path: self.path.clone(),
                source,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;
    use crate::domain::{TaskId, TaskKey, WorkspaceId};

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
