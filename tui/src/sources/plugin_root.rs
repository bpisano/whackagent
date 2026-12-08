use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
};

use super::InstalledPlugin;

/// Names a plugin folder to use instead of the installed one.
const ROOT_VAR: &str = "WHACKAGENT_ROOT";
/// What a plugin folder holds.
const BOARD_SCRIPT: &str = "scripts/github-board";

/// Whether `folder` holds the plugin's board scripts.
pub(super) fn holds_scripts(folder: &Path) -> bool {
    folder.join(BOARD_SCRIPT).is_file()
}

/// Where each project finds the plugin's scripts: a fixed folder when there is one, else the
/// install Claude runs in that project. Installs move with each plugin update: asked again on
/// each use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRoots {
    fixed: Option<PathBuf>,
    claude_home: PathBuf,
}

impl PluginRoots {
    /// `fixed` for every project when given, else the installs listed in `claude_home`.
    #[must_use]
    pub const fn new(fixed: Option<PathBuf>, claude_home: PathBuf) -> Self {
        Self { fixed, claude_home }
    }

    /// `$WHACKAGENT_ROOT`, else the first parent of this binary holding the board scripts (a
    /// `cargo run` build), else the installs listed in `claude_home`.
    #[must_use]
    pub fn find(claude_home: PathBuf) -> Self {
        let exe = env::current_exe().and_then(|exe| exe.canonicalize()).ok();
        Self::new(fixed(env::var_os(ROOT_VAR), exe.as_deref()), claude_home)
    }

    /// The whackagent installs, read now, with the version of the fixed folder as the bundled
    /// one.
    #[must_use]
    pub fn installed(&self) -> InstalledPlugin {
        InstalledPlugin::read(&self.claude_home, self.fixed.as_deref())
    }

    /// The plugin folder of the project at `root` among `installed`, none when no folder holds
    /// the scripts.
    #[must_use]
    pub fn root_in(&self, installed: &InstalledPlugin, root: &Path) -> Option<PathBuf> {
        self.fixed
            .clone()
            .or_else(|| installed.root_for(root).map(Path::to_path_buf))
    }

    /// The plugin folder of the project at `root`, the installs read now.
    #[must_use]
    pub fn root_for(&self, root: &Path) -> Option<PathBuf> {
        self.root_in(&self.installed(), root)
    }
}

/// The folder named by `var`, else the first parent of `exe` holding the board scripts.
fn fixed(var: Option<OsString>, exe: Option<&Path>) -> Option<PathBuf> {
    var.map(PathBuf::from).or_else(|| {
        exe?.ancestors()
            .find(|folder| holds_scripts(folder))
            .map(Path::to_path_buf)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::sources::testing::plugin_folder;

    /// A Claude home whose user install is at `path`.
    fn claude_home(path: &Path) -> anyhow::Result<tempfile::TempDir> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("plugins"))?;
        fs::write(
            home.path().join("plugins/installed_plugins.json"),
            format!(
                r#"{{"plugins": {{"whackagent@whackagent": [{{ "installPath": "{}", "version": "1.0.0" }}]}}}}"#,
                path.display()
            ),
        )?;
        Ok(home)
    }

    #[test]
    fn the_variable_wins_over_the_binary_folder() -> anyhow::Result<()> {
        let built = plugin_folder()?;
        let exe = built.path().join("tui/target/release/whackagent");
        assert_eq!(
            fixed(Some(OsString::from("/env/plugin")), Some(&exe)),
            Some(PathBuf::from("/env/plugin"))
        );
        Ok(())
    }

    #[test]
    fn a_binary_built_in_the_plugin_finds_it() -> anyhow::Result<()> {
        let built = plugin_folder()?;
        let exe = built.path().join("tui/target/release/whackagent");
        assert_eq!(fixed(None, Some(&exe)), Some(built.path().to_path_buf()));
        assert_eq!(
            fixed(None, Some(Path::new("/usr/local/bin/whackagent"))),
            None
        );
        Ok(())
    }

    #[test]
    fn a_fixed_folder_wins_over_the_install() -> anyhow::Result<()> {
        let (built, installed) = (plugin_folder()?, plugin_folder()?);
        let home = claude_home(installed.path())?;
        let fixed = PluginRoots::new(Some(built.path().to_path_buf()), home.path().to_path_buf());
        assert_eq!(
            fixed.root_for(Path::new("/repo")),
            Some(built.path().to_path_buf())
        );
        let installs = PluginRoots::new(None, home.path().to_path_buf());
        assert_eq!(
            installs.root_for(Path::new("/repo")),
            Some(installed.path().to_path_buf())
        );
        Ok(())
    }
}
