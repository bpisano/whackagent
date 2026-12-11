---
issue: 159
status: to-close
wiki: [[tui]], [[glossary]]
note: "PR #140 en conflit → /wa-close #131" must no longer show as a global notice. It's a thread event, not a global event.
created: 2026-12-09
---

## Context / Decisions

> Message 'PR #140 en conflit → /wa-close #131' must no longer show as a global notice. It's an event of a thread, not a global event.

Today the merge pass (`merge_all`, `actions.rs`) folds every held PR into one global notice (`ActionError::SetAside` → `Msg::ActionFailed` → `app.notice`). Each held PR now goes to the thread that deals with it.

- **Conflict, and PRs stacked on it**: the reason travels in the launch args: `/wa-close #131 #133 PR #140 en conflit · PR #141 empilée sur #140`. Leading task refs are already stripped from `CommandRun.request` (`without_tasks`), so the history line of that run shows the reason. `/wa-close` reads it too. No new storage.
- **Refused (`non mergée : <gh reason>`) with a known task** (from its head branch): a stored thread event, new TUI file beside `hidden.json` (`SavedFile` pattern), shown as a history line of the thread: `PR #140 non mergée : <reason>`.
  - Thread = the session whose latest `/wa-close` run touched that task (newest if several).
  - That thread is in Attention in the inbox until the user opens it (`↵`).
- **Global notice only for what has no thread**: Unreached (`non tentée après #m`, no head), Refused with no task or no `/wa-close` session for it, `/wa-close non lancé : …`. Nothing left → no notice.
- Out of scope: sending the relaunched `/wa-close` into the old close thread; any other notice.

Glossary row, to add once the sprint lands (tree dirty today):
`+ Concept · Thread event — line of a thread's history: command run, merged PR, held PR · HistoryEntry`

## Acceptance criteria

- Merge pass with PR #140 (task #131) in conflict: no global notice. A `/wa-close #131 PR #140 en conflit` session starts; its thread history line reads `PR #140 en conflit`.
- Conflict on #140 and #141 stacked on it (task #133): one `/wa-close #131 #133 PR #140 en conflit · PR #141 empilée sur #140`, no global notice.
- PR #140 refused (red checks), task #131 closed earlier by thread T: no global notice; T shows the line `PR #140 non mergée : <gh reason>` and sits in Attention in the inbox.
- Open T → it leaves Attention; quit and relaunch the TUI → the line is still in T's history, T not back in Attention.
- PR refused with no `/wa-close` thread for its task → global notice as today.
- PR not tried after a lookup failure, or `/wa-close` failed to start → global notice as today.

## Implementation

- Merged origin/sprint/inbox (33160212) into the task branch first: it was cut from an old sprint/inbox (PR #144).
- `Launch::Close` carries the reason of the conflict and of the PRs stacked on it: `/wa-close #131,#133 PR #140 en conflit · PR #141 empilée sur #140`. `without_tasks` strips comma-joined refs. The `/wa-close` history row shows the request.
- `SetAside` keeps the task of a refused PR (`task`, `close`). `ActionError::notes()` → `Vec<StepNote>`, `Msg::StepFailed.why` is that list. `App::step_failed` sends each held PR to its thread, the rest to the notice. Empty → no notice.
- Thread = newest link to the task from a root `/wa-close` session (`HeldPr::thread_in`).
- Store `~/.cache/whackagent/thread-events.json` (`ThreadEventsFile`, `SavedFile`). `Msg::OpenSession` marks the thread's events seen. Main saves the file on `Flow::Open` while events exist.
- `ThreadLevel::of` keeps a thread with an unseen event in Attention. `HistoryEntry::history` shows `✗ PR #140 non mergée : <reason>`.
- Glossary row left for the sprint landing, as the task says.

## Review

Round `validation` (base `origin/sprint/inbox` @ 33160212):
- 🟡 main.rs [elegance] thread-events.json rewritten on every open → fixed (save only when `see` changed)
- 🟡 thread_events.rs [correctness] events never pruned → fixed (dropped past `RECENTS_KEPT` on add)
- 🟡 thread_events.rs [elegance] `CLOSE` duplicated → fixed (`domain::CLOSE`)
- 🟡 actions.rs [style] doc line > 100 cols → fixed
- 🟡 thread_events.rs tests [style] import order → fixed
- Round 2: 🟡 [correctness] pruning by event age, live thread past 7 days loses its line → accepted, said in `add` doc · 🟡 [style] `FEEDBACK` doc → fixed
- Round 3: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

- Build: lint-skills, clippy -D warnings, release build green.
- Tests: 871 passed. 1 failed: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, same failure on the untouched base.
- New tests: merge-pass notes, close reason in launch, comma refs, thread pick, seen state, file round-trip, Attention until seen, held-PR history line, app routing.
- No runtime check: verify off.

## Feedback
