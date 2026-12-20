//! The backlog of a `files` project: one list item per task file, linking it, in priority order.

/// Whether `line` is a list item, commented examples left out.
pub(crate) fn is_item(line: &str) -> bool {
    line.trim_start().starts_with("- [")
}

/// Where `line`'s link ends, past its `)`.
pub(crate) fn link_end(line: &str) -> Option<usize> {
    let open = line.find("](")? + 2;
    Some(open + line[open..].find(')')? + 1)
}

/// What `line`'s link points at: `tasks/add-login.md` in `- [Add login](tasks/add-login.md)`.
pub(crate) fn link_target(line: &str) -> Option<&str> {
    let open = line.find("](")? + 2;
    Some(&line[open..link_end(line)? - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_points_at_its_task_file() {
        assert_eq!(
            link_target("- [Add login](tasks/add-login.md) · Login"),
            Some("tasks/add-login.md")
        );
    }

    #[test]
    fn a_commented_example_is_no_item() {
        assert!(is_item("- [Add login](tasks/add-login.md)"));
        assert!(!is_item("<!-- - [Add login](tasks/add-login.md) -->"));
    }
}
