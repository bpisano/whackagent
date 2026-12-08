---
issue: 109
status: to-close
wiki: [[tui]]
note: lorsque j'ai un agent en attente d'une réponse, le point d'interrogation doit clignoter
created: 2026-12-08
---

## Context / Decisions

> lorsque j'ai un agent en attente d'une réponse, le point d'interrogation doit clignoter

- The `?` of a session waiting for an answer is easy to miss among spinners. It pulses so the eye catches it.
- Style: pulse. The color moves between the question color and a dimmed one, one step per animation tick (100 ms), on a cosine curve.
- Speed: one full cycle every 1 s (10 ticks).
- Where it pulses: every `?` backed by a waiting session:
  - agents panel row (`SessionStatus::Question`)
  - board task row whose holder session asks (`Mark::Asking`)
  - plan step of the unfolded row (`?` instead of `▸`)
  - update row `↻` when its session asks (`UpdateProgress::Asking`)
- Help legend `?` stays fixed: it describes the glyph, no agent behind it.
- Selected row pulses too: same signal everywhere.
- Never stops while the session waits. No timeout, no "seen" state.
- All `?` share one phase (driven by `App::frame`), so they pulse together.
- `App::is_animating` must also be true while any shown `?` pulses, else ticks stop and the glyph freezes.
- Conversation mode: no animation, unchanged.
- Dim color: same hue, close to the background (dark theme `#4a3a5a` in the proto). Real value picked against `colors::BACKGROUND`.
- proto: [[protos/blink-waiting-question-mark-styles]] · https://claude.ai/artifact/SNXqzpo5pVoUfeFUGvhbV3

## Acceptance criteria

- [ ] A session in `waiting` status: its `?` in the agents panel changes color between bright purple and dim purple, one cycle per second.
- [ ] A task whose lock holder session asks: its board row `?` pulses, in the same phase as the agents panel `?`.
- [ ] Same task selected with a plan: the unfolded plan step `?` pulses too.
- [ ] Update row whose session asks: its `?` pulses.
- [ ] Help screen (`?`): the legend `?` is fixed.
- [ ] Only waiting sessions on screen, nothing running: the `?` still pulses (animation keeps ticking).
- [ ] No session waiting and nothing running: no redraw every tick (animation idle, as today).
- [ ] Snapshot tests: the `?` badge renders its color for a given frame (bright at frame 0, dim at frame 5).

## Implementation

- Pulse colors: `theme/colors.rs` → `QUESTION_DIM`, `QUESTION_PULSE_STEPS = 10`, cosine table, `question_pulse(frame)`.
- Tone: `Tone::QuestionPulse(step)` in `theme/tone.rs`, bold, color from the table.
- Badge: `state_badge::question(frame)`, frame wrapped to a step. `state_badge::QUESTION` kept for the help legend only.
- Call sites: `of_mark` (Mark::Asking), `task_row::marker()` (plan step), `session_row` (SessionStatus::Question), `task_list` update row (UpdateProgress::Asking).
- Ticking: `App::is_animating` also true via `shows_a_question()` (panel waiting session, update asking, open-project task asking). Helper `panel_shows(status)` shared with the Running check.
- Tests: pulse table, badge, task row + plan step in phase, agents panel, update row, help legend fixed, is_animating (asking task, waiting session, off in conversation). Existing snapshots unchanged: frame 0 = old color.
- Build: lint-skills ✅ · clippy -D warnings ✅ · release build ✅ · tests 745 ✅ / 1 ❌ `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, already red without this change.

## Review

- round validation @ c251a60 : 🟡 app.rs:514 [correctness] hidden waiting session kept the panel animating → fixed · 🟡 colors.rs:480 [elegance] frame wrapped twice → fixed (autofix). ✅ review clean (style · elegance · structure · correctness)

## Verification

- manual validation — not run by agent

## Feedback
