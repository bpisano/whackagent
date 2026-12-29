/// Why a project's tasks may be out of date, worst first: the order is the one shown when
/// several apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncTrouble {
    /// Its `tasks.backend` is one whackagent doesn't support, `plane` among them.
    BackendUnsupported,
    /// No plugin folder holds the board scripts.
    PluginMissing,
    /// `gh` isn't logged in, or its token lacks the `project` scope.
    GhLoggedOut,
    /// The network can't be reached.
    Offline,
    /// The project's whackagent config can't be read.
    ConfigUnreadable,
    /// The task files can't be read.
    TasksUnreadable,
    /// The board or `gh` failed another way.
    BoardFailed,
}

impl SyncTrouble {
    /// The cause, as the user reads it.
    #[must_use]
    pub const fn cause(self) -> &'static str {
        match self {
            Self::BackendUnsupported => "backend non supporté",
            Self::PluginMissing => "scripts du plugin introuvables",
            Self::GhLoggedOut => "board injoignable : gh non connecté",
            Self::Offline => "hors ligne",
            Self::ConfigUnreadable => "config illisible",
            Self::TasksUnreadable => "tâches illisibles",
            Self::BoardFailed => "board en échec",
        }
    }

    /// The cause and what to do about it, as one line.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::BackendUnsupported => "backend non supporté · tasks.backend : files ou github",
            Self::PluginMissing => "scripts du plugin introuvables · réinstalle whackagent",
            Self::GhLoggedOut => "board injoignable : gh non connecté · r réessayer",
            Self::Offline => "hors ligne · r réessayer",
            Self::ConfigUnreadable => "config illisible · r réessayer",
            Self::TasksUnreadable => "tâches illisibles · r réessayer",
            Self::BoardFailed => "board en échec · r réessayer",
        }
    }

    /// Whether `r` may fix it: a missing plugin needs a reinstall first, an unsupported backend
    /// a config edit.
    #[must_use]
    pub const fn can_retry(self) -> bool {
        !matches!(self, Self::PluginMissing | Self::BackendUnsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_trouble_comes_first() {
        let mut troubles = [
            SyncTrouble::BoardFailed,
            SyncTrouble::TasksUnreadable,
            SyncTrouble::Offline,
            SyncTrouble::ConfigUnreadable,
            SyncTrouble::PluginMissing,
            SyncTrouble::GhLoggedOut,
            SyncTrouble::BackendUnsupported,
        ];
        troubles.sort();
        assert_eq!(troubles.first(), Some(&SyncTrouble::BackendUnsupported));
        assert_eq!(
            troubles
                .iter()
                .map(|trouble| trouble.text())
                .collect::<Vec<_>>(),
            vec![
                "backend non supporté · tasks.backend : files ou github",
                "scripts du plugin introuvables · réinstalle whackagent",
                "board injoignable : gh non connecté · r réessayer",
                "hors ligne · r réessayer",
                "config illisible · r réessayer",
                "tâches illisibles · r réessayer",
                "board en échec · r réessayer",
            ]
        );
    }

    #[test]
    fn each_retryable_text_starts_with_its_cause() {
        for trouble in [
            SyncTrouble::GhLoggedOut,
            SyncTrouble::Offline,
            SyncTrouble::ConfigUnreadable,
            SyncTrouble::TasksUnreadable,
            SyncTrouble::BoardFailed,
        ] {
            assert!(trouble.can_retry());
            assert_eq!(trouble.text(), format!("{} · r réessayer", trouble.cause()));
        }
        assert!(!SyncTrouble::PluginMissing.can_retry());
        assert!(!SyncTrouble::BackendUnsupported.can_retry());
    }
}
