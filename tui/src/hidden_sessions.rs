//! The sessions the user hid from the agents panel, saved beside the tabs and restored at launch.

use std::path::Path;

use crate::{domain::HiddenSessions, saved_file::SavedFile};

const HIDDEN: &str = ".cache/whackagent/hidden.json";

/// The sessions the user hid, on disk: restored at launch.
pub type HiddenSessionsFile = SavedFile<HiddenSessions>;

impl HiddenSessionsFile {
    /// The hidden sessions file in the user's cache folder, beside the tabs, `home` being their
    /// home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(HIDDEN))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Session;
    use std::time::SystemTime;

    #[test]
    fn gives_back_what_it_saved() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = HiddenSessionsFile::in_home(dir.path());
        let mut hidden = HiddenSessions::default();
        let session = Session::sample();
        hidden.hide(&session, [&session], SystemTime::now());
        file.save(&hidden)?;
        assert_eq!(file.load()?, Some(hidden));
        Ok(())
    }

    #[test]
    fn has_nothing_before_the_first_save() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(HiddenSessionsFile::in_home(dir.path()).load()?, None);
        Ok(())
    }
}
