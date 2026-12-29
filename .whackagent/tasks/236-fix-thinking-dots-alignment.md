---
issue: 236
status: todo
wiki: "[[tui]]"
note: "solo dot of the running conversation animation is centered, the others sit at the bottom"
created: 2026-12-29
---

## Context / Decisions

- Where: inbox row of a conversation at work, `THINKING` in `tui/src/theme/glyphs.rs`.
- Cause: first frame `·` (U+00B7) is vertically centered. `‥` and `…` sit on the baseline.
- Fix: first frame → `.` (full stop, baseline, in every font).
- Same rhythm (`THINKING_TICKS`), color, other two frames.
- Code only on `sprint/workspaces`, not on `main` → sprint Workspaces.
- Out of scope: other uses of `·`, the braille spinner.

## Acceptance criteria

- [ ] Conversation at work in the inbox → icon cycles `.`, `‥`, `…`, all dots on the same bottom line.
- [ ] The dots never jump up when the cycle restarts.
- [ ] Idle conversation → its usual icon, no dots.

## Implementation

## Review

## Verification

## Feedback
