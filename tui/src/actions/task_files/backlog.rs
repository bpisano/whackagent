//! Edits of the backlog's text: the line linking a task file, by the file's stem.

use std::path::Path;

use super::lines::Lines;
use crate::{
    domain::TaskState,
    sources::{is_item, link_end, link_target},
};

const SPRINT_MARK: &str = "·";

/// `text` with the line of the task file `stem` ending with `· sprint`, after its link, in
/// place of the sprint it had, moved right after the last line of its section already in
/// `sprint`: a sprint's tasks stay together. None without that line.
pub(super) fn with_sprint(text: &str, stem: &str, sprint: &str) -> Option<String> {
    let mut lines = Lines::of(text);
    let index = line_of(&lines, stem)?;
    let line = lines.get(index)?;
    let (linked, rest) = line.split_at(link_end(line)?);
    let rest = if sprint_of(line).is_some() { "" } else { rest };
    let line = format!("{linked} {SPRINT_MARK} {sprint}{rest}");
    let last = lines
        .section_around(index)
        .rev()
        .find(|&other| other != index && lines.get(other).and_then(sprint_of) == Some(sprint));
    match last {
        Some(last) => {
            lines.remove(index);
            lines.insert(if last > index { last } else { last + 1 }, [line]);
        }
        None => lines.replace(index, line),
    }
    Some(lines.text())
}

/// `text` with the line of the task file `stem` moved to the top of the section of `state`,
/// `## Canceled` for a canceled task, the section added last when missing. None without that
/// line.
pub(super) fn with_state(text: &str, stem: &str, state: TaskState) -> Option<String> {
    let section = heading(state);
    let mut lines = Lines::of(text);
    let index = line_of(&lines, stem)?;
    let line = lines.remove(index);
    let blank = |index: usize| lines.get(index).is_some_and(|line| line.trim().is_empty());
    if index > 0 && blank(index - 1) {
        if blank(index) {
            lines.remove(index);
        } else if index == lines.len() {
            lines.remove(index - 1);
        }
    }
    if let Some(heading) = lines.heading(section) {
        match lines.first_item(heading) {
            Some(first) => lines.insert(first, [line]),
            None => lines.append_to_section(heading, line),
        }
    } else {
        let end = lines.len();
        lines.insert(
            end,
            [String::new(), section.to_owned(), String::new(), line],
        );
    }
    Some(lines.text())
}

/// The backlog section of the tasks in `state`.
const fn heading(state: TaskState) -> &'static str {
    match state {
        TaskState::Draft => "## Draft",
        TaskState::Grilling => "## Grilling",
        TaskState::Todo => "## Todo",
        TaskState::Coding => "## Coding",
        TaskState::ToTest => "## To test",
        TaskState::ToClose => "## To close",
        TaskState::Done => "## Done",
        TaskState::Canceled => "## Canceled",
    }
}

/// The index of the list item linking the task file `stem`: commented examples left out.
fn line_of(lines: &Lines, stem: &str) -> Option<usize> {
    let file = format!("{stem}.md");
    lines.position(|line| {
        is_item(line)
            && link_target(line)
                .and_then(|target| Path::new(target).file_name())
                .is_some_and(|name| *name == *file)
    })
}

/// The sprint of the list item `line`: `Login` in `- [Add login](tasks/add-login.md) · Login`.
fn sprint_of(line: &str) -> Option<&str> {
    if !is_item(line) {
        return None;
    }
    line[link_end(line)?..]
        .trim()
        .strip_prefix(SPRINT_MARK)
        .map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKLOG: &str = "# Backlog\n\n## Todo\n\n<!-- - [Add login](tasks/add-login.md) -->\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Add login](tasks/add-login.md)\n\n## Done\n\n## Canceled\n\n- [Old](tasks/old.md)\n";

    #[test]
    fn a_sprint_follows_the_link() {
        assert_eq!(
            with_sprint(BACKLOG, "add-login", "Login refacto"),
            Some(BACKLOG.replace(
                "- [Add login](tasks/add-login.md)\n",
                "- [Add login](tasks/add-login.md) · Login refacto\n"
            ))
        );
    }

    #[test]
    fn a_new_sprint_replaces_the_old_one() {
        assert_eq!(
            with_sprint(BACKLOG, "add-apple-login", "Login refacto"),
            Some(BACKLOG.replace("· Login\n", "· Login refacto\n"))
        );
    }

    #[test]
    fn a_sprint_joins_its_tasks_in_the_section() {
        let backlog = "## Todo\n\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Fix crash](tasks/fix-crash.md)\n- [Add login](tasks/add-login.md)\n\n## Done\n\n- [Old](tasks/old.md) · Login\n";
        assert_eq!(
            with_sprint(backlog, "add-login", "Login"),
            Some("## Todo\n\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Add login](tasks/add-login.md) · Login\n- [Fix crash](tasks/fix-crash.md)\n\n## Done\n\n- [Old](tasks/old.md) · Login\n".to_owned())
        );
        assert_eq!(
            with_sprint(backlog, "add-apple-login", "Crash"),
            Some(backlog.replace("· Login\n- [Fix", "· Crash\n- [Fix"))
        );
    }

    #[test]
    fn a_canceled_line_tops_its_section() {
        assert_eq!(
            with_state(BACKLOG, "add-apple-login", TaskState::Canceled),
            Some(
                "# Backlog\n\n## Todo\n\n<!-- - [Add login](tasks/add-login.md) -->\n- [Add login](tasks/add-login.md)\n\n## Done\n\n## Canceled\n\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Old](tasks/old.md)\n"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_canceled_line_fills_an_empty_section() {
        assert_eq!(
            with_state(
                "## Todo\n\n- [Add login](tasks/add-login.md)\n\n## Canceled\n",
                "add-login",
                TaskState::Canceled
            ),
            Some("## Todo\n\n## Canceled\n\n- [Add login](tasks/add-login.md)\n".to_owned())
        );
    }

    #[test]
    fn a_missing_canceled_section_is_added_last() {
        assert_eq!(
            with_state("## Todo\n\n- [Add login](tasks/add-login.md)\n- [Old](tasks/old.md)\n", "add-login", TaskState::Canceled),
            Some("## Todo\n\n- [Old](tasks/old.md)\n\n## Canceled\n\n- [Add login](tasks/add-login.md)\n".to_owned())
        );
    }

    #[test]
    fn a_restored_line_tops_the_section_of_its_state() {
        assert_eq!(
            with_state(BACKLOG, "old", TaskState::Todo),
            Some(
                "# Backlog\n\n## Todo\n\n<!-- - [Add login](tasks/add-login.md) -->\n- [Old](tasks/old.md)\n- [Add Apple login](tasks/add-apple-login.md) · Login\n- [Add login](tasks/add-login.md)\n\n## Done\n\n## Canceled\n"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_task_off_the_backlog_has_no_line() {
        assert_eq!(with_sprint(BACKLOG, "logout", "Login"), None);
        assert_eq!(with_state(BACKLOG, "login", TaskState::Canceled), None);
    }
}
