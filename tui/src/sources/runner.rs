use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Runs a program and hands back what it printed. Faked in tests: no real `gh` or `git`.
pub trait Runner: Send + Sync {
    /// Runs `program` with `args` in `cwd`, its standard output once it exits.
    ///
    /// # Errors
    /// [`RunError`] when it can't start, exits with a failure, or prints no text.
    fn run(&self, program: &Path, args: &[&str], cwd: &Path) -> Result<String, RunError>;
}

/// A program that gave no output.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// It could not start: missing, not executable.
    #[error("starting {}", .program.display())]
    Spawn {
        /// What was run.
        program: PathBuf,
        /// Why it didn't start.
        source: io::Error,
    },
    /// It exited with a failure.
    #[error("{} failed: {stderr}", .program.display())]
    Failed {
        /// What was run.
        program: PathBuf,
        /// What it said on its standard error.
        stderr: String,
    },
    /// It printed something that isn't text.
    #[error("{} printed no text", .program.display())]
    NotText {
        /// What was run.
        program: PathBuf,
    },
}

/// Runs real processes.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &Path, args: &[&str], cwd: &Path) -> Result<String, RunError> {
        let output = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .output()
            .map_err(|source| RunError::Spawn {
                program: program.to_path_buf(),
                source,
            })?;
        if !output.status.success() {
            return Err(RunError::Failed {
                program: program.to_path_buf(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            });
        }
        String::from_utf8(output.stdout).map_err(|_| RunError::NotText {
            program: program.to_path_buf(),
        })
    }
}
