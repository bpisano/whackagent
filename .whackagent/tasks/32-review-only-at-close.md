---
issue: 32
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03. Nobody uses the per-round review.
created: 2026-12-03
---

## Context / Decisions

> on va enlever de la config le validate à chaque round. Personne le fait, on ne fait le validate qu'au close

- Config key `review.when` removed. Review runs once, at `/wa-close` (through the internal `wa-validate` skill from #31).
- Blocked by #31: it rewrites `wa-validate` / `wa-close` first, this task then moves the rest.
- `wa-code` step 7 *Verify* and its block leave `wa-code`: the verifier rules (lenses, autofix cap, resume) move to `wa-validate`, the only caller left. Every citation of **wa-code → Verify** points there.
- `wa-feedback` step 7, `wa-autopilot` step 6, `wa-setup` "Review timing" question, `templates/config.md`, `templates/task.md` comment, README line: per-round branches gone.
- No migration: key removed → **wa-update → Sync** drops it from existing configs.

## Acceptance criteria

- `grep -rn "review.when\|each_round\|on_validation"` over skills, agents, reference, templates, README → nothing.
- `/wa-setup` asks no review timing question.
- `/wa-code` and `/wa-feedback` end without running `wa-verifier`; their report says nothing about a review.
- `/wa-close` still reviews with the same lenses, autofix cap and resume rules as before.
- `/wa-update` on a project whose config has `review.when` removes the key.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/31-merge-validate-into-close

- `review.when` removed (template, README, setup question). wa-update Sync drops it from existing configs: no migration.
- Verifier rules (handoff, four lenses, autofix cap 3, resume) moved from `wa-code → Verify` into `wa-validate` (`## Autofix`). wa-code, wa-feedback, wa-autopilot: no verifier per round. wa-review cites wa-validate.
- wa-setup: review timing question gone, questions renumbered; citations updated in wa-update, wa-pitch, migrations 0.30 / 0.31 / 0.32.
- components.md: `· review → /wa-close` gone from Status line and Report.
- grep `review.when|each_round|on_validation` empty; `scripts/lint-skills`, `scripts/test-pr-check` green.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 1 autofix round
- fixed 🟡 correctness: task template Verification comment still named the wa-code verify phase → runtime proof + feedback rounds
- fixed 🟡 elegance: wa-autopilot Never line about `review: clean` guarded nothing → deleted

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
