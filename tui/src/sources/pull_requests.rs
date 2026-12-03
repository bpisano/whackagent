use std::{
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
struct Listed {
    number: u32,
    state: String,
    is_draft: bool,
    head_ref_name: String,
    url: String,
    merged_at: Option<String>,
}

impl Listed {
    /// The task its branch names, with its pull request: none for a branch not starting with
    /// `prefix`.
    fn into_pair(self, prefix: &str) -> Option<(TaskKey, PullRequest)> {
        let key = TaskKey::from_stem(self.head_ref_name.strip_prefix(prefix)?);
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
            },
        ))
    }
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
                "number,state,isDraft,headRefName,url,mergedAt",
            ],
            root,
        )?;
        let listed: Vec<Listed> = serde_json::from_str(&output)?;
        let mut pairs: Vec<(TaskKey, PullRequest)> = Vec::new();
        for (key, pr) in listed
            .into_iter()
            .filter_map(|listed| listed.into_pair(prefix))
        {
            if pairs.iter().all(|(kept, _)| *kept != key) {
                pairs.push((key, pr));
            }
        }
        Ok(pairs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::TaskId, sources::testing::FakeRunner};

    #[test]
    fn keys_each_pull_request_by_its_task_branch() -> anyhow::Result<()> {
        let output = r#"[
            {"number": 31, "state": "OPEN", "isDraft": true, "headRefName": "wa/10-add-collection", "url": "u31", "mergedAt": null},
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
                    }
                ),
                (
                    TaskKey::Slug("add-login".to_owned()),
                    PullRequest {
                        number: 29,
                        state: PrState::Open,
                        url: "u29".to_owned(),
                        merged_at: None,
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
}
