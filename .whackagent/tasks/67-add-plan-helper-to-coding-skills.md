---
issue: 67
status: to-close
wiki: [[skills]], [[scripts-and-hooks]], [[tui]]
note: Idea from a dashboard screenshot (plan = progress bar + checklist on in-progress work). Proto: [[protos/agent-plan]] · https://claude.ai/artifact/PVS8S4CJPiWVS3DTwQEbfW
created: 2026-12-07
---

## Context / Decisions

- proto: [[protos/agent-plan]] · https://claude.ai/artifact/PVS8S4CJPiWVS3DTwQEbfW
- Goal: every coding round leaves a Plan (glossary) the TUI can show (#68).
- Source: Claude's todo tool isn't available (none in this Claude Code, no call in any local transcript, terminal or desktop). The skills write the plan themselves.
- Storage: `<git-common-dir>/whackagent/plan-<key>.json`, next to `reconcile.log`. Shared by autopilot worktrees, per project for free. `<key>` = `<n>-<slug>` (board) or `<slug>` (files).
- Helper `scripts/wa-plan`, python stdlib like `github-board`. Format lives only there; skills cite the commands:
  - `wa-plan set <key> "<step>" "<step>" …`: new plan, step 1 current
  - `wa-plan step <key> <i>`: step `i` current, earlier ones done. `i` past the last → all done
  - `wa-plan clear <key>`: plan removed
- Writers: whoever splits the work.
  - `/wa-code`: PM, one step per brick (step 4 Plan), `step` as each brick returns.
  - `/wa-feedback`: PM, one step per triaged note.
  - `/wa-autopilot`: each task's implementer (PM doesn't see its bricks). Gets `<key>` + the commands.
- Steps = bricks/notes only. No generic "Build, lint, tests" or "Report".
- `clear` at round end, after the push. Lock released by `R` or `/wa-task release` → plan file left; the TUI hides it (#68).

## Acceptance criteria

- `wa-plan set 67-x "A" "B" "C"` → `plan-67-x.json` under `git rev-parse --git-common-dir`/whackagent, 3 steps, step 1 current.
- Same command from an autopilot worktree of the repo → same file.
- `wa-plan step 67-x 3` → steps 1–2 done, 3 current. `step 67-x 4` → all done.
- `wa-plan clear 67-x` → file gone. Clear on a missing plan → exit 0.
- Bad usage (no key, step not a number) → exit 2, message on stderr.
- `/wa-code` on a 3-brick task → plan of 3 steps while coding, advancing per brick, gone after the round's push.
- `/wa-feedback`, `/wa-autopilot` (per task) → same.
- `scripts/lint-skills` green.

## Implementation

- `scripts/wa-plan` (new, python stdlib): `set` / `step` / `clear`. File `<git-common-dir>/whackagent/plan-<key>.json`, atomic write. Exit 0 ok · 1 error (no repo, `step` on missing plan) · 2 usage (stderr). Key limited to `[A-Za-z0-9._-]`.
- Format (docstring only): `{"key", "steps": [{"title", "done"}], "current": <1-based | null when all done>, "updated": <local ISO 8601>}`.
- `scripts/test-wa-plan` (new): every helper criterion, incl. worktree → same file.
- `reference/tasks.md → Plan`: the shared rule (who writes, set/step/clear). Skills cite it.
- `/wa-code`: `set` after Brief, `step` per brick, `clear` after delivery or abort.
- `/wa-feedback`: `set` after triage, `step` per note, `clear` after push or abort; test branch round clears per owner.
- `/wa-autopilot`: implementer gets key + commands, runs `set` / `step`; PM `clear`s at delivery and on blocked.
- Call: also `clear` on abort / blocked, so no stale plan. Lock released outside a round → file left (per spec).
- README untouched: plan invisible until #68.
- build ✅ (lint-skills, clippy, release) · tests ✅ (546 + 12) · test-wa-plan ✅. Budgets: tasks.md 800/800, wa-feedback 1147, wa-autopilot 1122.

## Review

### validation · 2026-12-07

- at: efb7864
- round 1: 🟡 wa-feedback/SKILL.md:33 [correctness] plan set with no note to fix → fixed (autofix)
- round 2: ✅ review clean · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (`verify.mode: off`). Skill criteria (real /wa-code, /wa-feedback, /wa-autopilot round) covered by wording only.

## Feedback
