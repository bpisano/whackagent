---
issue: 74
status: to-close
wiki: [[tui]]
note: "lorsque je fais tab sur des taches, je veux direct que ça passe en in-progress avec le progress indicator. Sinon il y a un manque de feedback, le temps que l'agent démarre et prenne les taches c'est trop long on dirait qu'il se passe rien"
created: 2026-12-07
---

## Context / Decisions

> lorsque je fais tab sur des taches, je veux direct que ça passe en in-progress avec le progress indicator. Sinon il y a un manque de feedback, le temps que l'agent démarre et prenne les taches c'est trop long on dirait qu'il se passe rien

- Today Tab (`screens/board.rs` → `Action::Next`) runs `claude --bg` and the row changes only once the agent claims its lock: seconds of nothing.
- On Tab, the TUI marks every task of the `NextStep` as launched, at once, before the action runs. Display only: nothing written to the board.
- Where the row goes while launched, matching where the real data will put it, so nothing jumps:
  - `draft` (grill) → Grilling section, spinner.
  - `todo` (code, autopilot) → Coding section, spinner.
  - `to-test` / `to-close` (close, merge) → spinner in place: no in-progress section for them.
- A launched task counts as in progress (`Task::is_in_progress`): a second Tab doesn't launch it again.
- Launched mark ends when, per task:
  - the sync shows it `grilling` / `coding`, held here (`Mark::Working`), or past its step (merge → `done`) → real data takes over;
  - the action fails (`Msg::ActionFailed`) → back to its real state, notice shown as today;
  - 2 min pass with neither → back to its real state (agent stuck on a question before claiming, close without a lock).
- Out: tracking each launch's job id (`Actions::next` returns one job only), any board write.

## Acceptance criteria

- Tab on a `todo` task → same frame, row in the Coding section with a spinner.
- Tab on a `draft` → same frame, row in Grilling with a spinner.
- Tab on a `to-test` selection → each row spins in place, sections unchanged.
- Tab again on a launched task → no second launch (no request).
- Launch fails → rows back to their states, error notice shown.
- Sync shows the task `coding` (or locked here) → row stays put, spinner on, no flicker.
- 2 min without confirmation → row back to its real state.
- Snapshot / unit tests cover each case above.

## Implementation

- `domain/launched.rs` (new) — `Launched { at, real }`: `shown()` draft → Grilling, todo → Coding, to-test / to-close keep state; always `mark = Mark::Working`. So `Task::is_in_progress`, sections, spinner, `NextStep::of` (second Tab finds no step) work unchanged.
- `app.rs` — `launched: BTreeMap<(root, TaskKey), Launched>`, set on Tab before the action (`launch(root, step, now)`). Ends: sync shows the task in progress, in another state, or gone (`set_projects(projects, now)`, else shown version re-applied: no flicker); 2 min (`App::tick(now)` and on sync); failure (`Msg::StepFailed { root, step, why }`: notice + restore that step's tasks only). Clock injected. Tick / StepFailed moved into `App::tick` / `App::step_failed` (clippy 100-line limit).
- `main.rs` — `act()` sends `StepFailed` for a failed `Action::Next`, `ActionFailed` otherwise.
- `domain/next_step.rs` — `NextStep::moves(&Task)` (launch names it or merges its PR); `Launch::tasks()` public, `task_count` uses it.
- Merge steps: merged tasks spin in place too.
- Tests: app.rs units (instant spinner, failure restore + notice, sync before claim keeps spinner, `coding` sync / lock here hand off, 2 min expiry by tick and by sync), launched.rs, next_step.rs `moves`, actions.rs second Tab → no request; render snapshots: todo in Coding, draft in Grilling, to-test spin in place.
- main merged in after #65 (toolbar slimmed): only the 3 launched snapshots' toolbar line moved.
- Proof: lint-skills + clippy `-D warnings` + release build green; `cargo test` 592 lib + 15 render + rest green after merging main.
- main merged in after #72 (agent hiding) and #64: `set_projects` takes `now` and returns `Flow` (hidden sessions save); 3 launched snapshots take main's toolbar line. 646 lib + 15 render tests green.

## Review

### validation · 2026-12-07

- at: 7305944
- round 1: 🟠 app.rs:1746 [style] unreachable!() dodges unwrap_used → fixed · 🟡 launched.rs:50 [correctness] SystemTime timeout → Instant, fixed (autofix)
- round 2: ✅ review clean · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
