use super::{SessionStatus, ThreadAction};

/// How much a thread of the inbox asks of the user, most first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadLevel {
    /// It waits on the user: a [`ThreadAction`].
    Attention,
    /// It works.
    Running,
    /// Nothing to do on it.
    Idle,
}

impl ThreadLevel {
    /// The level of a thread ranked `status` with its agents, waiting on the user for `action`.
    #[must_use]
    pub const fn waiting_on(action: Option<ThreadAction>, status: SessionStatus) -> Self {
        match (action, status) {
            (Some(_), _) => Self::Attention,
            (None, SessionStatus::Running) => Self::Running,
            (None, _) => Self::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_waiting_on_the_user_asks_for_attention() {
        for status in [SessionStatus::Idle, SessionStatus::Question] {
            assert_eq!(
                ThreadLevel::waiting_on(Some(ThreadAction::ToTest), status),
                ThreadLevel::Attention
            );
        }
    }

    #[test]
    fn otherwise_it_runs_or_rests() {
        assert_eq!(
            ThreadLevel::waiting_on(None, SessionStatus::Running),
            ThreadLevel::Running
        );
        assert_eq!(
            ThreadLevel::waiting_on(None, SessionStatus::Idle),
            ThreadLevel::Idle
        );
    }
}
