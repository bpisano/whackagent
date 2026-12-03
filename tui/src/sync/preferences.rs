use std::path::{Path, PathBuf};

use super::{CacheError, json_file::JsonFile};
use crate::domain::Tabs;

const TABS: &str = ".cache/whackagent/tabs.json";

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
    /// [`CacheError`] when the file can't be read or holds no tabs.
    pub fn load(&self) -> Result<Option<Tabs>, CacheError> {
        self.file.load()
    }

    /// Writes `tabs`, whole or not at all.
    ///
    /// # Errors
    /// [`CacheError`] when the file can't be written.
    pub fn save(&self, tabs: &Tabs) -> Result<(), CacheError> {
        self.file.save(tabs)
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
