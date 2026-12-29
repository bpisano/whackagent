use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use serde::Deserialize;

use super::{Runner, SourceError};
use crate::domain::{PrState, PullRequest, TaskKey};

const GH: &str = "gh";
const LIMIT: &str = "100";

/// One pull request of `gh pr list --json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPullRequest {
    number: u32,
    state: String,
    is_draft: bool,
    head_ref_name: String,
    #[serde(default)]
    base_ref_name: String,
    url: String,
    merged_at: Option<String>,
}

impl GhPullRequest {
    /// The task its branch names, with its pull request: none for a branch not starting with
    /// `prefix`.
    fn into_pair(self, prefix: &str) -> Option<(TaskKey, PullRequest)> {
        let key = TaskKey::from_stem(self.head_ref_name.strip_prefix(prefix)?);
        let head = self.head_ref_name;
        let state = match (self.state.as_str(), self.is_draft) {
            ("MERGED", _) => PrState::Merged,
            ("CLOSED", _) => PrState::Closed,
            (_, true) => PrState::Draft,
            _ => PrState::Open,
        };
        Some((
            key,
            PullRequest {
                number: self.number,
                state,
                url: self.url,
                merged_at: self.merged_at.as_deref().and_then(merge_date),
                head,
                base: self.base_ref_name,
            },
        ))
    }
}

/// The branches of a pull request, as `gh pr view --json` prints them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrBranches {
    /// The branch it brings in.
    pub head_ref_name: String,
    /// The branch it lands on.
    pub base_ref_name: String,
}

/// A merged pull request, as `gh pr list --json baseRefName` prints it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhMerged {
    base_ref_name: String,
}

/// Whether a pull request merges cleanly, as `gh pr view --json mergeable` prints it.
#[derive(Debug, Deserialize)]
struct GhMergeable {
    mergeable: String,
}

/// The date `gh` prints, `2026-12-02T10:30:00Z`; anything else (an unmerged pull request's zero
/// date) leaves it unknown.
fn merge_date(text: &str) -> Option<SystemTime> {
    humantime::parse_rfc3339(text).ok()
}

/// Pull requests of a repo, through `gh`, keyed by the task their branch names.
#[derive(Clone)]
pub struct PullRequests {
    runner: Arc<dyn Runner>,
}

impl PullRequests {
    /// Runs `gh` through `runner`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        Self { runner }
    }

    /// The newest pull request of each task branch in the repo at `root`, task branches
    /// starting with `prefix`.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` fails (offline, not logged in) or prints something else.
    pub fn list(
        &self,
        root: &Path,
        prefix: &str,
    ) -> Result<Vec<(TaskKey, PullRequest)>, SourceError> {
        let output = self.runner.run(
            &PathBuf::from(GH),
            &[
                "pr",
                "list",
                "--state",
                "all",
                "--limit",
                LIMIT,
                "--json",
                "number,state,isDraft,headRefName,baseRefName,url,mergedAt",
            ],
            root,
        )?;
        let listed: Vec<GhPullRequest> = serde_json::from_str(&output)?;
        let mut seen = HashSet::new();
        Ok(listed
            .into_iter()
            .filter_map(|listed| listed.into_pair(prefix))
            .filter(|(key, _)| seen.insert(key.clone()))
            .collect())
    }

    /// The branches of the pull request `pr` in the repo at `root`.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` fails or prints something else.
    pub fn branches(&self, pr: u32, root: &Path) -> Result<PrBranches, SourceError> {
        let number = pr.to_string();
        let output = self.gh(
            &["pr", "view", &number, "--json", "headRefName,baseRefName"],
            root,
        )?;
        Ok(serde_json::from_str(&output)?)
    }

    /// The branch a pull request merged from `head` landed on, none when none merged.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` fails or prints something else.
    pub fn merged_base(&self, head: &str, root: &Path) -> Result<Option<String>, SourceError> {
        let output = self.gh(
            &[
                "pr",
                "list",
                "--head",
                head,
                "--state",
                "merged",
                "--json",
                "baseRefName",
            ],
            root,
        )?;
        let merged: Vec<GhMerged> = serde_json::from_str(&output)?;
        Ok(merged.into_iter().next().map(|merged| merged.base_ref_name))
    }

    /// Moves the pull request `pr` onto `base`. GitHub moves it there by itself when the branch
    /// it was on is deleted at its merge, then refuses the same move: already there is done.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` refuses and `pr` isn't on `base`.
    pub fn retarget(&self, pr: u32, base: &str, root: &Path) -> Result<(), SourceError> {
        let Err(refused) = self.gh(&["pr", "edit", &pr.to_string(), "--base", base], root) else {
            return Ok(());
        };
        match self.branches(pr, root) {
            Ok(now) if now.base_ref_name == base => Ok(()),
            _ => Err(refused),
        }
    }

    /// Merges the pull request `pr` with a merge commit.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` refuses: red checks, a conflict.
    pub fn merge(&self, pr: u32, root: &Path) -> Result<(), SourceError> {
        self.gh(&["pr", "merge", &pr.to_string(), "--merge"], root)?;
        Ok(())
    }

    /// Whether the pull request `pr` conflicts with its base: `CONFLICTING`, not a check still
    /// red or a mergeability `gh` hasn't worked out yet.
    ///
    /// # Errors
    /// [`SourceError`] when `gh` fails or prints something else.
    pub fn is_conflicting(&self, pr: u32, root: &Path) -> Result<bool, SourceError> {
        let output = self.gh(
            &["pr", "view", &pr.to_string(), "--json", "mergeable"],
            root,
        )?;
        let viewed: GhMergeable = serde_json::from_str(&output)?;
        Ok(viewed.mergeable == "CONFLICTING")
    }

    fn gh(&self, args: &[&str], root: &Path) -> Result<String, SourceError> {
        Ok(self.runner.run(Path::new(GH), args, root)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::TaskId, sources::testing::FakeRunner};

    #[test]
    fn keys_each_pull_request_by_its_task_branch() -> anyhow::Result<()> {
        let output = r#"[
            {"number": 31, "state": "OPEN", "isDraft": true, "headRefName": "wa/10-add-collection", "baseRefName": "main", "url": "u31", "mergedAt": null},
            {"number": 30, "state": "MERGED", "isDraft": false, "headRefName": "wa/10-add-collection", "url": "u30"},
            {"number": 29, "state": "OPEN", "isDraft": false, "headRefName": "wa/add-login", "url": "u29", "mergedAt": "0001-01-01T00:00:00Z"}
        ]"#;
        let prs = PullRequests::new(Arc::new(FakeRunner::answering(output)));
        assert_eq!(
            prs.list(Path::new("/repo"), "wa/")?,
            vec![
                (
                    TaskKey::Number(TaskId(10)),
                    PullRequest {
                        number: 31,
                        state: PrState::Draft,
                        url: "u31".to_owned(),
                        merged_at: None,
                        head: "wa/10-add-collection".to_owned(),
                        base: "main".to_owned(),
                    }
                ),
                (
                    TaskKey::Slug("add-login".to_owned()),
                    PullRequest {
                        number: 29,
                        state: PrState::Open,
                        url: "u29".to_owned(),
                        merged_at: None,
                        head: "wa/add-login".to_owned(),
                        base: String::new(),
                    }
                ),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_branch_off_the_task_prefix_marks_no_task() -> anyhow::Result<()> {
        let output = r#"[{"number": 32, "state": "MERGED", "isDraft": false,
            "headRefName": "fix/12-crash", "url": "u32", "mergedAt": "2026-12-02T10:30:00Z"}]"#;
        let prs = PullRequests::new(Arc::new(FakeRunner::answering(output)))
            .list(Path::new("/repo"), "wa/")?;
        assert_eq!(prs, Vec::new());
        Ok(())
    }

    #[test]
    fn a_merged_pull_request_carries_its_merge_date() -> anyhow::Result<()> {
        let output = r#"[{"number": 30, "state": "MERGED", "isDraft": false,
            "headRefName": "wa/10-add-collection", "url": "u30", "mergedAt": "2026-12-02T10:30:00Z"}]"#;
        let prs = PullRequests::new(Arc::new(FakeRunner::answering(output)))
            .list(Path::new("/repo"), "wa/")?;
        let merged_at = prs.first().and_then(|(_, pr)| pr.merged_at);
        assert_eq!(
            merged_at,
            Some(humantime::parse_rfc3339("2026-12-02T10:30:00Z")?)
        );
        Ok(())
    }

    #[test]
    fn only_a_conflicting_pull_request_conflicts() -> anyhow::Result<()> {
        let root = Path::new("/repo");
        let conflicting = PullRequests::new(Arc::new(FakeRunner::answering(
            r#"{"mergeable":"CONFLICTING"}"#,
        )));
        let unknown = PullRequests::new(Arc::new(FakeRunner::answering(
            r#"{"mergeable":"UNKNOWN"}"#,
        )));
        assert_eq!(
            (
                conflicting.is_conflicting(66, root)?,
                unknown.is_conflicting(66, root)?
            ),
            (true, false)
        );
        Ok(())
    }
}
