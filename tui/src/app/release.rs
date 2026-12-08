/// What happens to the whackagent release newer than this TUI: found, then installed step by
/// step until it fails or the TUI relaunches on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseMsg {
    /// It is out: its tag, `v1.1.0`.
    Found(String),
}
