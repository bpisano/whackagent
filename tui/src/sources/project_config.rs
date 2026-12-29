use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::domain::{Backend, UnknownBackend};

const CONFIG: &str = ".whackagent/config.md";
const DEFAULT_TASKS: &str = ".whackagent/tasks";
const DEFAULT_BACKLOG: &str = ".whackagent/BACKLOG.md";
const DEFAULT_BRANCH_PREFIX: &str = "wa/";
const VERSION_KEY: &str = "whackagent_version";

/// What a project's `.whackagent/config.md` says about its tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectConfig {
    /// Where its task states live.
    pub backend: Backend,
    /// Its board, `tasks.project`: `<owner>/<number>` on GitHub. None
    /// when unset.
    pub board: Option<String>,
    /// Its task folder, relative to each checkout unless absolute.
    pub tasks: PathBuf,
    /// Its backlog, the order of its task files, relative to the repo root unless absolute.
    pub backlog: PathBuf,
    /// What its task branches start with: `wa/` in `wa/10-add-collection`.
    pub branch_prefix: String,
    /// The whackagent version it was last set up or updated with, none when not stamped.
    pub version: Option<String>,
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

/// Whether the folder at `root` has a whackagent config.
#[must_use]
pub fn is_configured(root: &Path) -> bool {
    root.join(CONFIG).is_file()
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
        let board = nested(text, "tasks", "project").map(str::to_owned);
        let tasks = PathBuf::from(nested(text, "paths", "tasks").unwrap_or(DEFAULT_TASKS));
        let backlog = PathBuf::from(nested(text, "paths", "backlog").unwrap_or(DEFAULT_BACKLOG));
        let branch_prefix = nested(text, "branch", "prefix")
            .unwrap_or(DEFAULT_BRANCH_PREFIX)
            .to_owned();
        let version = top_level(text, VERSION_KEY).map(str::to_owned);
        Ok(Self {
            backend,
            board,
            tasks,
            backlog,
            branch_prefix,
            version,
        })
    }

    /// The config of the project at `root`, every key at its default without a config.
    ///
    /// # Errors
    /// [`ConfigError`] when the file can't be read or names an unknown backend.
    pub fn of(root: &Path) -> Result<Self, ConfigError> {
        Self::read(root)?.map_or_else(|| Self::parse(""), Ok)
    }

    /// What the task branches of the project at `root` start with, `wa/` without a config.
    ///
    /// # Errors
    /// [`ConfigError`] when the file can't be read or names an unknown backend.
    pub fn branch_prefix_of(root: &Path) -> Result<String, ConfigError> {
        Ok(Self::read(root)?.map_or_else(
            || DEFAULT_BRANCH_PREFIX.to_owned(),
            |config| config.branch_prefix,
        ))
    }

    /// The task folder inside `checkout`.
    #[must_use]
    pub fn tasks_in(&self, checkout: &Path) -> PathBuf {
        checkout.join(&self.tasks)
    }

    /// The backlog of the repo checked out at `root`.
    #[must_use]
    pub fn backlog_in(&self, root: &Path) -> PathBuf {
        root.join(&self.backlog)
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
        .and_then(bare)
}

/// The value of the top-level `key`, comment and quotes left out.
fn top_level<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .and_then(bare)
}

/// `value` without its comment and quotes, none when nothing is left.
fn bare(value: &str) -> Option<&str> {
    let value = value
        .split(" #")
        .next()
        .unwrap_or(value)
        .trim()
        .trim_matches('"');
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG_TEXT: &str = "---\nwhackagent_version: 0.41.0   # plugin version\nprimary_language: rust\n\npaths:                 # where\n  backlog: .whackagent/BACKLOG.md\n  tasks: docs/tasks     # task files\n\ntasks:                 # where tasks live\n  backend: github      # files | github\n  project: bpisano/3\n\nbranch:\n  per_task: true\n  prefix: \"task/\"       # branch name\n";

    #[test]
    fn reads_the_backend_and_task_folder() -> anyhow::Result<()> {
        assert_eq!(
            ProjectConfig::parse(CONFIG_TEXT)?,
            ProjectConfig {
                backend: Backend::Github,
                board: Some("bpisano/3".to_owned()),
                tasks: PathBuf::from("docs/tasks"),
                backlog: PathBuf::from(".whackagent/BACKLOG.md"),
                branch_prefix: "task/".to_owned(),
                version: Some("0.41.0".to_owned()),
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
                board: None,
                tasks: PathBuf::from(DEFAULT_TASKS),
                backlog: PathBuf::from(DEFAULT_BACKLOG),
                branch_prefix: DEFAULT_BRANCH_PREFIX.to_owned(),
                version: None,
            }
        );
        Ok(())
    }

    #[test]
    fn an_unset_board_is_none() -> anyhow::Result<()> {
        let config =
            ProjectConfig::parse("tasks:\n  backend: github\n  project: \"\"   # board\n")?;
        assert_eq!(config.board, None);
        Ok(())
    }

    #[test]
    fn an_empty_stamp_is_none() -> anyhow::Result<()> {
        let config = ProjectConfig::parse("whackagent_version: \"\"   # plugin version\n")?;
        assert_eq!(config.version, None);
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
    fn refuses_plane_gone_from_the_plugin() {
        assert!(matches!(
            ProjectConfig::parse("tasks:\n  backend: plane\n"),
            Err(ConfigError::Backend(_))
        ));
    }

    #[test]
    fn a_repo_without_config_has_none() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(ProjectConfig::read(dir.path())?, None);
        Ok(())
    }

    #[test]
    fn reads_the_backlog_path() -> anyhow::Result<()> {
        let config = ProjectConfig::parse("paths:\n  backlog: docs/BACKLOG.md\n")?;
        assert_eq!(
            config.backlog_in(Path::new("/repo")),
            Path::new("/repo/docs/BACKLOG.md")
        );
        Ok(())
    }

    #[test]
    fn a_repo_without_config_takes_every_default() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(ProjectConfig::of(dir.path())?, ProjectConfig::parse("")?);
        Ok(())
    }
}
