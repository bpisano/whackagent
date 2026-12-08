use std::{
    fmt,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::sources::{REPO_URL, RunError, Runner};

/// Where each install writes what its commands printed.
const LOG: &str = ".cache/whackagent/update.log";
/// The plugin's marketplace and the plugin in it, as `claude plugin` names them.
const MARKETPLACE: &str = "whackagent";
const PLUGIN: &str = "whackagent@whackagent";
/// The crate `cargo install` builds from the repo.
const CRATE: &str = "whackagent";

/// The steps of an install, in order.
const STEPS: [InstallStep; 3] = [
    InstallStep::Marketplace,
    InstallStep::Plugin,
    InstallStep::Binary,
];
/// How many steps an install takes.
pub const INSTALL_STEPS: usize = STEPS.len();

/// One command of an install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    /// `claude plugin marketplace update`: the marketplace learns the release.
    Marketplace,
    /// `claude plugin update`: the plugin moves to it.
    Plugin,
    /// `cargo install`: the TUI is built at its tag.
    Binary,
}

impl InstallStep {
    /// The program it runs and its arguments, installing the release tagged `tag`.
    fn command(self, tag: &str) -> (&'static str, Vec<&str>) {
        match self {
            Self::Marketplace => (
                "claude",
                vec!["plugin", "marketplace", "update", MARKETPLACE],
            ),
            Self::Plugin => ("claude", vec!["plugin", "update", PLUGIN]),
            Self::Binary => (
                "cargo",
                vec!["install", "--git", REPO_URL, "--tag", tag, CRATE, "--force"],
            ),
        }
    }
}

impl fmt::Display for InstallStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Marketplace => "marketplace update",
            Self::Plugin => "plugin update",
            Self::Binary => "cargo install",
        })
    }
}

/// An install stopped at a step; what it printed is in the log.
#[derive(Debug, thiserror::Error)]
#[error("mise à jour échouée : {step}")]
pub struct InstallError {
    /// The step that failed.
    pub step: InstallStep,
    /// How its command failed.
    #[source]
    pub source: RunError,
}

/// Installs a whackagent release: the plugin through `claude`, the TUI through `cargo`.
#[derive(Clone)]
pub struct ReleaseInstaller {
    runner: Arc<dyn Runner>,
    home: PathBuf,
    log: PathBuf,
}

impl ReleaseInstaller {
    /// Runs through `runner` in `home`, the user's home folder, logging to its cache folder.
    #[must_use]
    pub fn in_home(runner: Arc<dyn Runner>, home: &Path) -> Self {
        Self {
            runner,
            home: home.to_path_buf(),
            log: home.join(LOG),
        }
    }

    /// Installs the release tagged `tag`, calling `started` with each step's number, from 1,
    /// before it runs. The log holds what each command printed, from this install only.
    ///
    /// # Errors
    /// [`InstallError`] naming the first step that failed; the later ones don't run.
    pub fn install(&self, tag: &str, mut started: impl FnMut(usize)) -> Result<(), InstallError> {
        let mut log = self.open_log();
        for (index, step) in STEPS.into_iter().enumerate() {
            started(index + 1);
            let (program, args) = step.command(tag);
            let ran = self.runner.run(Path::new(program), &args, &self.home);
            if let Some(log) = &mut log {
                let printed = ran.as_ref().map_or_else(ToString::to_string, Clone::clone);
                // A log that can't be written costs the user the details, never the install.
                writeln!(log, "$ {program} {}\n{printed}", args.join(" ")).ok();
            }
            ran.map_err(|source| InstallError { step, source })?;
        }
        Ok(())
    }

    /// The log, emptied; none when it can't be written: the install runs without it.
    fn open_log(&self) -> Option<File> {
        if let Some(folder) = self.log.parent() {
            fs::create_dir_all(folder).ok()?;
        }
        File::create(&self.log).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::FakeRunner;

    fn installer(runner: &Arc<FakeRunner>, home: &Path) -> ReleaseInstaller {
        ReleaseInstaller::in_home(Arc::clone(runner) as Arc<dyn Runner>, home)
    }

    #[test]
    fn runs_the_three_steps_in_order() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::answering("done\n"));
        let mut steps = Vec::new();
        installer(&runner, home.path()).install("v1.1.0", |step| steps.push(step))?;
        assert_eq!(steps, [1, 2, 3]);
        let at = home.path().display();
        assert_eq!(
            runner.calls(),
            [
                format!("claude plugin marketplace update whackagent @ {at}"),
                format!("claude plugin update whackagent@whackagent @ {at}"),
                format!("cargo install --git {REPO_URL} --tag v1.1.0 whackagent --force @ {at}"),
            ]
        );
        let log = fs::read_to_string(home.path().join(LOG))?;
        assert!(log.starts_with("$ claude plugin marketplace update whackagent\ndone\n"));
        Ok(())
    }

    #[test]
    fn stops_at_the_failed_step_and_logs_why() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::with(|command| {
            if command.starts_with("cargo") {
                Err(RunError::Failed {
                    program: PathBuf::from("cargo"),
                    stderr: "could not resolve host".to_owned(),
                })
            } else {
                Ok(String::new())
            }
        }));
        let mut steps = Vec::new();
        let error = installer(&runner, home.path())
            .install("v1.1.0", |step| steps.push(step))
            .err()
            .ok_or_else(|| anyhow::anyhow!("the install went through"))?;
        assert_eq!(error.step, InstallStep::Binary);
        assert_eq!(error.to_string(), "mise à jour échouée : cargo install");
        assert_eq!(steps, [1, 2, 3]);
        let log = fs::read_to_string(home.path().join(LOG))?;
        assert!(log.contains("could not resolve host"));
        Ok(())
    }

    #[test]
    fn a_failed_step_skips_the_next_ones() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let runner = Arc::new(FakeRunner::failing(|| RunError::Failed {
            program: PathBuf::from("claude"),
            stderr: "marketplace not found".to_owned(),
        }));
        let error = installer(&runner, home.path())
            .install("v1.1.0", |_| {})
            .err()
            .ok_or_else(|| anyhow::anyhow!("the install went through"))?;
        assert_eq!(
            error.to_string(),
            "mise à jour échouée : marketplace update"
        );
        assert_eq!(runner.calls().len(), 1);
        Ok(())
    }
}
