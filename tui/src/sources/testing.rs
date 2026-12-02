//! Fakes for the sources' collaborators.

use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use super::{Processes, RunError, Runner};

type Answer = Box<dyn Fn(&str) -> Result<String, RunError> + Send + Sync>;

/// A runner that answers from a closure and records each call as `program args @ cwd`.
pub struct FakeRunner {
    answer: Answer,
    calls: Mutex<Vec<String>>,
}

impl FakeRunner {
    /// Answers each call with what `answer` returns for `program args`.
    pub fn with(answer: impl Fn(&str) -> Result<String, RunError> + Send + Sync + 'static) -> Self {
        Self {
            answer: Box::new(answer),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Prints `output` for every call.
    pub fn answering(output: &str) -> Self {
        let output = output.to_owned();
        Self::with(move |_| Ok(output.clone()))
    }

    /// Fails every call with `error`.
    pub fn failing(error: impl Fn() -> RunError + Send + Sync + 'static) -> Self {
        Self::with(move |_| Err(error()))
    }

    /// Calls so far, oldest first.
    pub fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Runner for FakeRunner {
    fn run(&self, program: &Path, args: &[&str], cwd: &Path) -> Result<String, RunError> {
        let command = format!("{} {}", program.display(), args.join(" "));
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{command} @ {}", cwd.display()));
        (self.answer)(&command)
    }
}

/// Every process is alive.
pub struct AllAlive;

impl Processes for AllAlive {
    fn is_alive(&self, _pid: u32) -> bool {
        true
    }
}
