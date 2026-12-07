//! A value the user left, saved in their cache folder and restored at launch.

use std::{io, marker::PhantomData, path::PathBuf};

use serde::{Serialize, de::DeserializeOwned};

use crate::sync::{JsonFile, JsonFileError};

/// A saved file that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum SavedFileError {
    /// The file system refused.
    #[error("accessing {}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file holds something else than the value, such as one from an older build.
    #[error("reading a saved file")]
    Format(#[source] serde_json::Error),
}

impl From<JsonFileError> for SavedFileError {
    fn from(error: JsonFileError) -> Self {
        match error {
            JsonFileError::Io { path, source } => Self::Io { path, source },
            JsonFileError::Format(error) => Self::Format(error),
        }
    }
}

/// A `T` on disk: restored at launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFile<T> {
    file: JsonFile,
    value: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> SavedFile<T> {
    /// The file at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            file: JsonFile::new(path),
            value: PhantomData,
        }
    }

    /// The value last saved, none before the first save.
    ///
    /// # Errors
    /// [`SavedFileError`] when the file can't be read or holds no `T`.
    pub fn load(&self) -> Result<Option<T>, SavedFileError> {
        Ok(self.file.load()?)
    }

    /// Writes `value`, whole or not at all.
    ///
    /// # Errors
    /// [`SavedFileError`] when the file can't be written.
    pub fn save(&self, value: &T) -> Result<(), SavedFileError> {
        Ok(self.file.save(value)?)
    }
}
