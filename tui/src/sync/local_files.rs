use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::sources::Watch;

const SESSIONS: &str = "sessions";
const TRANSCRIPTS: &str = "projects";
const PLUGINS: &str = "plugins";
const INSTALLS: &str = "installed_plugins.json";

/// What a changed file of this machine, outside every repo, holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalChange {
    /// The workspace journal.
    Journal,
    /// Claude's session files and transcripts.
    Sessions,
    /// The list of installed plugins.
    Installs,
}

/// The files outside every repo the sync watches: the journal and Claude's own.
#[derive(Debug)]
pub(super) struct LocalFiles {
    claude_home: PathBuf,
    journal: PathBuf,
}

impl LocalFiles {
    /// Claude's files under `claude_home` and the `journal`, its folder created when missing so
    /// that its first write is seen.
    pub(super) fn new(claude_home: &Path, journal: &Path) -> Self {
        Self {
            claude_home: claude_home
                .canonicalize()
                .unwrap_or_else(|_| claude_home.to_path_buf()),
            journal: canonical_file(journal),
        }
    }

    /// Watches each folder not watched yet: one Claude has not made is watched at a later call.
    /// An unwatchable one is still read on the pull requests' interval.
    pub(super) fn watch(&self, watch: &mut Watch) {
        if let Some(folder) = self.journal.parent() {
            watch.add_shallow(folder, folder).ok();
        }
        let sessions = self.claude_home.join(SESSIONS);
        watch.add_shallow(&sessions, &sessions).ok();
        let transcripts = self.claude_home.join(TRANSCRIPTS);
        watch.add(&transcripts, &transcripts).ok();
        let plugins = self.claude_home.join(PLUGINS);
        watch.add_shallow(&plugins, &plugins).ok();
    }

    /// What changing `path` moved, none for a file the sync doesn't read here.
    pub(super) fn change(&self, path: &Path) -> Option<LocalChange> {
        if path == self.journal {
            Some(LocalChange::Journal)
        } else if path.starts_with(self.claude_home.join(SESSIONS))
            || path.starts_with(self.claude_home.join(TRANSCRIPTS))
        {
            Some(LocalChange::Sessions)
        } else if path == self.claude_home.join(PLUGINS).join(INSTALLS) {
            Some(LocalChange::Installs)
        } else {
            None
        }
    }
}

/// `file` as the watcher names it, its folder created when missing; `file` itself when the folder
/// can't be.
fn canonical_file(file: &Path) -> PathBuf {
    let canonical = || {
        let folder = file.parent()?;
        fs::create_dir_all(folder).ok()?;
        Some(folder.canonicalize().ok()?.join(file.file_name()?))
    };
    canonical().unwrap_or_else(|| file.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_what_each_watched_file_holds() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let root = home.path().canonicalize()?;
        let claude = root.join(".claude");
        fs::create_dir_all(&claude)?;
        let cache = root.join(".cache/whackagent");
        let files = LocalFiles::new(&claude, &cache.join("workspaces.jsonl"));
        let changes = [
            cache.join("workspaces.jsonl"),
            cache.join("snapshot.json"),
            claude.join("sessions/1.json"),
            claude.join("projects/-repo/s1.jsonl"),
            claude.join("plugins/installed_plugins.json"),
        ]
        .map(|path| files.change(&path));
        assert_eq!(
            changes,
            [
                Some(LocalChange::Journal),
                None,
                Some(LocalChange::Sessions),
                Some(LocalChange::Sessions),
                Some(LocalChange::Installs),
            ]
        );
        Ok(())
    }
}
