use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde_json::Value;

use super::SessionError;

const RECENT: Duration = Duration::from_hours(168);
const HEAD_BYTES: u64 = 64 * 1024;
const CONFIG: &str = ".whackagent/config.md";
const TRANSCRIPT_EXTENSION: &str = "jsonl";

/// Finds the folders whackagent worked in lately, from Claude's transcript folders.
#[derive(Debug, Clone, Default)]
pub struct ProjectFinder {
    claude_home: PathBuf,
    cwds: HashMap<PathBuf, PathBuf>,
}

impl ProjectFinder {
    /// Looks under `claude_home`.
    #[must_use]
    pub fn new(claude_home: impl Into<PathBuf>) -> Self {
        Self {
            claude_home: claude_home.into(),
            cwds: HashMap::new(),
        }
    }

    /// Folders with a whackagent config where Claude ran in the last 7 days.
    ///
    /// # Errors
    /// [`SessionError::Read`] when the transcripts folder can't be listed.
    pub fn recent(&mut self) -> Result<Vec<PathBuf>, SessionError> {
        let folder = self.claude_home.join("projects");
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(SessionError::Read {
                    path: folder,
                    source,
                });
            }
        };
        let now = SystemTime::now();
        let fresh: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age < RECENT))
            })
            .map(|entry| entry.path())
            .collect();
        Ok(fresh
            .into_iter()
            .filter_map(|transcripts| {
                if let Some(cwd) = self.cwds.get(&transcripts) {
                    return Some(cwd.clone());
                }
                // A folder just made names no cwd yet: it is read again at the next call.
                let cwd = first_cwd(&transcripts)?;
                self.cwds.insert(transcripts, cwd.clone());
                Some(cwd)
            })
            .filter(|cwd| cwd.join(CONFIG).is_file())
            .collect())
    }
}

/// The cwd the newest transcript of `folder` was recorded in.
fn first_cwd(folder: &Path) -> Option<PathBuf> {
    let newest = fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == TRANSCRIPT_EXTENSION)
        })
        .max_by_key(|path| {
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
        })?;
    let mut head = String::new();
    File::open(newest)
        .ok()?
        .take(HEAD_BYTES)
        .read_to_string(&mut head)
        .ok()?;
    head.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|turn| turn["cwd"].as_str().map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_recent_folder_with_a_config() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let repo = tempfile::tempdir()?;
        fs::create_dir_all(repo.path().join(".whackagent"))?;
        fs::write(repo.path().join(CONFIG), "---\n")?;
        let transcripts = home.path().join("projects/-repo");
        fs::create_dir_all(&transcripts)?;
        fs::write(
            transcripts.join("s1.jsonl"),
            format!("{{\"type\":\"summary\"}}\n{{\"cwd\":{:?}}}\n", repo.path()),
        )?;
        assert_eq!(
            ProjectFinder::new(home.path()).recent()?,
            vec![repo.path().to_path_buf()]
        );
        Ok(())
    }

    #[test]
    fn leaves_out_a_folder_without_config() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let transcripts = home.path().join("projects/-tmp");
        fs::create_dir_all(&transcripts)?;
        fs::write(transcripts.join("s1.jsonl"), "{\"cwd\":\"/tmp\"}\n")?;
        assert_eq!(
            ProjectFinder::new(home.path()).recent()?,
            Vec::<PathBuf>::new()
        );
        Ok(())
    }
}
