//! Edits of one task file's text: a frontmatter field, a line of its decisions.

use super::lines::Lines;

const FENCE: &str = "---";
const DECISIONS: &str = "## Context / Decisions";

/// `text` with its frontmatter `key` set to `value`: the line replaced, else added last, the
/// frontmatter made when there is none.
pub(super) fn with_field(text: &str, key: &str, value: &str) -> String {
    let mut lines = Lines::of(text);
    let field = format!("{key}: {}", quoted(value));
    if lines.get(0) != Some(FENCE) {
        lines.insert(0, [FENCE.to_owned(), field, FENCE.to_owned()]);
        return lines.text();
    }
    let close = (1..lines.len())
        .find(|&index| lines.get(index) == Some(FENCE))
        .unwrap_or(lines.len());
    let prefix = format!("{key}:");
    match (1..close).find(|&index| {
        lines
            .get(index)
            .is_some_and(|line| line.starts_with(&prefix))
    }) {
        Some(index) => lines.replace(index, field),
        None => lines.insert(close, [field]),
    }
    lines.text()
}

/// `text` with `line` last in its `## Context / Decisions`, none without that section.
pub(super) fn with_decision(text: &str, line: &str) -> Option<String> {
    let mut lines = Lines::of(text);
    let heading = lines.heading(DECISIONS)?;
    lines.append_to_section(heading, line.to_owned());
    Some(lines.text())
}

/// `value` as the task file reads it back: quoted when ` #` would start a comment.
fn quoted(value: &str) -> String {
    if value.contains(" #") {
        format!("\"{value}\"")
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = "---\nissue: 64\nstatus: todo # was draft\n---\n\n## Context / Decisions\n\n- Builds on #61.\n\n## Acceptance criteria\n\n- It works.\n";

    #[test]
    fn a_field_present_is_replaced() {
        assert_eq!(
            with_field(TASK, "status", "canceled"),
            TASK.replace("status: todo # was draft", "status: canceled")
        );
    }

    #[test]
    fn a_field_missing_goes_last_in_the_frontmatter() {
        assert_eq!(
            with_field(TASK, "sprint", "Login refacto"),
            TASK.replace("---\n\n", "sprint: Login refacto\n---\n\n")
        );
    }

    #[test]
    fn a_value_with_a_hash_is_quoted() {
        assert!(with_field(TASK, "sprint", "Fix #12").contains("sprint: \"Fix #12\"\n"));
    }

    #[test]
    fn a_file_without_frontmatter_gets_one() {
        assert_eq!(
            with_field("## Context / Decisions\n", "status", "canceled"),
            "---\nstatus: canceled\n---\n## Context / Decisions\n"
        );
    }

    #[test]
    fn a_decision_goes_last_in_its_section() {
        assert_eq!(
            with_decision(TASK, "- Canceled 2026-12-07 : doublon"),
            Some(TASK.replace(
                "- Builds on #61.\n",
                "- Builds on #61.\n- Canceled 2026-12-07 : doublon\n"
            ))
        );
    }

    #[test]
    fn a_decision_ends_a_last_section() {
        assert_eq!(
            with_decision(
                "## Context / Decisions\n",
                "- Canceled 2026-12-07 : doublon"
            ),
            Some("## Context / Decisions\n\n- Canceled 2026-12-07 : doublon\n".to_owned())
        );
    }

    #[test]
    fn no_decision_without_its_section() {
        assert_eq!(
            with_decision("## Contexte / Décisions\n", "- Canceled"),
            None
        );
    }
}
