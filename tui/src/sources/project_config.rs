use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::domain::{Backend, UnknownBackend};

const CONFIG: &str = ".whackagent/config.md";
const DEFAULT_TASKS: &str = ".whackagent/tasks";
const DEFAULT_BRANCH_PREFIX: &str = "wa/";

/// What a project's `.whackagent/config.md` says about its tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectConfig {
    /// Where its task states live.
    pub backend: Backend,
    /// Its task folder, relative to each checkout unless absolute.
    pub tasks: PathBuf,
    /// What its task branches start with: `wa/` in `wa/10-add-collection`.
    pub branch_prefix: String,
}

/// A config that can't be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file exists but can't be read.
    #[error("reading {}", .path.display())]
    Read {
        /// The config file.
        path: PathBuf,
        /// Why it failed.
        source: io::Error,
    },
    /// `tasks.backend` names no backend.
    #[error(transparent)]
    Backend(#[from] UnknownBackend),
}

impl ProjectConfig {
    /// The config of the project at `root`, none when it has no whackagent config.
    ///
    /// # Errors
    /// [`ConfigError`] when the file can't be read or names an unknown backend.
    pub fn read(root: &Path) -> Result<Option<Self>, ConfigError> {
        let path = root.join(CONFIG);
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).map(Some),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(ConfigError::Read { path, source }),
        }
    }

    /// The config `text` says; a missing key takes its default.
    ///
    /// # Errors
    /// [`ConfigError::Backend`] when `tasks.backend` names no backend.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let backend = nested(text, "tasks", "backend")
            .map(str::parse)
            .transpose()?
            .unwrap_or_default();
        let tasks = PathBuf::from(nested(text, "paths", "tasks").unwrap_or(DEFAULT_TASKS));
        let branch_prefix = nested(text, "branch", "prefix")
            .unwrap_or(DEFAULT_BRANCH_PREFIX)
            .to_owned();
        Ok(Self {
            backend,
            tasks,
            branch_prefix,
        })
    }

    /// The task folder inside `checkout`.
    #[must_use]
    pub fn tasks_in(&self, checkout: &Path) -> PathBuf {
        checkout.join(&self.tasks)
    }
}

/// The value of `key` inside the top-level `block:`, comment and quotes left out.
fn nested<'a>(text: &'a str, block: &str, key: &str) -> Option<&'a str> {
    let header = format!("{block}:");
    text.lines()
        .skip_while(|line| !line.starts_with(&header))
        .skip(1)
        .take_while(|line| line.starts_with(' ') || line.trim().is_empty())
        .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix(':'))
        .map(|value| {
            value
                .split(" #")
                .next()
                .unwrap_or(value)
                .trim()
                .trim_matches('"')
        })
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG_TEXT: &str = "---\nprimary_language: rust\n\npaths:                 # where\n  backlog: .whackagent/BACKLOG.md\n  tasks: docs/tasks     # task files\n\ntasks:                 # where tasks live\n  backend: plane       # files | github | plane\n  project: https://plane.so/p/web\n\nbranch:\n  per_task: true\n  prefix: \"task/\"       # branch name\n";

    #[test]
    fn reads_the_backend_and_task_folder() -> anyhow::Result<()> {
        assert_eq!(
            ProjectConfig::parse(CONFIG_TEXT)?,
            ProjectConfig {
                backend: Backend::Plane,
                tasks: PathBuf::from("docs/tasks"),
                branch_prefix: "task/".to_owned(),
            }
        );
        Ok(())
    }

    #[test]
    fn missing_keys_take_their_default() -> anyhow::Result<()> {
        assert_eq!(
            ProjectConfig::parse("---\nprimary_language: rust\n")?,
            ProjectConfig {
                backend: Backend::Files,
                tasks: PathBuf::from(DEFAULT_TASKS),
                branch_prefix: DEFAULT_BRANCH_PREFIX.to_owned(),
            }
        );
        Ok(())
    }

    #[test]
    fn refuses_an_unknown_backend() {
        assert!(matches!(
            ProjectConfig::parse("tasks:\n  backend: jira\n"),
            Err(ConfigError::Backend(_))
        ));
    }

    #[test]
    fn a_repo_without_config_has_none() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(ProjectConfig::read(dir.path())?, None);
        Ok(())
    }
}
