---
issue: 185
status: to-close
wiki: [[tui]]
note: "Centraliser le comportement des listes : scroll et saut de section avec { et }. L'historique d'un thread ne scrolle pas comme le reste. Toute la partie droite d'une conv (tâches + historique) = une seule scroll view, les tâches scrollent avec."
created: 2026-12-10
---

## Context / Decisions

> Centraliser le comportement des listes : scroll et saut de section avec { et }. L'historique d'un thread ne scrolle pas comme le reste. Toute la partie droite d'une conv (tâches + historique) = une seule scroll view, les tâches scrollent avec.

- Today: board = `Viewport` + `Scroll` (`components/viewport.rs`, `components/scroll.rs`), `{`/`}` coded in `screens/board.rs:72`. Inbox = `Scroll`, `{`/`}` recoded in `screens/inbox.rs:148`. Thread panel: tasks pinned at the top, history scrolled by its own `HistoryLine::first_shown` (`screens/thread_history.rs:58`), no `{`/`}`.
- One shared list component in `components/`, used by the board, the inbox and the thread panel: takes a page of lines, owns scrolling (`Viewport` + `Scroll`, cursor kept off the edges), ↑↓ and `{`/`}`. Screens only build the page and say which lines the cursor can stand on.
- Section = a block of lines between blank lines, like a vim paragraph. Found from the blank lines of the page: no screen declares sections.
- `}` → first selectable line of the next block. `{` → first selectable line of the current block; already there → first of the previous block. Cursor never lands on a blank line.
- Thread panel = one page: tasks, then the history. It scrolls as one, tasks included. Blocks there: the tasks, then each history entry.
- Board and inbox keep their look; their `{`/`}` follow the blank-line rule.
- `HistoryLine::first_shown` and the per-screen jump code go away.

### Glossary

| term | meaning |
|---|---|
| Section | block of list lines between two blank lines; `{` and `}` jump between them |

## Acceptance criteria

- In a thread with more tasks and history than fit, ↓ past the tasks scrolls the whole panel: the tasks go up with it.
- In a thread panel, `}` from a task lands on the first history entry; again → the next entry. `{` from the middle of an entry → its first line; again → the previous entry, then the first task.
- On the board, `{`/`}` land on the first task of the previous/next group, as today.
- In the inbox, `{`/`}` move from thread to thread, as today.
- The cursor never stands on a blank line and stays clear of the panel's edges while scrolling, on all three screens.

## Implementation

- `components/list.rs` (new): `List<T>` of `ListLine<T>` (Blank / Text / Row), `ListMove` (Up / Down / SectionUp / SectionDown, `from_key`). Sections from blank lines. `viewport` → Viewport + Scroll keep cursor off edges. 5 unit tests.
- Board: ↑↓ `{` `}` through `ListMove` + `task_list::list`. `row_near` / `section_near` / `Sections::starts` gone. Sprint bracket + plan step lines = Text.
- Inbox: own `{`/`}` (thread to thread), drawn via `List::viewport`. Test `braces_move_from_thread_to_thread`.
- Thread panel: `Conversation` = `StatefulWidget<State = Scroll>`, `ScreenState.thread`. One page: tasks, `HISTORY_GAP`, history. Tests: braces jump tasks ↔ history entries, ↓ past tasks scrolls them away.
- `HistoryLine::first_shown` deleted.
- Scroll follows thread cursor even while Claude has the keys (as before). Long history entry near bottom edge may be cut (standard 2-line padding, like board).
- Cursor stands on history entries only, never on their task lines.
- build ✅ (lint-skills, clippy -D warnings, release build) · tests ✅ 868/869 lib + render 16 + tabs 2. Failing `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on clean base too: unrelated.
- No snapshot changed: board, inbox, thread look unchanged.

## Review

Round `validation` (base `origin/sprint/inbox` @ 33160212):
- 🟡 inbox.rs [elegance] ↑↓ `{` `}` mapped by hand, repeats `ListMove::from_key` → fixed (routed like board)
- 🟡 task_list.rs [structure] two height sources (`list()` vs `Block::height`) → fixed (`Block::lines` single source)
- Round 2: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (verify.mode off).

## Feedback
