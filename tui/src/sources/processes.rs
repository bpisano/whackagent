use rustix::{
    io::Errno,
    process::{Pid, test_kill_process},
};

/// Which processes still run. Faked in tests.
pub trait Processes: Send + Sync {
    /// Whether the process `pid` still runs.
    fn is_alive(&self, pid: u32) -> bool;
}

/// The machine's processes.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemProcesses;

impl Processes for SystemProcesses {
    fn is_alive(&self, pid: u32) -> bool {
        let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
            return false;
        };
        match test_kill_process(pid) {
            Ok(()) | Err(Errno::PERM) => true,
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_alive() {
        assert!(SystemProcesses.is_alive(std::process::id()));
    }

    #[test]
    fn pid_zero_is_no_process() {
        assert!(!SystemProcesses.is_alive(0));
    }
}
