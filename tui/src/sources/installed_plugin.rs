use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use super::plugin_root::holds_scripts;

/// Claude Code's list of installed plugins, inside its home.
const INSTALLED: &str = "plugins/installed_plugins.json";
/// What the whackagent entries of that list start with: `whackagent@<marketplace>`.
const PLUGIN: &str = "whackagent@";
/// The plugin's own manifest, inside its folder.
const MANIFEST: &str = ".claude-plugin/plugin.json";

/// The whackagent versions installed on this machine: per project, for the whole user, and the
/// one the TUI ships with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledPlugin {
    installs: Vec<Install>,
    bundled: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Install {
    version: String,
    #[serde(default, rename = "projectPath")]
    project: Option<PathBuf>,
    #[serde(default, rename = "installPath")]
    path: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Installed {
    plugins: HashMap<String, Vec<Install>>,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
}

impl InstalledPlugin {
    /// What `claude_home` lists, and the manifest of the plugin at `plugin_root`. A file that
    /// can't be read or parsed counts as no install.
    #[must_use]
    pub fn read(claude_home: &Path, plugin_root: Option<&Path>) -> Self {
        let installs = fs::read_to_string(claude_home.join(INSTALLED))
            .ok()
            .and_then(|text| Self::installs(&text))
            .unwrap_or_default();
        let bundled = plugin_root
            .and_then(|root| fs::read_to_string(root.join(MANIFEST)).ok())
            .and_then(|text| serde_json::from_str::<Manifest>(&text).ok())
            .map(|manifest| manifest.version);
        Self { installs, bundled }
    }

    /// The whackagent installs `text` lists.
    fn installs(text: &str) -> Option<Vec<Install>> {
        let installed: Installed = serde_json::from_str(text).ok()?;
        Some(
            installed
                .plugins
                .into_iter()
                .filter(|(name, _)| name.starts_with(PLUGIN))
                .flat_map(|(_, installs)| installs)
                .collect(),
        )
    }

    /// The version Claude runs in the project at `root`: its own install, else the user's, else
    /// the bundled one.
    #[must_use]
    pub fn version_for(&self, root: &Path) -> Option<&str> {
        self.install_for(root, |_| true)
            .map(|install| install.version.as_str())
            .or(self.bundled.as_deref())
    }

    /// The plugin folder Claude runs in the project at `root`: its own install, else the user's,
    /// only one holding the board scripts.
    #[must_use]
    pub fn root_for(&self, root: &Path) -> Option<&Path> {
        self.install_for(root, |install| {
            install.path.as_deref().is_some_and(holds_scripts)
        })
        .and_then(|install| install.path.as_deref())
    }

    /// The install of the project at `root` that `keep` accepts, else the user's.
    fn install_for(&self, root: &Path, keep: impl Fn(&Install) -> bool) -> Option<&Install> {
        let mut kept = self.installs.iter().filter(|install| keep(install));
        kept.clone()
            .find(|install| install.project.as_deref() == Some(root))
            .or_else(|| kept.find(|install| install.project.is_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::testing::plugin_folder;

    const INSTALLED_TEXT: &str = r#"{
  "version": 2,
  "plugins": {
    "other@market": [{ "scope": "user", "version": "9.9.9" }],
    "whackagent@whackagent": [
      { "scope": "project", "projectPath": "/Users/me/Dev/weathr", "version": "0.41.0" },
      { "scope": "user", "installPath": "/x", "version": "0.42.1" }
    ]
  }
}"#;

    fn installed() -> anyhow::Result<(tempfile::TempDir, InstalledPlugin)> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("plugins"))?;
        fs::write(home.path().join(INSTALLED), INSTALLED_TEXT)?;
        let plugin = InstalledPlugin::read(home.path(), None);
        Ok((home, plugin))
    }

    #[test]
    fn a_project_install_wins_over_the_user_one() -> anyhow::Result<()> {
        let (_home, plugin) = installed()?;
        assert_eq!(
            plugin.version_for(Path::new("/Users/me/Dev/weathr")),
            Some("0.41.0")
        );
        assert_eq!(
            plugin.version_for(Path::new("/Users/me/Dev/other")),
            Some("0.42.1")
        );
        Ok(())
    }

    #[test]
    fn without_install_the_bundled_manifest_says() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let plugin_root = tempfile::tempdir()?;
        fs::create_dir_all(plugin_root.path().join(".claude-plugin"))?;
        fs::write(
            plugin_root.path().join(MANIFEST),
            r#"{ "name": "whackagent", "version": "0.42.1" }"#,
        )?;
        let plugin = InstalledPlugin::read(home.path(), Some(plugin_root.path()));
        assert_eq!(plugin.version_for(Path::new("/repo")), Some("0.42.1"));
        Ok(())
    }

    /// `installed_plugins.json` in a new Claude home: weathr's install at `project`, the user's
    /// at `user`.
    fn installed_at(
        project: &Path,
        user: &Path,
    ) -> anyhow::Result<(tempfile::TempDir, InstalledPlugin)> {
        let home = tempfile::tempdir()?;
        fs::create_dir_all(home.path().join("plugins"))?;
        let text = format!(
            r#"{{"plugins": {{"whackagent@whackagent": [
  {{ "projectPath": "/Users/me/Dev/weathr", "installPath": "{}", "version": "0.41.0" }},
  {{ "installPath": "{}", "version": "0.42.1" }}
]}}}}"#,
            project.display(),
            user.display()
        );
        fs::write(home.path().join(INSTALLED), text)?;
        let plugin = InstalledPlugin::read(home.path(), None);
        Ok((home, plugin))
    }

    #[test]
    fn a_project_install_path_wins_over_the_user_one() -> anyhow::Result<()> {
        let (project, user) = (plugin_folder()?, plugin_folder()?);
        let (_home, plugin) = installed_at(project.path(), user.path())?;
        assert_eq!(
            plugin.root_for(Path::new("/Users/me/Dev/weathr")),
            Some(project.path())
        );
        assert_eq!(
            plugin.root_for(Path::new("/Users/me/Dev/other")),
            Some(user.path())
        );
        Ok(())
    }

    #[test]
    fn an_install_path_without_scripts_is_no_root() -> anyhow::Result<()> {
        let (project, empty) = (plugin_folder()?, tempfile::tempdir()?);
        let (_home, plugin) = installed_at(project.path(), empty.path())?;
        assert_eq!(plugin.root_for(Path::new("/Users/me/Dev/other")), None);
        Ok(())
    }

    #[test]
    fn a_project_install_without_scripts_falls_back_to_the_user_one() -> anyhow::Result<()> {
        let (empty, user) = (tempfile::tempdir()?, plugin_folder()?);
        let (_home, plugin) = installed_at(empty.path(), user.path())?;
        assert_eq!(
            plugin.root_for(Path::new("/Users/me/Dev/weathr")),
            Some(user.path())
        );
        Ok(())
    }

    #[test]
    fn nothing_installed_reads_no_version() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let plugin = InstalledPlugin::read(home.path(), None);
        assert_eq!(plugin.version_for(Path::new("/repo")), None);
        Ok(())
    }
}
