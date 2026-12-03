---
issue: 9
status: to-close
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

- New crate `tui/` (lib + bin `whackagent`), ratatui 0.29 + crossterm, edition 2024.
- `theme/` (colors, glyphs, spacing, styles, tone): every color, glyph, style. Components take a `Tone`, never a color. Project color = hash of its name.
- `components/`: tab, row, sprint_bracket, badge, link (OSC 8 string), text_field (+ edit, input), toolbar, progress, nav_bar, empty_state, dialog. Pure, props in.
- `screens/`: board (empty state, nav bar, footer), help (legend overlay). `app.rs`: `App`, `Msg`, `update`. `main.rs`: terminal + loop only.
- `domain/`: `Project`, `Task`, `Session` (minimal). No `sources/` / `actions/` yet (#10).
- `--render WxH [project]` → screen as text on stdout.
- Strict linter: `[lints]` in `tui/Cargo.toml`, clippy `all` + `pedantic` deny, `unwrap_used` deny, `unsafe_code` forbid. No `#[allow]`. Config: `lint.tool: clippy`, build runs clippy `-D warnings`.
- No `mod.rs` (rust style), `theme.rs` + `theme/` instead.
- Keys now: `?` help, `Esc` close, `q` / `^C` quit. Text field built + tested, not wired yet. OSC 8 reprint after frame: not yet (#11).
- Glossary: Task's Code is `Item` (legacy). New code uses `Task` per Decisions → glossary row to update.
- Proof: clippy clean, build ✅, `cargo test` 74 passed (snapshot per component and state, one test per text field shortcut in both forms, `tests/render.rs` board + help at 120x30).

## Review

### validation · 2026-12-03

Scope `sprint/tui..wa/9`. Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓. 9 minor, 0 blocking.
- Fixed later in stack (#10–#13): footer keys not wired yet, `Session`/`Task` unused yet, help picks state tones (→ `screens/state_badge.rs`).
- Fixed at the top of the stack (user call: no stack rebase), lands with #13: `? aide` dropped from narrow footers, `row::fit` counts chars not cells, OSC 8 link without control-char strip, `Shortcut` and `Toolbar` in one file, text field `Vec<char>` splits combining marks.
- Glossary Task row Code `Item` → `Task`: done (conventions).
- Feedback fixes from sprint testing: all on top of stack (#13 branch), the TUI was tested as one test branch.

## Verification

manual validation — not run by agent (`verify.mode: off`). `--render 120x30` prints the empty board with nav bar and footer.

## Feedback
