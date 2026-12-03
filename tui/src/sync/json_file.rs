use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};

/// A JSON file that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub(crate) enum JsonFileError {
    #[error("accessing {}", .path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("reading a JSON file")]
    Format(#[from] serde_json::Error),
}

/// One JSON file of the cache folder, written whole or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JsonFile {
    path: PathBuf,
}

impl JsonFile {
    pub(crate) fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// What the file holds, none before the first save.
    pub(crate) fn load<T: DeserializeOwned>(&self) -> Result<Option<T>, JsonFileError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(self.io_error(source)),
        };
        Ok(Some(serde_json::from_str(&text)?))
    }

    /// Writes `value` through a draft renamed over the file: a reader never sees half a file.
    pub(crate) fn save(&self, value: &impl Serialize) -> Result<(), JsonFileError> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| self.io_error(source))?;
        }
        let text = serde_json::to_string(value)?;
        let draft = self.path.with_extension("json.tmp");
        fs::write(&draft, text).map_err(|source| self.io_error(source))?;
        fs::rename(&draft, &self.path).map_err(|source| self.io_error(source))
    }

    fn io_error(&self, source: io::Error) -> JsonFileError {
        JsonFileError::Io {
            path: self.path.clone(),
            source,
        }
    }
}
