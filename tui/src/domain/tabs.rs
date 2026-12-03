use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The project tabs as the user left them: their order and the open one, by project root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tabs {
    /// Project roots, left to right. Projects not listed go after, in the sync's order.
    pub order: Vec<PathBuf>,
    /// Root of the open project.
    pub open: Option<PathBuf>,
}
