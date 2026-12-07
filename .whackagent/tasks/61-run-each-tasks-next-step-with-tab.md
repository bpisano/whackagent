---
issue: 61
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-06. Tab replaces n idée, g griller, a autopilot, c close; n opens a new conversation.
created: 2026-12-06
---

## Context / Decisions

> on va refacto un peu les commandes possibles dans un projet : plus de idée, grill, autopilot. On va tout factoriser avec la touche tab. Tab lance toujours l'étape suivante. Tab peut même merger une pr avec GH. n ne devient plus idée mais nouvelle conversation (notre textfield est pas aussi bien que celui de claude, on peut pas paste des images). Sélection mixte avec plusieurs todo → autopilot sur les todo, un seul todo → wa-code.

- **Tab = next step**, on the picked tasks, else the cursor's task. Per state:
  - `draft` → `/wa-task <n>`, one background session per draft (grill is interactive).
  - `todo` → one task `/wa-code <n>`; several `/wa-autopilot <n,n>`.
  - `to-test` → one `/wa-close <n,n>` over the list.
  - `to-close` → `board`: merge its PR (`gh pr merge <pr> --merge`). `files`: `/wa-close` with the `to-test` group.
  - `coding`, `grilling`, `done`, `canceled` → skipped. Nothing left → Tab does nothing.
- **Mixed selection** → one launch per group, as above, all at once.
- **Merge** always confirmed first, in the bottom field like `R` libérer. Confirm lists the whole plan when the batch also launches sessions:
  ```
  Lancer :
    /wa-autopilot #42,#43
    /wa-close #44
  Merger PR #57 puis #58 ?
  ↵ go   esc annuler
  ```
  - No merge in the batch → no confirm, everything starts.
  - Merge commit, never squash (stacked PRs above would break). Stacked PRs bottom-up (blocker first). First failure (red checks, conflict, not mergeable) → message with `gh`'s reason, the rest not merged. Board refresh after.
- **Keys removed**: `n` idée (+ `Purpose::Idea` field, `Action::Draft`), `g`, `a`, `c` (`Action::Grill`, `Autopilot`, `Close` folded into the Tab plan). `s`, `x`, `R`, `space`, `esc` stay. Tab inside an open text field still completes.
- **`n` = new conversation**: `claude --bg` with no prompt in the project root, opened embedded right away (as `↵` on a task with no session), listed under Agents. Not linked to any task.
- **Footer label follows the target**: `tab griller` / `tab coder` / `tab autopilot` / `tab close` / `tab merger`; mixed selection → `tab suivant · <count>`; absent when nothing to run. `n conversation` replaces `n idée`. Help screen updated.
- Where: Tab plan = pure domain function (tasks + backend → launches + merges), under `domain/`; `Action` gets the plan; merge runs through the runner (`gh`), like the other actions. Key handling in `screens/board.rs`, labels in `screens/board/footer.rs`.

## Acceptance criteria

- Cursor on a `todo` task, Tab → one background `/wa-code #n` session starts, row spins.
- Cursor on a `to-test` task, Tab → `/wa-close #n` starts.
- Cursor on a `draft`, Tab → `/wa-task #n` starts.
- Picked 2 `todo` + 1 `to-test` → Tab starts `/wa-autopilot #a,#b` and `/wa-close #c`, no confirm.
- Picked 1 `todo` + 1 `coding` → Tab starts `/wa-code` on the `todo` only.
- Cursor on a `to-close` task with PR #57 → Tab shows `Merger PR #57 ?`; `esc` → nothing runs; `↵` → `gh pr merge 57 --merge` runs, board refreshes.
- Picked `to-close` #41 (PR #57) and #42 stacked on it (PR #58) → confirm says `#57 puis #58`, merges in that order; #57 failing → #58 not merged, message says why.
- Cursor on a `coding` / `done` task → no Tab label in the footer, Tab does nothing.
- Footer shows `tab coder` on `todo`, `tab close` on `to-test`, `tab merger` on `to-close`, `tab suivant · 3` on a mixed selection of 3.
- `n` → a new Claude conversation opens embedded in the TUI, no text field; it shows under Agents.
- `g`, `a`, `c` do nothing; help and footer no longer list them.
- `cargo test`, clippy pedantic green; snapshots updated.

## Implementation

- `domain/next_step.rs` (new): `NextStep::of(tasks, backend)` → launches (grill / code / autopilot / close) + merges ordered blocker first (`blockers` via `TaskKey::from_stem`, cycle → board order), `label()`, `task_count()`. In-progress tasks skipped. Board `to-close` without an open PR joins the close list.
- `actions`: `Action::Next(NextStep)` replaces Autopilot / Grill / Draft / Close. Launches via `launch()`, then `gh pr merge <n> --merge` in order, stop at first failure → `ActionError::Merge` "PR #57 non mergée : <gh>". Job returned for a single launch only.
- `app`: `Purpose::Idea` gone, `Purpose::Next` confirm (shown over several lines). `Msg::NewConversation` → `SessionTarget::Start` unlinked, `Subject::New` ("nouvelle conversation").
- `screens/board.rs`: Tab → plan of targets; merge → confirm, else act; nothing → none. `n` → new conversation. `g`, `a`, `c` removed. Footer `⇥ <label>` / `⇥ suivant · N`, `n conversation`.
- `main.rs`: board refresh after a board action even when it fails (partial merge).
- Build: lint-skills + clippy pedantic + release build green. `cargo test`: 569 lib + 12 render + 1, 0 failed. 2 new snapshots, 18 updated (footer + empty-state wording only).

## Review

round validation · base 7e607b8 · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · autofix 3 rounds, cap reached

Fixed by autofix:
- 🔴 actions.rs — stacked PR merged into its blocker branch → retarget onto the blocker's base before merge
- 🟠 actions.rs — blocker merged before the run left a stale base → `live_base` walks down merged task branches
- 🔴 actions.rs — `live_base` walked long-lived bases (`develop` → `main`) → follows only `branch.prefix` bases
- 🟡 board.rs — tautological Tab test → asserts `/wa-close #194,#120`
- 🟡 footer.rs — placeholder `NEXT` shortcut → `enum Slot`
- 🟡 actions.rs, screens.rs, board.rs — doc wrap, duplicated fixture, inline paths, `in_state` doc

Open:
1. 🟡 actions.rs:195 — [correctness] `branch.prefix: ""` → `starts_with("")` always true, long-lived bases walked again → empty prefix = never walk down
2. 🟡 actions.rs:190 — [elegance] `(prefix, landed)` tuple param → two separate params

BEHAVIOR: Tab merging a stacked PR lands it on the branch its blocker merged into (usually main), even when the blocker was merged earlier. A PR based on main, develop or a sprint branch merges there as is.

round validation 2 · base 7e607b8 · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · autofix 2 rounds · clean

Previous open: 1 → not reachable (`bare()` turns empty prefix into None, falls back to `wa/`) · 2 → fixed.

Fixed by autofix:
- 🟠 actions.rs — gh PR plumbing → `sources::PullRequests` (`branches`, `merged_base`, `retarget`, `merge`, `PrBranches`)
- 🟡 actions.rs — `live_base` takes `prefix`, `landed` as two params
- 🟡 pull_requests.rs — `#[serde(rename_all = "camelCase")]`
- 🟡 actions.rs, next_step.rs — `STACK_DEPTH`, `MERGE_LABEL` moved to top, doc added
- dropped: job kept on refused merge (`Ran` type) → reverted, nothing reads a `Next` job

## Verification

round 1: manual validation — not run by agent · run: yours
