use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use super::{Task, TaskState};

/// The whackagent version a project was last set up or updated with, and the one installed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginVersions {
    /// `whackagent_version` of its config, none when the key is missing.
    pub stamp: Option<String>,
    /// The plugin version installed on this machine, none when it can't be read.
    pub installed: Option<String>,
}

/// A project behind the installed plugin: from its stamp, none when it has none, to the
/// installed version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateOffer<'a> {
    /// The version it is on.
    pub from: Option<&'a str>,
    /// The version installed.
    pub to: &'a str,
}

impl PluginVersions {
    /// The update to offer: the stamp is missing or older than the installed version, and no
    /// task among `tasks` runs or ran it, canceled ones aside.
    #[must_use]
    pub fn offer<'a>(&'a self, tasks: &[Task]) -> Option<UpdateOffer<'a>> {
        let to = self.installed.as_deref()?;
        let from = self.stamp.as_deref();
        if from.is_some_and(|from| !is_older(from, to)) {
            return None;
        }
        let title = update_title(to);
        let running = tasks
            .iter()
            .any(|task| task.title == title && task.state != TaskState::Canceled);
        (!running).then_some(UpdateOffer { from, to })
    }
}

/// The title `/wa-update` gives its task.
fn update_title(version: &str) -> String {
    format!("Update whackagent to {version}")
}

/// Whether `stamp` comes before `installed`: number by number, else as different strings.
fn is_older(stamp: &str, installed: &str) -> bool {
    match (numbers(stamp), numbers(installed)) {
        (Some(stamp), Some(installed)) => stamp.cmp(&installed) == Ordering::Less,
        _ => stamp != installed,
    }
}

/// `0.42.1` → `[0, 42, 1]`, none when a part is no number.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{TaskId, TaskKey};

    fn versions(stamp: Option<&str>, installed: &str) -> PluginVersions {
        PluginVersions {
            stamp: stamp.map(str::to_owned),
            installed: Some(installed.to_owned()),
        }
    }

    #[test]
    fn compares_versions_number_by_number() {
        assert!(is_older("0.9.0", "0.12.0"));
        assert!(is_older("0.41.0", "0.42.1"));
        assert!(!is_older("0.42.1", "0.42.1"));
        assert!(!is_older("0.43.0", "0.42.1"));
        assert!(is_older("dev", "0.42.1"));
    }

    #[test]
    fn offers_the_update_from_an_older_stamp() {
        let versions = versions(Some("0.41.0"), "0.42.1");
        assert_eq!(
            versions.offer(&[]),
            Some(UpdateOffer {
                from: Some("0.41.0"),
                to: "0.42.1"
            })
        );
    }

    #[test]
    fn offers_the_update_without_a_stamp() {
        let versions = versions(None, "0.42.1");
        assert_eq!(
            versions.offer(&[]),
            Some(UpdateOffer {
                from: None,
                to: "0.42.1"
            })
        );
    }

    #[test]
    fn offers_nothing_once_stamped_or_ahead() {
        assert_eq!(versions(Some("0.42.1"), "0.42.1").offer(&[]), None);
        assert_eq!(versions(Some("0.43.0"), "0.42.1").offer(&[]), None);
    }

    #[test]
    fn offers_nothing_without_an_installed_version() {
        assert_eq!(PluginVersions::default().offer(&[]), None);
    }

    #[test]
    fn its_task_replaces_it_unless_canceled() {
        let versions = versions(Some("0.41.0"), "0.42.1");
        let task = |state| {
            Task::new(
                TaskKey::Number(TaskId(41)),
                "Update whackagent to 0.42.1",
                state,
            )
        };
        assert_eq!(versions.offer(&[task(TaskState::Coding)]), None);
        assert_eq!(versions.offer(&[task(TaskState::Done)]), None);
        assert!(versions.offer(&[task(TaskState::Canceled)]).is_some());
    }
}
