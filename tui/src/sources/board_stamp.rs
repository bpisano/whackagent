use std::{fs, path::Path};

use serde::Deserialize;

const GITHUB_CACHE: &str = ".git/whackagent/github-cache.json";
const STAMP_EXTENSION: &str = "stamp";

/// The board `github-board` caches for a repo.
#[derive(Debug, Deserialize)]
struct GithubCache {
    owner: String,
    project_number: u32,
}

/// The file name `github-board` touches after each write to the board of the repo whose main
/// checkout is `root`: `<owner>-<project number>.stamp`. None while the script never ran there,
/// its cache unreadable: that board then refreshes on its TTL alone.
#[must_use]
pub fn github_stamp(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(GITHUB_CACHE)).ok()?;
    let cache: GithubCache = serde_json::from_str(&text).ok()?;
    Some(format!(
        "{}-{}.{STAMP_EXTENSION}",
        cache.owner, cache.project_number
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_stamp_after_the_cached_board() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        fs::create_dir_all(root.path().join(".git/whackagent"))?;
        fs::write(
            root.path().join(GITHUB_CACHE),
            r#"{"repo": "bpisano/whackagent", "owner": "bpisano", "project_number": 3}"#,
        )?;
        assert_eq!(
            github_stamp(root.path()),
            Some("bpisano-3.stamp".to_owned())
        );
        Ok(())
    }

    #[test]
    fn a_repo_the_script_never_ran_in_has_no_stamp() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        assert_eq!(github_stamp(root.path()), None);
        Ok(())
    }
}
