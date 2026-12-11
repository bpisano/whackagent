use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, NaiveDate};

use super::{Session, ThreadLevel};

/// How long a thread quiet or ended still shows under `Récents`.
pub const RECENTS_KEPT: Duration = Duration::from_hours(7 * 24);

/// Where the thread of a session shows in the inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadPlace {
    /// In the inbox: it waits on the user, works, or moved today.
    Inbox,
    /// Under `Récents`, on the day it last moved.
    Recents(NaiveDate),
}

impl ThreadPlace {
    /// Where `session`, at `level`, shows on `today`. Archived, or at rest since before today,
    /// it goes under `Récents`: a thread still waiting on the user or working stays, whatever
    /// the day. One whose last move can't be told moved today.
    #[must_use]
    pub fn of(session: &Session, level: ThreadLevel, archived: bool, today: NaiveDate) -> Self {
        let day = session.last_active.map_or(today, day_of);
        if !archived && (level != ThreadLevel::Idle || day >= today) {
            Self::Inbox
        } else {
            Self::Recents(day)
        }
    }
}

/// The local calendar day `at` falls on.
#[must_use]
pub fn day_of(at: SystemTime) -> NaiveDate {
    DateTime::<Local>::from(at).date_naive()
}

/// The local calendar day it is now.
#[must_use]
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// A fixed day and times around it, so tests don't hang on the clock.
#[cfg(test)]
pub mod testing {
    use std::time::{Duration, SystemTime};

    use chrono::{Days, Local, NaiveDate, NaiveTime, TimeZone};

    /// The day tests take for today.
    #[must_use]
    pub fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 9).unwrap_or_default()
    }

    /// Noon, `days_ago` before [`today`], local time.
    #[must_use]
    pub fn noon(days_ago: u64) -> Option<SystemTime> {
        let day = today() - Days::new(days_ago);
        Local
            .from_local_datetime(&day.and_time(NaiveTime::MIN))
            .earliest()
            .map(|midnight| SystemTime::from(midnight) + Duration::from_hours(12))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{noon, today};
    use super::*;

    /// A session last active at noon `days_ago`.
    fn active(days_ago: u64) -> Session {
        Session {
            last_active: noon(days_ago),
            ..Session::sample()
        }
    }

    fn place(days_ago: u64, level: ThreadLevel, archived: bool) -> ThreadPlace {
        ThreadPlace::of(&active(days_ago), level, archived, today())
    }

    #[test]
    fn a_thread_finished_today_is_in_the_inbox() {
        assert_eq!(place(0, ThreadLevel::Idle, false), ThreadPlace::Inbox);
    }

    #[test]
    fn a_thread_finished_yesterday_is_under_recents() {
        assert_eq!(
            place(1, ThreadLevel::Idle, false),
            ThreadPlace::Recents(today() - chrono::Days::new(1))
        );
    }

    #[test]
    fn a_thread_from_yesterday_still_waiting_or_working_stays_in_the_inbox() {
        assert_eq!(place(1, ThreadLevel::Attention, false), ThreadPlace::Inbox);
        assert_eq!(place(3, ThreadLevel::Running, false), ThreadPlace::Inbox);
    }

    #[test]
    fn an_archived_thread_is_under_recents_on_its_day() {
        assert_eq!(
            place(0, ThreadLevel::Running, true),
            ThreadPlace::Recents(today())
        );
    }

    #[test]
    fn a_thread_never_seen_moving_is_of_today() {
        let session = Session::sample();
        assert_eq!(
            ThreadPlace::of(&session, ThreadLevel::Idle, false, today()),
            ThreadPlace::Inbox
        );
    }
}
