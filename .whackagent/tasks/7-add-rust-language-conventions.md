---
issue: 7
status: todo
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

## Review

## Verification

## Feedback
