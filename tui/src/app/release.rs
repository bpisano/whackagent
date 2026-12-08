/// What happens to the whackagent release newer than this TUI: found, then installed step by
/// step until it fails or the TUI relaunches on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseMsg {
    /// It is out: its tag, `v1.1.0`.
    Found(String),
    /// Install it in the background, then relaunch on it.
    Install,
    /// The install runs this step, counted from 1.
    Step(usize),
    /// The install stopped: why, in the user's words.
    Failed(String),
    /// The install went through: relaunch on it.
    Installed,
}
