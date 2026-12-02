---
issue: 9
status: todo
wiki: [[tui]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

> Raw idea: the Rust TUI is a quick prototype from vanilla Claude. It's a conversation manager: reads Claude/whackagent conversations tied to tasks. Very light UI to go fast, see at a glance what needs me, better than iTerm tabs when working on several things. Recode a second TUI; the prototype is legacy, only a functional base. Clean, real components.

- Prototype moves to `tui-legacy/`, gitignored, reference only (agents read it by absolute path: `/Users/bpisano/Dev/Claude/Plugins/whackagent/tui-legacy`). Deleted when the TUI sprint closes.
- New crate in `tui/`, ratatui + crossterm. Traits `cli` + `ui`: follows `project/ui.md`, `language/rust/*`.
- Tree by role: `theme/` (tokens: colors, icons, spacing), `components/` (tab, row, sprint bracket, badge, link, text field, toolbar, progress), `screens/` (board, agents, help), `domain/` (Task, Session, Project), `sources/`, `actions/`. `main.rs` = loop + terminal only.
- Components pure: props in, `Widget` out; events out via messages, no state inside.
- Enter glyph: `↵` (one column), never `⏎`.
- Layout and look from the validated `/wa-proto` (link added once validated).
- `--render WxH [project]` kept for tests: renders a screen to text.
- State glyphs, one column each: `‖` interrupted, `⊗` held by someone else or orphan lock, `↑` unpushed. Emoji take 2 columns in iTerm: never.
- Text field component: no background on the text, block caret. Line editing, both terminal forms: `⌘⌫` (`^U`) clear to start, `⌥⌫` (`ESC DEL`, `^W`) delete word, `⌥⌦` delete next word, `⌥←→` (`ESC b` / `ESC f`) jump word, `⌘←→` (`^A` / `^E`) start / end, `←→` move.

## Acceptance criteria

- `cargo build --release` green, `cargo clippy` clean, `cargo test` green.
- Every component has a `TestBackend` snapshot test.
- No color or glyph literal outside `theme/`.
- `--render 120x30` prints the empty board with the nav bar and footer from the proto.
- Legacy in `tui-legacy/`, ignored by git.
- Text field: one test per editing shortcut, each in both forms (`⌘⌫` and `^U`…).

## Implementation

## Review

## Verification

## Feedback
