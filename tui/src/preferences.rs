//! The tabs as the user left them, saved beside the snapshot and restored at launch.

use std::{
    io,
    path::{Path, PathBuf},
};

use crate::{
    domain::Tabs,
    sync::{JsonFile, JsonFileError},
};

const TABS: &str = ".cache/whackagent/tabs.json";

/// A tabs file that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum PreferencesError {
    /// The file system refused.
    #[error("accessing {}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file holds something else than tabs, such as one from an older build.
    #[error("reading the tabs file")]
    Format(#[source] serde_json::Error),
}

impl From<JsonFileError> for PreferencesError {
    fn from(error: JsonFileError) -> Self {
        match error {
            JsonFileError::Io { path, source } => Self::Io { path, source },
            JsonFileError::Format(error) => Self::Format(error),
        }
    }
}

/// The tabs as the user left them, on disk: restored at launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    file: JsonFile,
}

impl Preferences {
    /// The tabs file at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            file: JsonFile::new(path),
        }
    }

    /// The tabs file in the user's cache folder, beside the snapshot, `home` being their home
    /// folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(TABS))
    }

    /// The tabs last saved, none before the first save.
    ///
    /// # Errors
    /// [`PreferencesError`] when the file can't be read or holds no tabs.
    pub fn load(&self) -> Result<Option<Tabs>, PreferencesError> {
        Ok(self.file.load()?)
    }

    /// Writes `tabs`, whole or not at all.
    ///
    /// # Errors
    /// [`PreferencesError`] when the file can't be written.
    pub fn save(&self, tabs: &Tabs) -> Result<(), PreferencesError> {
        Ok(self.file.save(tabs)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_back_what_it_saved() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let preferences = Preferences::in_home(dir.path());
        let tabs = Tabs {
            order: vec![PathBuf::from("/repo/weathr"), PathBuf::from("/repo/api")],
            open: Some(PathBuf::from("/repo/api")),
        };
        preferences.save(&tabs)?;
        assert_eq!(preferences.load()?, Some(tabs));
        Ok(())
    }

    #[test]
    fn has_nothing_before_the_first_save() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(Preferences::in_home(dir.path()).load()?, None);
        Ok(())
    }
}
