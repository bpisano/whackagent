---
issue: 201
status: todo
wiki:
note: "Fixes from #148, #150, #155 made on the local test branch sprint/inbox-test (copies on sprint/context-diet-test), never merged to main. Absorbs #200."
created: 2026-12-12
---

## Context / Decisions

> si je fais x sur le dernier thread de l'inbox, ça doit pas remonter tout en haut, ça doit me mettre sur le nouveau dernier. Comme ça je peux enchainer x sur les dernier pour tout archiver

- Six fix commits from the 2026-12-09 test round only live on local branches `sprint/inbox-test` and `sprint/context-diet-test`. The sprint merged without them (#198).
- Already on main, reworked: #159, #160, #161 feats, `{` `}` thread jumps (`ecb0a41c`). Not in scope.
- Main moved a lot since: 5 of 6 commits conflict. Redo each behavior on today's code, using the old commit as reference (diff + tests), not a blind cherry-pick.
- Source commits (read them with `git show <sha>`):
  - `35b041ab` #148: `x` keeps the cursor on the next thread. Applies clean.
  - `74d16e02` #155: tasks selectable in the inbox.
  - `94bd12dc` + `a881d9e1` #155: ⇥ sends the step into the thread's own conversation, once Claude is ready.
  - `720bdd01` #150: one history entry per command run.
  - `3c2fa69d` #148: render snapshots. Regenerate, don't port.
- ⇥ in a thread: the #155 behavior wins over main's `59bbd479` (today it launches a new conversation via `board::run_next`). Decided in grill: `59bbd479` was coded without seeing the lost fixes.
- Cursor after `x`: next thread below still listed; none → nearest row above; never the `Récents` header when a thread is left below. Same rule with several picked threads, from the row under the cursor.
- Process gap (test-branch fixes not reaching task branches) is a separate concern, not this task.

## Acceptance criteria

- Threads A, B, C in the inbox, cursor on B, `x` → cursor on C.
- Cursor on C (last), `x` → cursor on B; `x` again → A. Archiving from the bottom never jumps to the top.
- A and C picked, cursor on C, `x` → both archived, cursor on B.
- In the inbox, ↑↓ stop on each thread's tasks; space picks them; ⇥ runs the board's next step on them; ↵ opens the task's conversation.
- In a thread, ⇥ sends the next step's command into this thread's conversation; no new conversation opens.
- In a thread, ⇥ shows only once Claude's turn ended with nothing asked, and only for a step that runs as one command.
- ⇥ on an inbox task (or picked tasks) opens that task's thread and types the command there once Claude is ready.
- Command can't be sent → the nav bar says why, tasks don't show as launched.
- Picking or moving over tasks in the inbox or a thread's panel never changes the board's project.
- A session that ran `/wa-feedback` three times shows three history entries, each with its request and the tasks it moved.
- `cargo test` green in `tui/`, render snapshots regenerated.

## Implementation

## Review

## Verification

## Feedback
