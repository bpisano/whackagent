use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

/// Runs a program and hands back what it printed. Faked in tests: no real `gh` or `git`.
pub trait Runner: Send + Sync {
    /// Runs `program` with `args` in `cwd`, `input` on its standard input, its standard output
    /// once it exits. Without `input`, its standard input is empty.
    ///
    /// # Errors
    /// [`RunError`] when it can't start, exits with a failure, or prints no text.
    fn run_with_input(
        &self,
        program: &Path,
        args: &[&str],
        cwd: &Path,
        input: Option<&str>,
    ) -> Result<String, RunError>;

    /// Runs `program` with `args` in `cwd`, its standard output once it exits.
    ///
    /// # Errors
    /// [`RunError`] when it can't start, exits with a failure, or prints no text.
    fn run(&self, program: &Path, args: &[&str], cwd: &Path) -> Result<String, RunError> {
        self.run_with_input(program, args, cwd, None)
    }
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
    fn run_with_input(
        &self,
        program: &Path,
        args: &[&str],
        cwd: &Path,
        input: Option<&str>,
    ) -> Result<String, RunError> {
        let spawn_error = |source| RunError::Spawn {
            program: program.to_path_buf(),
            source,
        };
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(input.map_or_else(Stdio::null, |_| Stdio::piped()))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(spawn_error)?;
        let stdin = child.stdin.take();
        let output = thread::scope(|scope| {
            if let Some((mut stdin, input)) = stdin.zip(input) {
                // A program that exits before reading all of it fails on its own exit status.
                scope.spawn(move || stdin.write_all(input.as_bytes()).ok());
            }
            child.wait_with_output()
        })
        .map_err(spawn_error)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeds_its_input_to_the_program() -> anyhow::Result<()> {
        let output = SystemRunner.run_with_input(
            Path::new("cat"),
            &[],
            Path::new("/"),
            Some("10-add-collection\n"),
        )?;
        assert_eq!(output, "10-add-collection\n");
        Ok(())
    }
}
