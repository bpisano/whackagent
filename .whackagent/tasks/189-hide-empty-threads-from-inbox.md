---
issue: 189
status: to-close
wiki: [[tui]]
note: "Les conversations qui n'ont aucun message doivent être supprimées de l'inbox (souvent des miss clicks)."
created: 2026-12-11
---

## Context / Decisions

> Les conversations qui n'ont aucun message doivent être supprimées de l'inbox (souvent des miss clicks).

- Case: the user presses `n` (new request), then closes the conversation without sending anything. The inbox keeps a row with only the folder name as title (`project … project`).
- Empty = the user sent no message at all. A session with a typed command and no reply from Claude is not empty: it stays.
- Closing the conversation only detaches `claude attach`, the background job keeps running (`tui/src/app.rs`, close keeps the job). On close of an empty request: stop its job too, so no Claude process lingers.
- The thread then leaves the inbox: not listed live, not listed as ended.
- No undo, no confirm: nothing was sent, nothing is lost.
- Out of scope: empty sessions started outside the TUI, `/wa-code` sessions abandoned before a reply.

## Acceptance criteria

- `n`, then close the conversation without typing → no new row in the inbox, now or after the next sync.
- After that close, no Claude process for that session is left running (`ps`).
- `n`, send `hello`, close → the thread stays in the inbox and its job keeps running.
- An existing thread reopened and closed without a new message stays in the inbox.

## Review

### validation · 2026-12-11

- round 1: 🟠 dropped jobs in memory only (back after restart) · 🟡 single `new_request` slot leaked a job on `n`, leave, `n` · 🟡 `match` on Option · 🟡 unrelated reformat in main.rs → fixed
- round 2: 🟡 request left then other conversation opened leaked its job · 🟡 rustfmt → fixed
- round 3: 🟡 failed `n` stayed pending, later stopped a wrong job → fixed
- clean. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓
