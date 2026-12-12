---
issue: 200
status: todo
wiki:
note: "si je fais x sur le dernier thread de l'inbox, ça doit pas remonter tout en haut, ça doit me mettre sur le nouveau dernier. Comme ça je peux enchainer x sur les dernier pour tout archiver"
created: 2026-12-12
---

## Context / Decisions

> si je fais x sur le dernier thread de l'inbox, ça doit pas remonter tout en haut, ça doit me mettre sur le nouveau dernier. Comme ça je peux enchainer x sur les dernier pour tout archiver

- Bug: after `x`, the archived row leaves the list and `Inbox::cursor` falls back to `rows.first()` (`tui/src/screens/inbox.rs`). Cursor jumps to the top.
- Already fixed once: `35b041ab fix(#148): x keeps the cursor on the next thread`. It only landed on `sprint/inbox-test`, never on main. Cherry-pick on `origin/main` applies with no conflict.
- Scope: port that commit to main. No new design.
- Rule (kept from `35b041ab`):
  - Cursor goes to the next thread below that stays listed.
  - None below → the nearest row above that stays listed.
  - Never the `Récents` header when a thread is left below.
  - Several picked threads (`space` then `x`): same rule, from the row under the cursor.
- How it's carried: `Msg::HideSessions(ids, next)`, the inbox computes `next`, `App::hide_sessions` sets `panel_cursor`.

## Acceptance criteria

- Threads A, B, C in the inbox, cursor on B, `x` → B archived, cursor on C.
- Cursor on C (last), `x` → C archived, cursor on B. `x` again → cursor on A. Keep pressing `x` → the inbox empties from the bottom, cursor never jumps to the top.
- A and C picked with `space`, cursor on C, `x` → both archived, cursor on B.
- `cargo test` green in `tui/`, both tests from `35b041ab` present (`x_puts_the_cursor_on_the_thread_below`, `x_on_the_last_thread_puts_the_cursor_on_the_one_above`).

## Implementation

## Review

## Verification

## Feedback
