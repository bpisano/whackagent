//! The backlog of a `files` project: one list item per task file, linking it, in priority order.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use super::SourceError;
use crate::domain::TaskKey;

/// The backlog file of a `files` project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlog {
    path: PathBuf,
}

impl Backlog {
    /// The backlog at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The display index of each task it links, by the task's key: its item's position, from 1.
    /// None linked without a backlog.
    ///
    /// # Errors
    /// [`SourceError::Read`] when the backlog exists but can't be read.
    pub fn display_indexes(&self) -> Result<HashMap<TaskKey, usize>, SourceError> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Ok(display_indexes(&text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(HashMap::new()),
            Err(source) => Err(SourceError::Read {
                path: self.path.clone(),
                source,
            }),
        }
    }
}

/// Whether `line` is a list item, commented examples left out.
pub(crate) fn is_item(line: &str) -> bool {
    line.trim_start().starts_with("- [")
}

/// Where `line`'s link ends, past its `)`.
pub(crate) fn link_end(line: &str) -> Option<usize> {
    let open = line.find("](")? + 2;
    Some(open + line[open..].find(')')? + 1)
}

/// What `line`'s link points at: `tasks/add-login.md` in `- [Add login](tasks/add-login.md)`.
pub(crate) fn link_target(line: &str) -> Option<&str> {
    let open = line.find("](")? + 2;
    Some(&line[open..link_end(line)? - 1])
}

/// The key of each task file the items of `text` link, mapped to its item's position from 1.
fn display_indexes(text: &str) -> HashMap<TaskKey, usize> {
    text.lines()
        .filter(|line| is_item(line))
        .filter_map(link_target)
        .filter_map(|target| Path::new(target).file_stem()?.to_str())
        .enumerate()
        .map(|(place, stem)| (TaskKey::from_stem(stem), place + 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(slug: &str) -> TaskKey {
        TaskKey::Slug(slug.to_owned())
    }

    #[test]
    fn numbers_the_items_across_sections_from_one() {
        let text = "# Backlog\n\n## Todo\n\n<!-- - [Add login](tasks/add-login.md) -->\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Fix crash](tasks/fix-crash.md)\n\n## Done\n\n- [Old](tasks/old.md)\n";
        let indexes = display_indexes(text);
        assert_eq!(indexes.get(&slug("add-apple-login")), Some(&1));
        assert_eq!(indexes.get(&slug("fix-crash")), Some(&2));
        assert_eq!(indexes.get(&slug("old")), Some(&3));
        assert_eq!(indexes.get(&slug("add-login")), None);
    }

    #[test]
    fn no_backlog_no_index() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(
            Backlog::new(dir.path().join("BACKLOG.md")).display_indexes()?,
            HashMap::new()
        );
        Ok(())
    }

    #[test]
    fn a_link_points_at_its_task_file() {
        assert_eq!(
            link_target("- [Add login](tasks/add-login.md) · Login"),
            Some("tasks/add-login.md")
        );
    }
}
