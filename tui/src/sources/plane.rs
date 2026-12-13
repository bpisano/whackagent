use std::{path::Path, sync::Arc};

use super::{
    Checkouts, Listed, Runner, SourceError, TaskSource,
    board_script::{self, BoardScript},
};

/// Tasks of a Plane project, through the plugin's `scripts/plane-board`.
#[derive(Clone)]
pub struct PlaneSource {
    script: BoardScript,
}

impl PlaneSource {
    /// Lists through the `plane-board` script of the plugin at `plugin_root`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>, plugin_root: &Path) -> Self {
        Self {
            script: BoardScript::new(runner, plugin_root, board_script::PLANE),
        }
    }
}

impl TaskSource for PlaneSource {
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        self.script.list(checkouts)
    }

    fn list_changed(&self, checkouts: &Checkouts) -> Result<Option<Vec<Listed>>, SourceError> {
        self.script.list_changed(checkouts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{TaskId, TaskKey, TaskState},
        sources::testing::FakeRunner,
    };

    #[test]
    fn lists_its_tasks_like_github() -> anyhow::Result<()> {
        let list = r#"[{"number": 3, "key": "WEB-3", "title": "Add Apple login", "state": "todo", "size": "S", "sprint": "Login"}]"#;
        let source = PlaneSource::new(Arc::new(FakeRunner::answering(list)), Path::new("/plugin"));
        let listed = source.list(&Checkouts::sample())?;
        let tasks: Vec<_> = listed
            .iter()
            .map(|listed| (&listed.task.key, listed.task.state))
            .collect();
        assert_eq!(tasks, vec![(&TaskKey::Number(TaskId(3)), TaskState::Todo)]);
        Ok(())
    }
}
