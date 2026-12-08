---
issue: 120
status: to-close
wiki: [[tui]]
note: "si je fais tab sur une tache en draft, ca doit m'ouvrir direct la conversation avec le wa-task deja mis"
created: 2026-12-08
---

## Context / Decisions

> si je fais tab sur une tache en draft, ca doit m'ouvrir direct la conversation avec le wa-task deja mis

- Today `⇥` on a draft runs `claude --bg /wa-task #n` hidden: the user must find the session to answer the grill.
- New: when the only launch of a `⇥` is one grill, start `/wa-task #n` and open its conversation embedded, like `↵`.
  - Cursor on a draft, or a selection whose only launch is that grill.
  - Several drafts, or a draft mixed with other launches (code, autopilot, close, merge) → unchanged, all in the background.
- Always a new session running `/wa-task #n`, even when the draft already has a linked session (e.g. opened with `↵` before). The old one stays in the agents panel.
- Path: reuse the `↵` open flow. `SessionTarget::Start` gains an optional first prompt (`tui/src/domain/session_target.rs`), passed to `claude --bg` (`actions/background.rs`). `job_link` in `main.rs` links the job to the task as for `↵`.
- Row still spins draft → grilling (Tab launch), same timeout and restore on failure.
- `todo` → `/wa-code`, `to-test` / `to-close` → `/wa-close`: unchanged, background.

## Acceptance criteria

- Cursor on draft `#12`, `⇥` → conversation opens in the TUI, running `claude --bg --settings … /wa-task #12`, then attached.
- Draft `#12` with a linked session, `⇥` → new `/wa-task #12` session opens, not the old one.
- Selection of drafts `#12`, `#13`, `⇥` → two background `/wa-task` sessions, board stays.
- Selection of draft `#12` + todo `#13`, `⇥` → `/wa-task #12` and `/wa-code #13` in the background, board stays.
- `⇥` on todo `#13` → `/wa-code #13` in the background, as before.
- `claude --bg` fails on a draft `⇥` → notice, back to the board, row back to draft.
- `ctrl+z` out of the grill, then `↵` on the row → same grill session reattached.

## Implementation

- `domain/session_target.rs`: `SessionTarget::Start { cwd, prompt: Option<String> }`.
- `actions/open_session.rs`: `Start` with prompt → `background::start(prompt)`, none → `start_idle`.
- `domain/next_step.rs`: `NextStep::lone_grill()` → draft when the step is one `Launch::Grill`, no merges.
- `app.rs`: `act` spins the row as before; lone grill → `open_grill` (`Start` + `/wa-task #n`, `enter_conversation`, `Flow::Open`). `open_failed`: notice, back to board, a prompted `Start` ends its launch → row back to draft.
- `main.rs` `job_link`: `Start { cwd, .. }`, links to `conversation_task()`.
- Tests: app (`tab_on_a_draft_opens_its_grill_in_a_new_conversation`, `…_with_a_session_still_opens_a_new_grill`, `a_grill_that_fails_to_start_puts_the_draft_back_with_a_notice`, `a_grill_left_reopens_its_session`), actions (lone draft opens, picked drafts and draft + todo stay background), open_session.
- Build + clippy green. Tests 803 ✅, 1 ❌ pre-existing `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`.
- Autopilot 2026-12-08.

## Review

- round validation (2026-12-08, base 56c4440, head e4f6bcf): 1 🟡 [style] app.rs:1105 full path `crate::domain::Launch::Grill` → autofix: imported `Launch as SkillLaunch` (app.rs has private `enum Launch`). Re-verify ✅ clean. LENSES style ✓ elegance ✓ structure ✓ correctness ✓. clippy ✅, tests 803 ✅ 1 ❌ pre-existing; `a_pushed_delivery_shows_at_once_and_survives_a_restart` flaky once, unrelated.

## Verification

manual validation — not run by agent (verify.mode off)

## Feedback
