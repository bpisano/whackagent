use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// The project tabs as the user left them: the projects they added, in order, the open one and the hues picked, by
/// project root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tabs {
    /// Roots of the projects, left to right.
    pub order: Vec<PathBuf>,
    /// Root of the open project.
    pub open: Option<PathBuf>,
    /// Name of the hue the user picked, by project root. Projects not listed take the hue of
    /// their name.
    #[serde(default)]
    pub hues: BTreeMap<PathBuf, String>,
    /// Whether the user chose these projects. False in a file of an older build, which listed
    /// every project a Claude session ran in.
    #[serde(default)]
    pub chosen: bool,
}

impl Tabs {
    /// These tabs as chosen ones: those of an older build keep the projects `is_configured`
    /// only.
    #[must_use]
    pub fn into_chosen(mut self, is_configured: impl Fn(&Path) -> bool) -> Self {
        if !self.chosen {
            self.order.retain(|root| is_configured(root));
            self.chosen = true;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(chosen: bool) -> Tabs {
        Tabs {
            order: vec!["/dev/weathr".into(), "/dev/prototype".into()],
            chosen,
            ..Tabs::default()
        }
    }

    #[test]
    fn the_tabs_of_an_older_build_keep_the_configured_projects() {
        let kept = tabs(false).into_chosen(|root| root == Path::new("/dev/weathr"));
        assert_eq!(kept.order, [PathBuf::from("/dev/weathr")]);
        assert!(kept.chosen);
    }

    #[test]
    fn a_chosen_project_stays_without_a_config() {
        assert_eq!(tabs(true).into_chosen(|_| false), tabs(true));
    }
}
