use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// What tells a file changed without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

/// The stamp of the file at `path`, none when it is missing.
fn stamp(path: &Path) -> Option<Stamp> {
    fs::metadata(path).ok().map(|metadata| Stamp {
        modified: metadata.modified().ok(),
        len: metadata.len(),
    })
}

/// What each file held when last parsed: a file is parsed again only once its stamp changes.
#[derive(Debug, Clone)]
pub(super) struct FileCache<T> {
    entries: HashMap<PathBuf, (Option<Stamp>, T)>,
    seen: HashSet<PathBuf>,
    parses: usize,
}

impl<T> Default for FileCache<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            seen: HashSet::new(),
            parses: 0,
        }
    }
}

impl<T> FileCache<T> {
    /// What `parse` reads at `path`, or read there before if the file has not changed since. A
    /// failure is not kept: the next call tries again.
    pub(super) fn get<E>(
        &mut self,
        path: &Path,
        parse: impl FnOnce(&Path) -> Result<T, E>,
    ) -> Result<&T, E> {
        self.seen.insert(path.to_path_buf());
        // Taken before the read: a write landing during it shows as a change next time.
        let stamp = stamp(path);
        let entry = match self.entries.entry(path.to_path_buf()) {
            Entry::Occupied(mut entry) => {
                if entry.get().0 != stamp {
                    let value = parse(path)?;
                    self.parses += 1;
                    entry.insert((stamp, value));
                }
                entry.into_mut()
            }
            Entry::Vacant(entry) => {
                let value = parse(path)?;
                self.parses += 1;
                entry.insert((stamp, value))
            }
        };
        Ok(&entry.1)
    }

    /// Forgets the files not asked for since the last sweep.
    pub(super) fn sweep(&mut self) {
        self.entries.retain(|path, _| self.seen.contains(path));
        self.seen.clear();
    }

    /// Files parsed since the cache was made.
    pub(super) const fn parses(&self) -> usize {
        self.parses
    }
}
