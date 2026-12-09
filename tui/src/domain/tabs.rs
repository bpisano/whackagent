use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

/// The project tabs as the user left them: their order, the open one and the hues picked, by
/// project root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tabs {
    /// Project roots, left to right. Projects not listed go after, in the sync's order.
    pub order: Vec<PathBuf>,
    /// Root of the open project.
    pub open: Option<PathBuf>,
    /// Name of the hue the user picked, by project root. Projects not listed take the hue of
    /// their name.
    #[serde(default)]
    pub hues: BTreeMap<PathBuf, String>,
}
