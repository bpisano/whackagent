//! The tabs as the user left them, saved beside the snapshot and restored at launch.

use std::path::Path;

use crate::{domain::Tabs, saved_file::SavedFile};

const TABS: &str = ".cache/whackagent/tabs.json";

/// The tabs as the user left them, on disk: restored at launch.
pub type Preferences = SavedFile<Tabs>;

impl Preferences {
    /// The tabs file in the user's cache folder, beside the snapshot, `home` being their home
    /// folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(TABS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
