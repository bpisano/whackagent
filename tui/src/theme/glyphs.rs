//! Glyphs, one terminal column each unless noted.

/// Logo at the left of the nav bar.
pub const LOGO: &str = "(･ᴥ･)";
/// Enter key.
pub const ENTER: &str = "↵";
/// Tab key.
pub const TAB: &str = "⇥";
/// Command key.
pub const COMMAND: &str = "⌘";
/// Control-Z, leaving a conversation. Six columns.
pub const CONTROL_Z: &str = "ctrl+z";
/// Up and down arrow keys, walking a list. Two columns.
pub const UP_DOWN: &str = "↑↓";
/// Shift-Tab, moving the keys across a conversation. Nine columns.
pub const SHIFT_TAB: &str = "shift+tab";
/// Between a text field label and its value.
pub const PROMPT: &str = "›";
/// End of a cut text.
pub const ELLIPSIS: &str = "…";

/// Task waiting for an answer.
pub const QUESTION: &str = "?";
/// Task blocked.
pub const BLOCKED: &str = "✗";
/// Pull request ready to merge (Nerd Font).
pub const PULL_REQUEST: &str = "\u{f418}";
/// Task to close (Nerd Font).
pub const TO_CLOSE: &str = "\u{f407}";
/// Task to test.
pub const TO_TEST: &str = "●";
/// Frames of the spinner, one per tick.
pub const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// Task in progress, first frame of the spinner.
pub const RUNNING: &str = SPINNER[0];
/// Task ready to code.
pub const READY: &str = "○";
/// Idea not yet a task.
pub const IDEA: &str = "✎";
/// Setup of a project offered: a gear, drawn as text.
pub const SETUP: &str = "⚙\u{fe0e}";
/// Plugin update offered.
pub const UPDATE: &str = "↻";
/// Task done: no glyph, its dim title says it.
pub const DONE: &str = " ";
/// Conversation closed, lock kept.
pub const INTERRUPTED: &str = "‖";
/// Held by someone else, or orphan lock.
pub const HELD: &str = "⊗";
/// Work not pushed.
pub const UNPUSHED: &str = "↑";
/// Data kept from a source that failed.
pub const STALE: &str = "!";
/// Blocked by another task, or an autopilot's task blocked. Two columns wide: a row closes the
/// gap after it.
pub const BLOCKER: &str = "⛔";
/// Blocker delivered: the task stacks on its branch.
pub const STACKED: &str = "⇡";

/// Top of a sprint bracket, before its name.
pub const SPRINT_TOP: &str = "┌─";
/// Left rail of a sprint bracket.
pub const RAIL: &str = "│";
/// Bottom of a sprint bracket.
pub const SPRINT_END: &str = "└─";
/// Dashed line between the board and a side panel, one per row.
pub const DIVIDER: &str = "┆";
/// Before an agent listed under its session, more agents below.
pub const TREE_BRANCH: &str = "├─";
/// Before the last agent listed under its session.
pub const TREE_LAST: &str = "└─";
/// Each level above a folder of a tree, more rows below that level.
pub const TREE_RAIL: &str = "│  ";
/// Each level above a folder of a tree, that level the last one of its parent.
pub const TREE_SPACE: &str = "   ";
/// A row two levels deep, more rows below it and below its parent.
pub const TREE_RAIL_BRANCH: &str = "│  ├─";
/// The last row two levels deep, more rows below its parent.
pub const TREE_RAIL_LAST: &str = "│  └─";
/// A row two levels deep, more rows below it, its parent the last of its level.
pub const TREE_SPACE_BRANCH: &str = "   ├─";
/// The last row two levels deep, its parent the last of its level.
pub const TREE_SPACE_LAST: &str = "   └─";
/// Adds a project, after the last tab.
pub const ADD_TAB: &str = "+";
/// More on the left: project tabs hidden, the previous hue.
pub const CHEVRON_LEFT: &str = "‹";
/// More on the right: project tabs hidden, the next hue.
pub const CHEVRON_RIGHT: &str = "›";
/// A dot of a project's hue.
pub const SWATCH: &str = "●";
/// A request workspace: Nerd Font `nf-fa-comment`.
pub const REQUEST: &str = "\u{f075}";
/// A workspace grilling a task: Nerd Font `nf-oct-checklist`.
pub const GRILL: &str = "\u{f4a0}";
/// A workspace running an autopilot: Nerd Font `nf-md-robot`.
pub const AUTOPILOT: &str = "\u{f06a9}";
/// A workspace coding tasks: Nerd Font `nf-cod-code`.
pub const WORKSPACE_CODE: &str = "\u{eac4}";
/// Left of a quoted question.
pub const QUOTE: &str = "▎";
/// Before the answer to a question.
pub const ANSWER: &str = "›";
/// A task grilling or coding, in a timeline: still.
pub const IN_PROGRESS: &str = "◐";
/// A task created, in a timeline.
pub const ADDED: &str = "+";
/// A task canceled, in a timeline.
pub const REMOVED: &str = "−";
/// A `/wa-feedback` in a timeline: Nerd Font `nf-md-sync`.
pub const FEEDBACK: &str = "\u{f04e6}";
/// A `/wa-close`, or a pull request merged, in a timeline: Nerd Font
/// `nf-oct-git_pull_request`.
pub const CLOSE: &str = "\u{f407}";
/// A task done, in a timeline.
pub const FINISHED: &str = "✓";
/// Between the state a task left and the one it took.
pub const STATE_ARROW: &str = "→";

/// A folded section.
pub const FOLDED: &str = "▸";
/// An unfolded section.
pub const UNFOLDED: &str = "▾";

/// Filled progress cell.
pub const PROGRESS_DONE: &str = "█";
/// Empty progress cell.
pub const PROGRESS_LEFT: &str = "░";
/// Plan step done, one cell of a task row's bar.
pub const PLAN_DONE: &str = "▰";
/// Plan step left, one cell of a task row's bar.
pub const PLAN_LEFT: &str = "▱";
/// Before the running plan step.
pub const PLAN_CURRENT: &str = "▸";
/// Between a done count and its total.
pub const FRACTION: &str = "/";

/// Frames of a conversation at work, dots growing like a chat's typing mark. The first is a full
/// stop: a middle dot sits higher than the other two.
pub const THINKING: [&str; 3] = [".", "‥", "…"];
/// Ticks each thinking frame stays: slower than the spinner, read as a pause.
const THINKING_TICKS: usize = 4;

/// The thinking frame shown at tick `frame`.
#[must_use]
pub const fn thinking(frame: usize) -> &'static str {
    THINKING[(frame / THINKING_TICKS) % THINKING.len()]
}

/// The spinner frame shown at tick `frame`.
#[must_use]
pub const fn spinner(frame: usize) -> &'static str {
    SPINNER[frame % SPINNER.len()]
}
