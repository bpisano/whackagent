use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use super::{Checkouts, Listed, SourceError, TaskSource};
use crate::domain::{Task, TaskId, TaskKey, TaskState};

const TASK_EXTENSION: &str = "md";

/// Task files, read in the main checkout and every worktree: the newest copy of a task wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesSource {
    tasks: PathBuf,
}

impl FilesSource {
    /// Reads the task folder `tasks`, relative to each checkout unless absolute.
    #[must_use]
    pub fn new(tasks: impl Into<PathBuf>) -> Self {
        Self {
            tasks: tasks.into(),
        }
    }

    /// The task folders to read, with the branch each one is checked out on.
    pub fn folders<'a>(
        &'a self,
        checkouts: &'a Checkouts,
    ) -> impl Iterator<Item = (PathBuf, Option<&'a str>)> + 'a {
        std::iter::once((checkouts.root.join(&self.tasks), None)).chain(
            checkouts
                .worktrees
                .iter()
                .map(|worktree| (worktree.path.join(&self.tasks), worktree.branch.as_deref())),
        )
    }
}

impl TaskSource for FilesSource {
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        let mut newest: HashMap<TaskKey, Listed> = HashMap::new();
        for (index, (folder, branch)) in self.folders(checkouts).enumerate() {
            let files = match task_files(&folder) {
                Ok(files) => files,
                Err(error) if index > 0 && error.kind() == io::ErrorKind::NotFound => continue,
                Err(source) => {
                    return Err(SourceError::Read {
                        path: folder,
                        source,
                    });
                }
            };
            for path in files {
                let Some(mut listed) = read_task(&path)? else {
                    continue;
                };
                listed.task.branch = branch.map(str::to_owned);
                match newest.get(&listed.task.key) {
                    Some(kept) if kept.changed_at >= listed.changed_at => {}
                    _ => {
                        newest.insert(listed.task.key.clone(), listed);
                    }
                }
            }
        }
        Ok(newest.into_values().collect())
    }
}

fn task_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .filter(|path| {
            path.as_ref().map_or(true, |path| {
                path.extension().is_some_and(|ext| ext == TASK_EXTENSION)
            })
        })
        .collect()
}

/// The task a file holds, none when its frontmatter names no known state.
fn read_task(path: &Path) -> Result<Option<Listed>, SourceError> {
    let read_error = |source| SourceError::Read {
        path: path.to_path_buf(),
        source,
    };
    let text = fs::read_to_string(path).map_err(read_error)?;
    let changed_at = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map_err(read_error)?;
    let stem = path
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    Ok(parse_task(&stem, &text).map(|task| Listed { task, changed_at }))
}

fn parse_task(stem: &str, text: &str) -> Option<Task> {
    let fields = frontmatter(text);
    let field = |name: &str| fields.get(name).copied().filter(|value| !value.is_empty());
    let state = field("status")
        .map_or(Ok(TaskState::Draft), str::parse)
        .ok()?;
    let key = field("issue")
        .and_then(|issue| issue.trim_start_matches('#').parse().ok())
        .map_or_else(
            || TaskKey::from_stem(stem),
            |number| TaskKey::Number(TaskId(number)),
        );
    let title = field("title").map_or_else(|| humanize(stem), str::to_owned);
    Some(Task {
        size: field("size").map(str::to_owned),
        sprint: field("sprint").map(str::to_owned),
        blockers: field("blocked_by").map_or_default(list),
        ..Task::new(key, title, state)
    })
}

/// Top-level `key: value` pairs between the `---` lines, comments left out.
fn frontmatter(text: &str) -> HashMap<&str, &str> {
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return HashMap::new();
    }
    lines
        .take_while(|line| *line != "---")
        .filter(|line| !line.starts_with(' '))
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| {
            let value = value.split(" #").next().unwrap_or(value);
            (key.trim(), value.trim().trim_matches('"'))
        })
        .collect()
}

/// `[a, b]` → `a`, `b`.
fn list(value: &str) -> Vec<String> {
    value
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|item| item.trim().trim_matches('"'))
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `10-add-task-collection` → `Add task collection`.
fn humanize(stem: &str) -> String {
    let words = stem
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
        .replace('-', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::Worktree;

    const TASK: &str =
        "---\nissue: 10\nstatus: coding\nsprint: TUI\nblocked_by: [9, \"6\"]\n---\n\n## Context\n";

    fn write(folder: &Path, name: &str, text: &str) -> anyhow::Result<()> {
        fs::create_dir_all(folder)?;
        fs::write(folder.join(name), text)?;
        Ok(())
    }

    #[test]
    fn reads_the_frontmatter() {
        assert_eq!(
            parse_task("10-add-task-collection", TASK),
            Some(Task {
                sprint: Some("TUI".to_owned()),
                blockers: vec!["9".to_owned(), "6".to_owned()],
                ..Task::new(
                    TaskKey::Number(TaskId(10)),
                    "Add task collection",
                    TaskState::Coding
                )
            })
        );
    }

    #[test]
    fn a_task_without_issue_goes_by_its_slug() {
        let task = parse_task(
            "add-login",
            "---\nstatus: todo\ntitle: Add Apple login\n---\n",
        );
        assert_eq!(
            task.map(|task| (task.key, task.title)),
            Some((
                TaskKey::Slug("add-login".to_owned()),
                "Add Apple login".to_owned()
            ))
        );
    }

    #[test]
    fn an_unknown_status_is_no_task() {
        assert_eq!(parse_task("x", "---\nstatus: review\n---\n"), None);
    }

    #[test]
    fn the_newest_copy_wins_with_its_branch() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("repo");
        let worktree = dir.path().join("wt");
        write(
            &root.join(".whackagent/tasks"),
            "10-add-task-collection.md",
            TASK,
        )?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(
            &worktree.join(".whackagent/tasks"),
            "10-add-task-collection.md",
            &TASK.replace("coding", "to-test"),
        )?;
        let checkouts = Checkouts {
            root,
            worktrees: vec![Worktree {
                path: worktree,
                branch: Some("wa/10-add-task-collection".to_owned()),
            }],
        };
        let listed = FilesSource::new(".whackagent/tasks").list(&checkouts)?;
        let tasks: Vec<_> = listed
            .iter()
            .map(|listed| (listed.task.state, listed.task.branch.as_deref()))
            .collect();
        assert_eq!(
            tasks,
            vec![(TaskState::ToTest, Some("wa/10-add-task-collection"))]
        );
        Ok(())
    }

    #[test]
    fn a_missing_task_folder_is_an_error() {
        let checkouts = Checkouts::main_only(PathBuf::from("/nowhere"));
        assert!(matches!(
            FilesSource::new(".whackagent/tasks").list(&checkouts),
            Err(SourceError::Read { .. })
        ));
    }
}
