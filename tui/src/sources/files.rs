use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use super::{Checkouts, Listed, SourceError, TaskSource, file_cache::FileCache};
use crate::domain::{Task, TaskId, TaskKey, TaskState};

pub(super) const TASK_EXTENSION: &str = "md";

/// Which checkouts' copies of a task count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    /// Every checkout's: task files are where task states live.
    Everywhere,
    /// Only the one checked out on the task's own branch: a board holds the states, other
    /// branches carry stale copies.
    OwnBranch,
}

/// Where a copy of a task sits, from the least to the most trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Standing {
    /// A worktree on another branch than the task's.
    Elsewhere,
    /// The main checkout, on another branch than the task's.
    MainCheckout,
    /// A checkout on the task's own branch.
    OwnBranch,
}

/// Task files, read in the main checkout and every worktree: the copy on the task's own branch
/// wins, else the main checkout's, else the newest.
#[derive(Debug, Clone)]
pub struct FilesSource {
    tasks: PathBuf,
    prefix: String,
    copies: Copies,
    /// What each task file held when last read.
    read: Arc<Mutex<FileCache<Option<Listed>>>>,
}

impl FilesSource {
    /// Reads the task folder `tasks`, relative to each checkout unless absolute, keeping the
    /// `copies` that count. A task's own branch is `prefix` followed by its key.
    #[must_use]
    pub fn new(tasks: impl Into<PathBuf>, prefix: impl Into<String>, copies: Copies) -> Self {
        Self {
            tasks: tasks.into(),
            prefix: prefix.into(),
            copies,
            read: Arc::default(),
        }
    }

    /// What every task branch starts with.
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The task folders to read, with the branch each one is checked out on.
    pub fn folders<'a>(
        &'a self,
        checkouts: &'a Checkouts,
    ) -> impl Iterator<Item = (PathBuf, Option<&'a str>)> + 'a {
        std::iter::once((
            checkouts.root.join(&self.tasks),
            checkouts.branch.as_deref(),
        ))
        .chain(
            checkouts
                .worktrees
                .iter()
                .map(|worktree| (worktree.path.join(&self.tasks), worktree.branch.as_deref())),
        )
    }

    /// The file of each task's copy the board shows, by the task's key.
    ///
    /// # Errors
    /// [`SourceError::Read`] when the main checkout's task folder or a task file can't be read.
    pub fn paths(&self, checkouts: &Checkouts) -> Result<HashMap<TaskKey, PathBuf>, SourceError> {
        Ok(Listed::best_with(self.counted(checkouts)?)
            .into_iter()
            .map(|(listed, path)| (listed.task.key, path))
            .collect())
    }

    fn is_own_branch(&self, branch: &str, key: &TaskKey) -> bool {
        branch
            .strip_prefix(&self.prefix)
            .is_some_and(|rest| TaskKey::from_stem(rest) == *key)
    }

    /// Every copy that counts, with where it sits and its file.
    fn counted(
        &self,
        checkouts: &Checkouts,
    ) -> Result<Vec<(Standing, Listed, PathBuf)>, SourceError> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let mut copies = Vec::new();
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
            let counts = self.copies == Copies::Everywhere
                || branch.is_some_and(|branch| branch.starts_with(&self.prefix));
            if !counts {
                continue;
            }
            for path in files {
                let mut listed = match read.get(&path, read_task) {
                    Ok(Some(listed)) => listed.clone(),
                    Ok(None) => continue,
                    // A worktree removed between listing and reading takes its files with it.
                    Err(SourceError::Read { source, .. })
                        if index > 0 && source.kind() == io::ErrorKind::NotFound =>
                    {
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                let own = branch.filter(|branch| self.is_own_branch(branch, &listed.task.key));
                if own.is_none() && self.copies == Copies::OwnBranch {
                    continue;
                }
                listed.task.branch = own.map(str::to_owned);
                let standing = match (own, index) {
                    (Some(_), _) => Standing::OwnBranch,
                    (None, 0) => Standing::MainCheckout,
                    (None, _) => Standing::Elsewhere,
                };
                copies.push((standing, listed, path));
            }
        }
        read.sweep();
        Ok(copies)
    }
}

impl TaskSource for FilesSource {
    fn list(&self, checkouts: &Checkouts) -> Result<Vec<Listed>, SourceError> {
        Ok(Listed::best(
            self.counted(checkouts)?
                .into_iter()
                .map(|(standing, listed, _)| (standing, listed)),
        ))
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

/// The task a file named `stem` holds in `text`, none when its frontmatter names no known state.
pub(super) fn parse_task(stem: &str, text: &str) -> Option<Task> {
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
        display_index: field("id").and_then(|id| id.parse().ok()),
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
        .map(|(key, value)| (key.trim(), field_value(value)))
        .collect()
}

/// `"Fix #12 crash"` → `Fix #12 crash`, `coding # was todo` → `coding`.
fn field_value(raw: &str) -> &str {
    let value = raw.trim();
    if let Some(quoted) = value
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
        .map(|(quoted, _)| quoted)
    {
        return quoted;
    }
    value.split(" #").next().unwrap_or(value).trim()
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
    fn a_files_task_shows_its_stored_id() {
        let task = parse_task("add-login", "---\nid: 12\nstatus: todo\ntitle: Add login\n---\n");
        assert_eq!(task.and_then(|task| task.display_index), Some(12));
    }

    #[test]
    fn a_files_task_without_id_shows_no_number() {
        let task = parse_task("add-login", "---\nstatus: todo\ntitle: Add login\n---\n");
        assert_eq!(task.and_then(|task| task.reference()), None);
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
    fn a_hash_inside_quotes_stays_in_the_title() {
        let task = parse_task(
            "12-fix-crash",
            "---\nstatus: todo # was draft\ntitle: \"Fix #12 crash\" # from the issue\n---\n",
        );
        assert_eq!(
            task.map(|task| (task.state, task.title)),
            Some((TaskState::Todo, "Fix #12 crash".to_owned()))
        );
    }

    #[test]
    fn an_unknown_status_is_no_task() {
        assert_eq!(parse_task("x", "---\nstatus: review\n---\n"), None);
    }

    #[test]
    fn an_unchanged_task_file_is_read_once() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        write(&dir.path().join("tasks"), "10-x.md", TASK)?;
        let source = FilesSource::new("tasks", "wa/", Copies::Everywhere);
        let checkouts = Checkouts::main_only(dir.path().to_path_buf());
        let parses = || {
            source
                .read
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .parses()
        };
        let first = source.list(&checkouts)?;
        assert_eq!(source.list(&checkouts)?, first);
        assert_eq!(parses(), 1);
        write(
            &dir.path().join("tasks"),
            "10-x.md",
            "---\nissue: 10\nstatus: to-test\n---\n",
        )?;
        assert_eq!(source.list(&checkouts)?[0].task.state, TaskState::ToTest);
        assert_eq!(parses(), 2);
        Ok(())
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
            branch: None,
            worktrees: vec![Worktree {
                path: worktree,
                branch: Some("wa/10-add-task-collection".to_owned()),
            }],
        };
        let listed =
            FilesSource::new(".whackagent/tasks", "wa/", Copies::Everywhere).list(&checkouts)?;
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

    fn sprint_checkouts(dir: &Path) -> anyhow::Result<Checkouts> {
        let root = dir.join("repo");
        let own = dir.join("wt-10");
        let sprint = dir.join("wt-sprint");
        write(
            &root.join(".whackagent/tasks"),
            "6-add-traits.md",
            "---\nissue: 6\nstatus: to-close\n---\n",
        )?;
        write(
            &own.join(".whackagent/tasks"),
            "10-add-task-collection.md",
            TASK,
        )?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        for (name, number) in [("6-add-traits.md", 6), ("10-add-task-collection.md", 10)] {
            write(
                &sprint.join(".whackagent/tasks"),
                name,
                &format!("---\nissue: {number}\nstatus: to-close\n---\n"),
            )?;
        }
        Ok(Checkouts {
            root,
            branch: Some("main".to_owned()),
            worktrees: vec![
                Worktree {
                    path: own,
                    branch: Some("wa/10-add-task-collection".to_owned()),
                },
                Worktree {
                    path: sprint,
                    branch: Some("sprint/tui-test".to_owned()),
                },
            ],
        })
    }

    fn states(listed: &[Listed]) -> Vec<(TaskKey, TaskState, Option<&str>)> {
        listed
            .iter()
            .map(|listed| {
                (
                    listed.task.key.clone(),
                    listed.task.state,
                    listed.task.branch.as_deref(),
                )
            })
            .collect()
    }

    #[test]
    fn a_board_counts_only_the_copy_on_the_task_branch() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let checkouts = sprint_checkouts(dir.path())?;
        let listed =
            FilesSource::new(".whackagent/tasks", "wa/", Copies::OwnBranch).list(&checkouts)?;
        assert_eq!(
            states(&listed),
            vec![(
                TaskKey::Number(TaskId(10)),
                TaskState::Coding,
                Some("wa/10-add-task-collection")
            )]
        );
        Ok(())
    }

    #[test]
    fn a_newer_copy_off_its_task_branch_never_changes_the_task() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let checkouts = sprint_checkouts(dir.path())?;
        write(
            &checkouts.root.join(".whackagent/tasks"),
            "6-add-traits.md",
            "---\nissue: 6\nstatus: coding\n---\n",
        )?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(
            &dir.path().join("wt-sprint/.whackagent/tasks"),
            "6-add-traits.md",
            "---\nissue: 6\nstatus: to-close\n---\n",
        )?;
        let listed =
            FilesSource::new(".whackagent/tasks", "wa/", Copies::Everywhere).list(&checkouts)?;
        assert_eq!(
            states(&listed),
            vec![
                (TaskKey::Number(TaskId(6)), TaskState::Coding, None),
                (
                    TaskKey::Number(TaskId(10)),
                    TaskState::Coding,
                    Some("wa/10-add-task-collection")
                ),
            ]
        );
        Ok(())
    }

    /// A checkout at `root` whose task folder lists a file that is gone when read.
    #[cfg(unix)]
    fn vanishing_task(root: &Path) -> anyhow::Result<()> {
        let folder = root.join(".whackagent/tasks");
        fs::create_dir_all(&folder)?;
        std::os::unix::fs::symlink(root.join("gone.md"), folder.join("6-add-traits.md"))?;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_task_file_gone_from_a_worktree_is_skipped() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut checkouts = sprint_checkouts(dir.path())?;
        let gone = dir.path().join("wt-gone");
        vanishing_task(&gone)?;
        checkouts.worktrees.push(Worktree {
            path: gone,
            branch: Some("wa/6-add-traits".to_owned()),
        });
        let listed =
            FilesSource::new(".whackagent/tasks", "wa/", Copies::OwnBranch).list(&checkouts)?;
        assert_eq!(
            states(&listed),
            vec![(
                TaskKey::Number(TaskId(10)),
                TaskState::Coding,
                Some("wa/10-add-task-collection")
            )]
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_task_file_gone_from_the_main_checkout_is_an_error() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        vanishing_task(dir.path())?;
        let checkouts = Checkouts::main_only(dir.path().to_path_buf());
        assert!(matches!(
            FilesSource::new(".whackagent/tasks", "wa/", Copies::Everywhere).list(&checkouts),
            Err(SourceError::Read { .. })
        ));
        Ok(())
    }

    #[test]
    fn a_missing_task_folder_is_an_error() {
        let checkouts = Checkouts::main_only(PathBuf::from("/nowhere"));
        assert!(matches!(
            FilesSource::new(".whackagent/tasks", "wa/", Copies::Everywhere).list(&checkouts),
            Err(SourceError::Read { .. })
        ));
    }
}
