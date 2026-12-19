use std::{path::Path, sync::Arc};

use super::{
    Checkouts, Listed, Runner, SourceError, TaskSource,
    board_script::{self, BoardScript},
};

/// Tasks of a GitHub Project board, through the plugin's `scripts/github-board`.
#[derive(Clone)]
pub struct GithubSource {
    script: BoardScript,
}

impl GithubSource {
    /// Lists through the `github-board` script of the plugin at `plugin_root`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>, plugin_root: &Path) -> Self {
        Self {
            script: BoardScript::new(runner, plugin_root, board_script::GITHUB),
        }
    }
}

impl TaskSource for GithubSource {
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        self.script.list(checkouts)
    }

    fn list_changed(&self, checkouts: &Checkouts) -> Result<Option<Vec<Listed>>, SourceError> {
        self.script.list_changed(checkouts)
    }
}
