//! What the threads were told outside their sessions, saved beside the hidden sessions and
//! restored at launch.

use std::path::Path;

use crate::{domain::ThreadEvents, saved_file::SavedFile};

const THREAD_EVENTS: &str = ".cache/whackagent/thread-events.json";

/// What the threads were told, on disk: restored at launch.
pub type ThreadEventsFile = SavedFile<ThreadEvents>;

impl ThreadEventsFile {
    /// The thread events file in the user's cache folder, beside the hidden sessions, `home`
    /// being their home folder.
    #[must_use]
    pub fn in_home(home: &Path) -> Self {
        Self::new(home.join(THREAD_EVENTS))
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::domain::{HeldPr, SessionId, TaskId, TaskKey};

    #[test]
    fn gives_back_what_it_saved() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = ThreadEventsFile::in_home(dir.path());
        let mut events = ThreadEvents::new();
        let thread = SessionId("t".to_owned());
        events.add(
            thread.clone(),
            HeldPr {
                pr: 140,
                task: TaskKey::Number(TaskId(131)),
                reason: "checks en échec".to_owned(),
            },
            SystemTime::UNIX_EPOCH,
        );
        events.see(&thread);
        file.save(&events)?;
        assert_eq!(file.load()?, Some(events));
        Ok(())
    }

    #[test]
    fn has_nothing_before_the_first_save() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(ThreadEventsFile::in_home(dir.path()).load()?, None);
        Ok(())
    }
}
