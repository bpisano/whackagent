use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Where a project's task states live, as its `tasks.backend` config names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    /// One task file per task, nothing remote.
    #[default]
    Files,
    /// A GitHub Project board.
    Github,
    /// A Plane project.
    Plane,
}

impl Backend {
    /// Its name in the config: `files`, `github`, `plane`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Github => "github",
            Self::Plane => "plane",
        }
    }

    /// Whether a board script keeps its tasks, to change them through it.
    #[must_use]
    pub const fn has_board(self) -> bool {
        match self {
            Self::Files => false,
            Self::Github | Self::Plane => true,
        }
    }
}

/// A `tasks.backend` value whackagent doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown task backend {0:?}")]
pub struct UnknownBackend(pub String);

impl FromStr for Backend {
    type Err = UnknownBackend;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "files" => Ok(Self::Files),
            "github" => Ok(Self::Github),
            "plane" => Ok(Self::Plane),
            other => Err(UnknownBackend(other.to_owned())),
        }
    }
}
