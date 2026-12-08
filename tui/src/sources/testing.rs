//! Fakes for the sources' collaborators.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, PoisonError},
};

use tempfile::TempDir;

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
    fn run_with_input(
        &self,
        program: &Path,
        args: &[&str],
        cwd: &Path,
        _input: Option<&str>,
    ) -> Result<String, RunError> {
        let command = format!("{} {}", program.display(), args.join(" "));
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{command} @ {}", cwd.display()));
        (self.answer)(&command)
    }
}

/// A plugin folder holding the board scripts, in a temporary folder.
pub fn plugin_folder() -> anyhow::Result<TempDir> {
    let folder = tempfile::tempdir()?;
    fs::create_dir_all(folder.path().join("scripts"))?;
    fs::write(folder.path().join("scripts/github-board"), "")?;
    Ok(folder)
}

/// Every process is alive.
pub struct AllAlive;

impl Processes for AllAlive {
    fn is_alive(&self, _pid: u32) -> bool {
        true
    }
}

/// A throwaway git repo on `main`, with one empty commit.
pub struct GitRepo {
    path: PathBuf,
    _dir: TempDir,
}

impl GitRepo {
    /// A new repo in a temporary folder.
    pub fn new() -> anyhow::Result<Self> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().canonicalize()?;
        git(&path, &["init", "-q", "-b", "main"])?;
        git(&path, &["commit", "-q", "--allow-empty", "-m", "init"])?;
        Ok(Self { path, _dir: dir })
    }

    /// Its folder.
    pub fn path(&self) -> PathBuf {
        self.path.clone()
    }

    /// Runs `git args` in it.
    pub fn git(&self, args: &[&str]) -> anyhow::Result<String> {
        git(&self.path, args)
    }

    /// Writes `text` to `file` and commits it.
    pub fn commit(&self, file: &str, text: &str) -> anyhow::Result<()> {
        commit(&self.path, file, text, None)
    }

    /// Writes `text` to `file` and commits it, dated `seconds` after the epoch.
    pub fn commit_at(&self, file: &str, text: &str, seconds: u64) -> anyhow::Result<()> {
        commit(&self.path, file, text, Some(seconds))
    }
}

/// Runs `git args` in `cwd`, blind to the user's git config.
pub fn git(cwd: &Path, args: &[&str]) -> anyhow::Result<String> {
    git_dated(cwd, args, None)
}

/// Writes `text` to `file` in the checkout `cwd` and commits it, dated `seconds` after the
/// epoch when given.
pub fn commit(cwd: &Path, file: &str, text: &str, seconds: Option<u64>) -> anyhow::Result<()> {
    let path = cwd.join(file);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(&path, text)?;
    git(cwd, &["add", file])?;
    git_dated(cwd, &["commit", "-q", "-m", file], seconds)?;
    Ok(())
}

fn git_dated(cwd: &Path, args: &[&str], seconds: Option<u64>) -> anyhow::Result<String> {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com");
    if let Some(seconds) = seconds {
        let date = format!("@{seconds} +0000");
        command
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
    }
    let output = command.output()?;
    anyhow::ensure!(
        output.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}
