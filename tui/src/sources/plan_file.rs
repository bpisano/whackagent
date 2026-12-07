use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::domain::{Plan, PlanStep, TaskKey};

const PLAN_FOLDER: &str = ".git/whackagent";
const PLAN_PREFIX: &str = "plan-";
const PLAN_SUFFIX: &str = ".json";

/// A plan as `wa-plan` writes it.
#[derive(Debug, Deserialize)]
struct PlanFile {
    key: String,
    steps: Vec<PlanStep>,
    /// 1-based.
    current: Option<usize>,
}

impl PlanFile {
    /// Its task and plan, none when `current` points at no step or no step is listed.
    fn into_plan(self) -> Option<(TaskKey, Plan)> {
        let current = match self.current {
            Some(position) => Some(
                position
                    .checked_sub(1)
                    .filter(|&index| index < self.steps.len())?,
            ),
            None => None,
        };
        (!self.steps.is_empty()).then(|| {
            (
                TaskKey::from_stem(&self.key),
                Plan {
                    steps: self.steps,
                    current,
                },
            )
        })
    }
}

/// The folder `wa-plan` writes the plans of the repo whose main checkout is `root` in, shared by
/// its worktrees.
#[must_use]
pub fn plan_folder(root: &Path) -> PathBuf {
    root.join(PLAN_FOLDER)
}

/// Whether `path` names the folder `wa-plan` writes plans in.
#[must_use]
pub fn is_plan_folder(path: &Path) -> bool {
    path.ends_with(PLAN_FOLDER)
}

/// Whether `path` names a plan file: `plan-<key>.json`, not the temporary file it is written to.
#[must_use]
pub fn is_plan_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(PLAN_PREFIX) && name.ends_with(PLAN_SUFFIX))
}

/// The plan of each task of the repo whose main checkout is `root`. A file that can't be read or
/// parsed is skipped: its task's row shows no plan.
#[must_use]
pub fn read_plans(root: &Path) -> BTreeMap<TaskKey, Plan> {
    let Ok(entries) = fs::read_dir(plan_folder(root)) else {
        return BTreeMap::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_plan_file(path))
        .filter_map(|path| {
            let text = fs::read_to_string(path).ok()?;
            serde_json::from_str::<PlanFile>(&text).ok()?.into_plan()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TaskId;

    fn write(root: &Path, name: &str, text: &str) -> anyhow::Result<()> {
        fs::create_dir_all(plan_folder(root))?;
        fs::write(plan_folder(root).join(name), text)?;
        Ok(())
    }

    #[test]
    fn reads_a_board_plan_under_its_task_number() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        write(
            root.path(),
            "plan-68-show-plan.json",
            r#"{"key": "68-show-plan", "steps": [{"title": "Reader", "done": true},
            {"title": "Row", "done": false}], "current": 2, "updated": "2026-12-07T14:03:12+01:00"}"#,
        )?;
        let plans = read_plans(root.path());
        let plan = plans.get(&TaskKey::Number(TaskId(68)));
        assert_eq!(plan.and_then(|plan| plan.current), Some(1));
        assert_eq!(plan.map(|plan| plan.steps.len()), Some(2));
        Ok(())
    }

    #[test]
    fn reads_a_plan_all_done_under_its_slug() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        write(
            root.path(),
            "plan-add-login.json",
            r#"{"key": "add-login", "steps": [{"title": "Form", "done": true}], "current": null}"#,
        )?;
        let plans = read_plans(root.path());
        let plan = plans.get(&TaskKey::Slug("add-login".to_owned()));
        assert_eq!(plan.map(|plan| plan.current), Some(None));
        Ok(())
    }

    #[test]
    fn a_repo_without_plans_has_none() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        assert!(read_plans(root.path()).is_empty());
        Ok(())
    }

    #[test]
    fn a_broken_plan_or_one_pointing_nowhere_is_skipped() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        write(root.path(), "plan-12-a.json", "{not json")?;
        write(
            root.path(),
            "plan-13-b.json",
            r#"{"key": "13-b", "steps": [{"title": "Form", "done": false}], "current": 2}"#,
        )?;
        write(
            root.path(),
            "plan-14-c.json",
            r#"{"key": "14-c", "steps": [], "current": null}"#,
        )?;
        assert!(read_plans(root.path()).is_empty());
        Ok(())
    }

    #[test]
    fn only_plan_files_count() {
        assert!(is_plan_file(Path::new(
            "/repo/.git/whackagent/plan-12-a.json"
        )));
        assert!(!is_plan_file(Path::new(
            "/repo/.git/whackagent/plan-12-a.json.42.tmp"
        )));
        assert!(!is_plan_file(Path::new(
            "/repo/.git/whackagent/github-cache.json"
        )));
    }
}
