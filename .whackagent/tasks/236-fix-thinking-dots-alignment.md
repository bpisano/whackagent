---
issue: 236
status: to-close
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

- Files: `tui/src/theme/glyphs.rs`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap`
- Build: ✅ wa check green
- 3 render snapshots updated, only the first dot changed. verify.mode off: no runtime check, build + tests are the proof.

## Review

validation · 2026-12-29

✅ review clean

diff: e595611a0173

## Verification

- Conversation at work → icon cycles `.`, `‥`, `…`, same bottom line: met in code, first frame of `THINKING` is now a full stop (baseline). Alignment on screen not looked at.
- Dots never jump up when the cycle restarts: met in code, restart frame is the full stop. Not looked at on screen.
- Idle conversation → usual icon, no dots: unchanged, covered by existing test `a_conversation_at_work_shows_growing_dots_instead_of_its_icon`.

## Feedback
