use std::time::{Duration, Instant};

use super::local_files::LocalChange;

/// Least time between two reads of the sessions: a session at work writes without pause.
const SESSIONS_GAP: Duration = Duration::from_secs(1);

/// What a round reads of the sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SessionsRead {
    /// Every project is discovered and read again, sessions first.
    Everything,
    /// The sessions, their links and the projects they are new in.
    Sessions,
}

/// Which local sources the next round reads, as the changes seen since the last one ask.
#[derive(Debug)]
pub(super) struct LocalReads {
    everything: bool,
    journal: bool,
    /// Whether a session file, a transcript or the links changed since the last read.
    sessions_moved: bool,
    sessions_at: Option<Instant>,
}

impl LocalReads {
    /// Nothing read yet: the first round reads everything.
    pub(super) const fn new() -> Self {
        Self {
            everything: true,
            journal: true,
            sessions_moved: false,
            sessions_at: None,
        }
    }

    /// Takes a change the watcher saw.
    pub(super) const fn note(&mut self, change: LocalChange) {
        match change {
            LocalChange::Journal => self.journal = true,
            LocalChange::Sessions => self.sessions_moved = true,
            LocalChange::Installs => self.everything = true,
        }
    }

    /// Asks to read everything again.
    pub(super) const fn ask_everything(&mut self) {
        self.everything = true;
        self.journal = true;
    }

    /// Whether the journal is to be read, asked once.
    pub(super) fn take_journal(&mut self) -> bool {
        std::mem::take(&mut self.journal)
    }

    /// What to read of the sessions now, none before it is due. `sweep` is the longest they go
    /// unread: a killed process writes no file.
    pub(super) fn take_sessions(&mut self, sweep: Duration) -> Option<SessionsRead> {
        let read = if std::mem::take(&mut self.everything) {
            SessionsRead::Everything
        } else if self.sessions_due(sweep) <= Instant::now() {
            SessionsRead::Sessions
        } else {
            return None;
        };
        self.sessions_moved = false;
        self.sessions_at = Some(Instant::now());
        Some(read)
    }

    /// When the sessions are read again without being asked for everything.
    pub(super) fn sessions_due(&self, sweep: Duration) -> Instant {
        let wait = if self.sessions_moved {
            SESSIONS_GAP
        } else {
            sweep
        };
        self.sessions_at.map_or_else(Instant::now, |at| at + wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWEEP: Duration = Duration::from_secs(600);

    #[test]
    fn a_session_writing_without_pause_is_read_once_per_gap() {
        let mut reads = LocalReads::new();
        assert_eq!(reads.take_sessions(SWEEP), Some(SessionsRead::Everything));
        reads.note(LocalChange::Sessions);
        assert_eq!(reads.take_sessions(SWEEP), None);
        assert!(reads.sessions_due(SWEEP) <= Instant::now() + SESSIONS_GAP);
    }

    #[test]
    fn a_journal_line_is_read_at_the_next_round() {
        let mut reads = LocalReads::new();
        assert!(reads.take_journal());
        assert!(!reads.take_journal());
        reads.note(LocalChange::Journal);
        assert!(reads.take_journal());
    }

    #[test]
    fn quiet_sessions_are_read_at_the_sweep() {
        let mut reads = LocalReads::new();
        reads.take_sessions(Duration::ZERO);
        assert_eq!(
            reads.take_sessions(Duration::ZERO),
            Some(SessionsRead::Sessions)
        );
    }
}
