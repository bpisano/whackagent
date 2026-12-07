use std::{
    collections::{BTreeMap, HashMap},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use super::{Session, SessionId, SessionStatus, SessionTree};

/// When a session was hidden, and the status it was last seen in since.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Hidden {
    at: SystemTime,
    seen: SessionStatus,
}

impl Hidden {
    /// Whether `tree` moved on since the hide: it now asks, is blocked or runs, it did not last
    /// time, and its conversation moved after the hide. A session hidden while it runs stays
    /// hidden for as long as that run lasts.
    fn comes_back(self, tree: &SessionTree) -> bool {
        let status = tree.status();
        status != SessionStatus::Idle && status != self.seen && tree.moved_after(self.at)
    }
}

/// The sessions the user hid from the agents panel, until they move on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HiddenSessions(BTreeMap<SessionId, Hidden>);

impl HiddenSessions {
    /// No session hidden.
    #[must_use]
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Hides `session` from `at`, its agents among `listed` included.
    pub fn hide<'a>(
        &mut self,
        session: &Session,
        listed: impl IntoIterator<Item = &'a Session>,
        at: SystemTime,
    ) {
        let listed: Vec<&Session> = listed.into_iter().collect();
        self.0.insert(
            session.id.clone(),
            Hidden {
                at,
                seen: SessionTree::of(session, listed.iter().copied()).status(),
            },
        );
    }

    /// Whether the session `id` is hidden.
    #[must_use]
    pub fn contains(&self, id: &SessionId) -> bool {
        self.0.contains_key(id)
    }

    /// Follows the sessions a sync `listed`: one that moved on since its hide comes back, the
    /// others keep their status seen. Once the sync is `complete`, those no longer listed are
    /// dropped. Whether anything changed.
    pub fn after_sync<'a>(
        &mut self,
        listed: impl IntoIterator<Item = &'a Session>,
        complete: bool,
    ) -> bool {
        let listed: Vec<&Session> = listed.into_iter().collect();
        let by_id: HashMap<&SessionId, &Session> = listed
            .iter()
            .map(|session| (&session.id, *session))
            .collect();
        let kept: BTreeMap<SessionId, Hidden> = self
            .0
            .iter()
            .filter_map(|(id, hidden)| {
                let Some(session) = by_id.get(id) else {
                    return (!complete).then_some((id.clone(), *hidden));
                };
                let tree = SessionTree::of(session, listed.iter().copied());
                (!hidden.comes_back(&tree)).then(|| {
                    (
                        id.clone(),
                        Hidden {
                            seen: tree.status(),
                            ..*hidden
                        },
                    )
                })
            })
            .collect();
        let changed = kept != self.0;
        self.0 = kept;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn hide_time() -> SystemTime {
        UNIX_EPOCH + Duration::from_hours(1)
    }

    fn session(status: SessionStatus, active_after_hide: bool) -> Session {
        let shift = Duration::from_mins(1);
        Session {
            status,
            last_active: Some(if active_after_hide {
                hide_time() + shift
            } else {
                hide_time() - shift
            }),
            ..Session::sample()
        }
    }

    fn hidden(status: SessionStatus) -> HiddenSessions {
        let mut hidden = HiddenSessions::default();
        let session = session(status, false);
        hidden.hide(&session, [&session], hide_time());
        hidden
    }

    fn id() -> SessionId {
        Session::sample().id
    }

    #[test]
    fn a_session_hidden_while_it_runs_stays_hidden_through_that_run() {
        let mut hidden = hidden(SessionStatus::Running);
        let changed = hidden.after_sync([&session(SessionStatus::Running, true)], true);
        assert!(!changed);
        assert!(hidden.contains(&id()));
    }

    #[test]
    fn a_question_after_the_hide_brings_it_back() {
        let mut hidden = hidden(SessionStatus::Running);
        assert!(hidden.after_sync([&session(SessionStatus::Question, true)], true));
        assert!(!hidden.contains(&id()));
    }

    #[test]
    fn a_question_from_one_of_its_agents_brings_it_back() {
        let mut hidden = hidden(SessionStatus::Running);
        let root = session(SessionStatus::Running, false);
        let agent = |status| Session {
            id: SessionId("agent-1".to_owned()),
            status,
            parent: Some(id()),
            last_active: None,
            ..Session::sample()
        };
        assert!(!hidden.after_sync([&root, &agent(SessionStatus::Running)], true));
        assert!(hidden.after_sync([&root, &agent(SessionStatus::Question)], true));
        assert!(!hidden.contains(&id()));
    }

    #[test]
    fn a_run_after_an_idle_turn_brings_it_back() {
        let mut hidden = hidden(SessionStatus::Running);
        assert!(hidden.after_sync([&session(SessionStatus::Idle, true)], true));
        assert!(hidden.contains(&id()));
        hidden.after_sync([&session(SessionStatus::Running, true)], true);
        assert!(!hidden.contains(&id()));
    }

    #[test]
    fn a_status_older_than_the_hide_keeps_it_hidden() {
        let mut hidden = hidden(SessionStatus::Idle);
        hidden.after_sync([&session(SessionStatus::Question, false)], true);
        assert!(hidden.contains(&id()));
    }

    #[test]
    fn a_session_no_longer_listed_is_dropped_once_the_sync_is_complete() {
        let mut hidden = hidden(SessionStatus::Idle);
        assert!(!hidden.after_sync([], false));
        assert!(hidden.contains(&id()));
        assert!(hidden.after_sync([], true));
        assert!(!hidden.contains(&id()));
    }

    #[test]
    fn reads_back_what_it_wrote() -> anyhow::Result<()> {
        let hidden = hidden(SessionStatus::Blocked);
        let text = serde_json::to_string(&hidden)?;
        assert_eq!(serde_json::from_str::<HiddenSessions>(&text)?, hidden);
        Ok(())
    }
}
