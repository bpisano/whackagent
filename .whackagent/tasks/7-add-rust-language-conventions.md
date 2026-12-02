---
issue: 7
status: to-test
wiki: [[architecture]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

- `conventions/language/rust/`, mirror of `swift/`:
  - `style.md`: naming, modules by feature, errors (thiserror in libs, anyhow at edges), `///` on public API, clippy pedantic as reference.
  - `elegance.md`: idioms, ownership over clone, iterators, enums over bool flags, no `unwrap`/`expect` outside tests and proven invariants.
  - `testing.md`: unit tests in `#[cfg(test)]`, integration in `tests/`, ratatui snapshot tests via `TestBackend`.
  - `ui.md`: ratatui side of trait `ui`: components as `Widget`/`StatefulWidget`, pure render from props, theme tokens, no global state.
- `/wa-setup` detects Rust from `Cargo.toml`.
- Each file within the reference/ module budget style (≤ ~600 words), ❌/✅ examples short.

## Acceptance criteria

- `/wa-setup` in a repo with `Cargo.toml` detects `rust` and copies the four files.
- Each rule has a one-line ❌/✅ Rust example.
- `scripts/lint-skills` green.

## Implementation

stacked on: wa/6-change-conventions-to-traits @ a3eb995

- New `conventions/language/rust/`: `style.md` (naming, modules by feature, thiserror / anyhow, `///` + public_doc, tracing, clippy pedantic in `[lints]`), `elegance.md` (ownership, iterators, enums over flags, no unwrap outside proven invariants, newtypes), `testing.md` (`#[cfg(test)]`, `tests/`, TestBackend + insta snapshots), `ui.md` (ratatui: Widget / StatefulWidget, pure render, Msg + update, theme tokens, no global state). Each rule with a ❌/✅ example, ≤ 600 words.
- Detection already in wa-setup (`Cargo.toml` → rust); Combination copies `ui.md` with trait `ui`. No change elsewhere.
- No `lint:` tags: no clippy template yet.
- Proof: `scripts/lint-skills` ✅.

## Review

## Verification

manual validation — not run by agent

## Feedback
