use std::{path::Path, sync::Arc};

use super::{RunError, Runner};
use crate::domain::newer_release;

const GIT: &str = "git";
/// Where whackagent's releases are tagged.
pub const REPO_URL: &str = "https://github.com/bpisano/whackagent";

/// Reads whackagent's releases from its repo, through `git`.
#[derive(Clone)]
pub struct Releases {
    runner: Arc<dyn Runner>,
}

impl Releases {
    /// Runs `git` through `runner`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        Self { runner }
    }

    /// The highest release tag, `v1.1.0`, when `current` comes before it; none otherwise.
    ///
    /// # Errors
    /// [`RunError`] when the repo can't be reached or `git` fails.
    pub fn newer(&self, current: &str) -> Result<Option<String>, RunError> {
        let listing = self.runner.run(
            Path::new(GIT),
            &["ls-remote", "--tags", REPO_URL],
            Path::new("/"),
        )?;
        Ok(newer_release(&listing, current))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::sources::testing::FakeRunner;

    #[test]
    fn lists_the_tags_of_the_repo() -> anyhow::Result<()> {
        let runner = Arc::new(FakeRunner::answering("a1\trefs/tags/v1.1.0\n"));
        let releases = Releases::new(Arc::clone(&runner) as Arc<dyn Runner>);
        assert_eq!(releases.newer("1.0.0")?, Some("v1.1.0".to_owned()));
        assert_eq!(
            runner.calls(),
            [format!("git ls-remote --tags {REPO_URL} @ /")]
        );
        Ok(())
    }

    #[test]
    fn an_unreachable_repo_is_an_error() {
        let releases = Releases::new(Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from(GIT),
            stderr: "Could not resolve host: github.com".to_owned(),
        })));
        assert!(releases.newer("1.0.0").is_err());
    }
}
