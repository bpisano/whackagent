//! Task changes on a `files` project, written straight to its task files and backlog: no
//! board script keeps them.

mod backlog;
mod lines;
mod task_file;

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use crate::{
    domain::{TaskKey, TaskState},
    sources::{Checkouts, FilesSource, SourceError},
};

/// The task files of a project, the copies its board shows, and its backlog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFiles {
    source: FilesSource,
    checkouts: Checkouts,
    backlog: PathBuf,
}

/// Why one task's files were left as they were.
#[derive(Debug, thiserror::Error)]
pub enum TaskFileError {
    /// No task file holds it.
    #[error("fichier introuvable")]
    NoFile,
    /// No backlog line links its file.
    #[error("absente du backlog")]
    NoLine,
    /// Its file has no `## Context / Decisions` to note the reason in.
    #[error("section Context / Decisions introuvable")]
    NoDecisions,
    /// A file couldn't be read or written.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Task changes that didn't go through.
#[derive(Debug, thiserror::Error)]
pub enum TaskFilesError {
    /// A task folder or file can't be read: no task changed.
    #[error("tâches illisibles : {} ({source})", .path.display())]
    Unreadable {
        /// The folder or file.
        path: PathBuf,
        /// Why it failed.
        source: io::Error,
    },
    /// The tasks couldn't be listed otherwise: no task changed.
    #[error(transparent)]
    Source(SourceError),
    /// These tasks were left as they were, each with why; the others changed.
    #[error("tâches non modifiées : {}", Unchanged(.0))]
    Unchanged(Vec<(TaskKey, TaskFileError)>),
}

impl From<SourceError> for TaskFilesError {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::Read { path, source } => Self::Unreadable { path, source },
            other => Self::Source(other),
        }
    }
}

/// `#12 (fichier introuvable), add-login (absente du backlog)`.
struct Unchanged<'a>(&'a [(TaskKey, TaskFileError)]);

impl fmt::Display for Unchanged<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (task, why)) in self.0.iter().enumerate() {
            let separator = if index == 0 { "" } else { ", " };
            write!(f, "{separator}{task} ({why})")?;
        }
        Ok(())
    }
}

impl TaskFiles {
    /// The task files `source` reads in `checkouts`, each task's written where the board
    /// reads it, ordered by the backlog at `backlog`.
    #[must_use]
    pub fn new(source: FilesSource, checkouts: Checkouts, backlog: PathBuf) -> Self {
        Self {
            source,
            checkouts,
            backlog,
        }
    }

    /// Puts `tasks` in `sprint`: their frontmatter `sprint:`, their backlog line's `· sprint`.
    ///
    /// # Errors
    /// [`TaskFilesError`] naming the tasks left as they were, the others changed.
    pub fn set_sprint(&self, tasks: &[TaskKey], sprint: &str) -> Result<(), TaskFilesError> {
        self.each(tasks, |task, backlog, stem| {
            Ok((
                task_file::with_field(task, "sprint", sprint),
                backlog::with_sprint(backlog, stem, sprint).ok_or(TaskFileError::NoLine)?,
            ))
        })
    }

    /// Cancels `tasks` for `reason` on `today`, a `YYYY-MM-DD` date: their `status: canceled`,
    /// the dated reason last in their decisions, their backlog line on top of `## Canceled`.
    ///
    /// # Errors
    /// [`TaskFilesError`] naming the tasks left as they were, the others changed.
    pub fn cancel(
        &self,
        tasks: &[TaskKey],
        reason: &str,
        today: &str,
    ) -> Result<(), TaskFilesError> {
        let decision = format!("- Canceled {today} : {reason}");
        self.each(tasks, |task, backlog, stem| {
            let backlog = backlog::with_state(backlog, stem, TaskState::Canceled)
                .ok_or(TaskFileError::NoLine)?;
            let task = task_file::with_field(task, "status", "canceled");
            let task =
                task_file::with_decision(&task, &decision).ok_or(TaskFileError::NoDecisions)?;
            Ok((task, backlog))
        })
    }

    /// Puts each of `tasks` back in its state, a cancel undone: its `status:`, its backlog line
    /// on top of that state's section. The dated reason stays in its decisions: it tells what
    /// happened.
    ///
    /// # Errors
    /// [`TaskFilesError`] naming the tasks left as they were, the others changed.
    pub fn restore(&self, tasks: &[(TaskKey, TaskState)]) -> Result<(), TaskFilesError> {
        let mut unchanged = Vec::new();
        for (task, state) in tasks {
            let restored = self.each(std::slice::from_ref(task), |text, backlog, stem| {
                Ok((
                    task_file::with_field(text, "status", state.name()),
                    backlog::with_state(backlog, stem, *state).ok_or(TaskFileError::NoLine)?,
                ))
            });
            match restored {
                Ok(()) => {}
                Err(TaskFilesError::Unchanged(left)) => unchanged.extend(left),
                Err(error) => return Err(error),
            }
        }
        if unchanged.is_empty() {
            Ok(())
        } else {
            Err(TaskFilesError::Unchanged(unchanged))
        }
    }

    /// Rewrites the task file and backlog of each of `tasks` as `edit` makes them from their
    /// text and the file's stem. A task `edit` refuses is left whole, the next ones still go.
    fn each(
        &self,
        tasks: &[TaskKey],
        edit: impl Fn(&str, &str, &str) -> Result<(String, String), TaskFileError>,
    ) -> Result<(), TaskFilesError> {
        let paths = self.source.paths(&self.checkouts)?;
        let unchanged: Vec<(TaskKey, TaskFileError)> = tasks
            .iter()
            .filter_map(|task| {
                let path = paths.get(task).ok_or(TaskFileError::NoFile);
                path.and_then(|path| self.rewrite(path, &edit))
                    .err()
                    .map(|why| (task.clone(), why))
            })
            .collect();
        if unchanged.is_empty() {
            Ok(())
        } else {
            Err(TaskFilesError::Unchanged(unchanged))
        }
    }

    fn rewrite(
        &self,
        path: &Path,
        edit: impl Fn(&str, &str, &str) -> Result<(String, String), TaskFileError>,
    ) -> Result<(), TaskFileError> {
        let task = read(path, TaskFileError::NoFile)?;
        let backlog = read(&self.backlog, TaskFileError::NoLine)?;
        let stem = path
            .file_stem()
            .map_or_default(|stem| stem.to_string_lossy());
        let (task, backlog) = edit(&task, &backlog, &stem)?;
        fs::write(path, task)?;
        fs::write(&self.backlog, backlog)?;
        Ok(())
    }
}

/// The text at `path`, `missing` when there is no file.
fn read(path: &Path, missing: TaskFileError) -> Result<String, TaskFileError> {
    fs::read_to_string(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => missing,
        _ => error.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::TaskId,
        sources::{Copies, Worktree},
    };

    const TASK: &str = "---\nstatus: todo\n---\n\n## Context / Decisions\n\n- Builds on #61.\n\n## Acceptance criteria\n";
    const BACKLOG: &str = "## Todo\n\n- [Add login](tasks/add-login.md) · Auth\n- [Fix crash](tasks/12-fix-crash.md)\n- [Add logout](tasks/add-logout.md)\n\n## Canceled\n";
    const CANCELED: &str = "---\nstatus: canceled\n---\n\n## Context / Decisions\n\n- Builds on #61.\n- Canceled 2026-12-07 : doublon\n\n## Acceptance criteria\n";

    /// A main checkout `repo` with `add-login`, `12-fix-crash` and `add-logout`, all in its
    /// backlog, and a worktree `wt` on `wa/add-login` with no task file yet.
    fn project() -> anyhow::Result<(tempfile::TempDir, TaskFiles)> {
        let dir = tempfile::tempdir()?;
        let tasks = dir.path().join("repo/tasks");
        fs::create_dir_all(&tasks)?;
        fs::create_dir_all(dir.path().join("wt/tasks"))?;
        for stem in ["add-login", "12-fix-crash", "add-logout"] {
            fs::write(tasks.join(format!("{stem}.md")), TASK)?;
        }
        let backlog = dir.path().join("repo/BACKLOG.md");
        fs::write(&backlog, BACKLOG)?;
        let checkouts = Checkouts {
            root: dir.path().join("repo"),
            branch: Some("main".to_owned()),
            worktrees: vec![Worktree {
                path: dir.path().join("wt"),
                branch: Some("wa/add-login".to_owned()),
            }],
        };
        let source = FilesSource::new("tasks", "wa/", Copies::Everywhere);
        Ok((dir, TaskFiles::new(source, checkouts, backlog)))
    }

    fn slug(slug: &str) -> TaskKey {
        TaskKey::Slug(slug.to_owned())
    }

    /// The task file `stem` in the checkout `checkout` of `dir`.
    fn task_text(dir: &tempfile::TempDir, checkout: &str, stem: &str) -> anyhow::Result<String> {
        Ok(fs::read_to_string(
            dir.path().join(checkout).join(format!("tasks/{stem}.md")),
        )?)
    }

    #[test]
    fn cancel_writes_the_state_the_reason_and_the_backlog() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        files.cancel(
            &[slug("add-login"), TaskKey::Number(TaskId(12))],
            "doublon",
            "2026-12-07",
        )?;
        assert_eq!(task_text(&dir, "repo", "add-login")?, CANCELED);
        assert_eq!(task_text(&dir, "repo", "12-fix-crash")?, CANCELED);
        assert_eq!(task_text(&dir, "repo", "add-logout")?, TASK);
        assert_eq!(
            fs::read_to_string(&files.backlog)?,
            "## Todo\n\n- [Add logout](tasks/add-logout.md)\n\n## Canceled\n\n- [Fix crash](tasks/12-fix-crash.md)\n- [Add login](tasks/add-login.md) · Auth\n"
        );
        Ok(())
    }

    #[test]
    fn restore_puts_a_canceled_task_back_in_its_state_and_section() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        files.cancel(&[slug("add-login")], "doublon", "2026-12-07")?;
        files.restore(&[(slug("add-login"), TaskState::Todo)])?;
        assert_eq!(
            task_text(&dir, "repo", "add-login")?,
            CANCELED.replace("status: canceled", "status: todo")
        );
        assert_eq!(
            fs::read_to_string(&files.backlog)?,
            "## Todo\n\n- [Add login](tasks/add-login.md) · Auth\n- [Fix crash](tasks/12-fix-crash.md)\n- [Add logout](tasks/add-logout.md)\n\n## Canceled\n"
        );
        Ok(())
    }

    #[test]
    fn the_copy_on_the_task_branch_is_the_one_written() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        fs::write(dir.path().join("wt/tasks/add-login.md"), TASK)?;
        files.cancel(&[slug("add-login")], "doublon", "2026-12-07")?;
        assert_eq!(task_text(&dir, "wt", "add-login")?, CANCELED);
        assert_eq!(task_text(&dir, "repo", "add-login")?, TASK);
        assert!(
            fs::read_to_string(&files.backlog)?
                .ends_with("## Canceled\n\n- [Add login](tasks/add-login.md) · Auth\n")
        );
        Ok(())
    }

    #[test]
    fn a_task_file_only_on_its_worktree_is_written_there() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        fs::remove_file(dir.path().join("repo/tasks/add-login.md"))?;
        fs::write(dir.path().join("wt/tasks/add-login.md"), TASK)?;
        files.set_sprint(&[slug("add-login")], "Login refacto")?;
        assert!(task_text(&dir, "wt", "add-login")?.contains("sprint: Login refacto\n"));
        assert!(fs::read_to_string(&files.backlog)?.contains("add-login.md) · Login refacto\n"));
        Ok(())
    }

    #[test]
    fn a_sprint_goes_in_the_frontmatter_and_the_backlog() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        files.set_sprint(&[slug("add-login"), slug("add-logout")], "Login refacto")?;
        assert_eq!(
            task_text(&dir, "repo", "add-login")?,
            TASK.replace("status: todo\n", "status: todo\nsprint: Login refacto\n")
        );
        assert_eq!(
            fs::read_to_string(&files.backlog)?,
            "## Todo\n\n- [Add login](tasks/add-login.md) · Login refacto\n- [Add logout](tasks/add-logout.md) · Login refacto\n- [Fix crash](tasks/12-fix-crash.md)\n\n## Canceled\n"
        );
        Ok(())
    }

    #[test]
    fn an_unreadable_task_folder_names_it_and_why() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        let tasks = dir.path().join("repo/tasks");
        fs::remove_dir_all(&tasks)?;
        let error = files.set_sprint(&[slug("add-login")], "Login");
        assert!(matches!(
            &error,
            Err(TaskFilesError::Unreadable { path, .. }) if *path == tasks
        ));
        assert!(
            error
                .map_err(|error| error.to_string())
                .is_err_and(
                    |message| message.starts_with("tâches illisibles : ") && message.ends_with(')')
                )
        );
        Ok(())
    }

    #[test]
    fn a_task_missing_fails_alone() -> anyhow::Result<()> {
        let (dir, files) = project()?;
        fs::remove_file(dir.path().join("repo/tasks/add-login.md"))?;
        fs::write(dir.path().join("repo/tasks/orphan.md"), TASK)?;
        let error = files.set_sprint(
            &[slug("add-login"), slug("orphan"), slug("add-logout")],
            "Login",
        );
        assert_eq!(
            error.map_err(|error| error.to_string()),
            Err("tâches non modifiées : add-login (fichier introuvable), orphan (absente du backlog)".to_owned())
        );
        assert_eq!(task_text(&dir, "repo", "orphan")?, TASK);
        assert!(task_text(&dir, "repo", "add-logout")?.contains("sprint: Login\n"));
        Ok(())
    }
}
