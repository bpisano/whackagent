use serde::{Deserialize, Serialize};

use super::{Task, TaskState, version::is_older};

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
    /// The installed version when the stamp is missing or older than it, none when up to date or
    /// nothing is installed.
    #[must_use]
    pub fn behind(&self) -> Option<&str> {
        let installed = self.installed.as_deref()?;
        self.stamp
            .as_deref()
            .is_none_or(|stamp| is_older(stamp, installed))
            .then_some(installed)
    }

    /// The update to offer: the stamp is missing or older than the installed version, and no
    /// task among `tasks` runs or ran it, canceled ones aside.
    #[must_use]
    pub fn offer<'a>(&'a self, tasks: &[Task]) -> Option<UpdateOffer<'a>> {
        let to = self.behind()?;
        let from = self.stamp.as_deref();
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
    fn is_behind_only_an_older_stamp_or_none() {
        assert_eq!(versions(Some("1.1.0"), "1.2.0").behind(), Some("1.2.0"));
        assert_eq!(versions(None, "1.2.0").behind(), Some("1.2.0"));
        assert_eq!(versions(Some("1.2.0"), "1.2.0").behind(), None);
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
