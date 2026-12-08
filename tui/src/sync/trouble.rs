use crate::{
    domain::SyncTrouble,
    sources::{RunError, SourceError},
};

/// What `gh` says when it isn't logged in or its token lacks a scope, lowercased.
const LOGGED_OUT: [&str; 8] = [
    "gh auth login",
    "not logged in",
    "authentication required",
    "bad credentials",
    "http 401",
    "requires authentication",
    "missing required scope",
    "insufficient_scopes",
];
/// What `gh`, `git` and the plane script say when the network is down, lowercased.
const OFFLINE: [&str; 11] = [
    "could not resolve host",
    "error connecting to",
    "dial tcp",
    "i/o timeout",
    "timed out",
    "network is unreachable",
    "no such host",
    "connection refused",
    "name resolution",
    "nodename nor servname",
    "unreachable (",
];

/// Why the board or `gh pr list` failed, from what the command printed on its standard error.
pub(super) fn trouble_of(error: &SourceError) -> SyncTrouble {
    let SourceError::Run(RunError::Failed { stderr, .. }) = error else {
        return SyncTrouble::BoardFailed;
    };
    let stderr = stderr.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| stderr.contains(word));
    if says(&LOGGED_OUT) {
        SyncTrouble::GhLoggedOut
    } else if says(&OFFLINE) {
        SyncTrouble::Offline
    } else {
        SyncTrouble::BoardFailed
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn failed(program: &str, stderr: &str) -> SourceError {
        SourceError::Run(RunError::Failed {
            program: PathBuf::from(program),
            stderr: stderr.to_owned(),
        })
    }

    #[test]
    fn gh_logged_out_or_without_scope_is_named() {
        for stderr in [
            "github-board: gh api graphql: To get started with GitHub CLI, please run:  gh auth login\nAlternatively, populate the GH_TOKEN environment variable with a GitHub API authentication token.",
            "You are not logged into any GitHub hosts. To log in, run: gh auth login",
            "github-board: gh api graphql: HTTP 401: Bad credentials (https://api.github.com/graphql)",
            "github-board: gh api graphql: your token has not been granted the required scopes to execute this query. The 'id' field requires one of the following scopes: ['read:project'], but your token has only been granted the: ['repo'] scopes. Please modify your token's scopes at: https://github.com/settings/tokens. (INSUFFICIENT_SCOPES)",
        ] {
            assert_eq!(
                trouble_of(&failed("github-board", stderr)),
                SyncTrouble::GhLoggedOut,
                "{stderr}"
            );
        }
    }

    #[test]
    fn a_network_down_is_offline() {
        for (program, stderr) in [
            (
                "github-board",
                "github-board: gh api graphql: error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com",
            ),
            (
                "gh",
                "Post \"https://api.github.com/graphql\": dial tcp: lookup api.github.com: no such host",
            ),
            (
                "git",
                "fatal: unable to access 'https://github.com/me/weathr.git/': Could not resolve host: github.com",
            ),
            (
                "plane-board",
                "plane-board: plane https://api.plane.so: unreachable (<urlopen error [Errno 8] nodename nor servname provided, or not known>)",
            ),
        ] {
            assert_eq!(
                trouble_of(&failed(program, stderr)),
                SyncTrouble::Offline,
                "{stderr}"
            );
        }
    }

    #[test]
    fn any_other_failure_is_a_failed_board() {
        assert_eq!(
            trouble_of(&failed(
                "plane-board",
                r#"plane-board: plane GET /workspaces/me/projects/: 500 {"error": "Internal Server Error"}"#
            )),
            SyncTrouble::BoardFailed
        );
        assert_eq!(
            trouble_of(&failed(
                "gh",
                "GraphQL: Could not resolve to a Repository with the name 'me/weathr'."
            )),
            SyncTrouble::BoardFailed
        );
        let parse = serde_json::from_str::<u32>("nope").map_err(SourceError::from);
        assert!(matches!(
            parse.map_err(|error| trouble_of(&error)),
            Err(SyncTrouble::BoardFailed)
        ));
    }
}
