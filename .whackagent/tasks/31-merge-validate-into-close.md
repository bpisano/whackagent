---
issue: 31
status: to-close
wiki: [[skills]], [[agents]]
note: Grilled 2026-12-03. Raw idea in the board item note.
created: 2026-12-03
---

## Context / Decisions

proto: [[protos/31-merge-validate-into-close-landing.html]] · https://claude.ai/artifact/EppeuzaFV9QxiZUCQGNCuo (validated v1, columns)

> toujours dans le sprint TUI, on va supprimer la commande wa-validate, mais on va garder le skill. En gros on ne passe plus que par wa-close.

- `/wa-validate` → internal skill: `user-invocable: false`, gone from the `/` menu. `/wa-close` calls it for the review. `/wa-feedback`, `/wa-autopilot`, README, Next lines stop pointing users to `/wa-validate`.
- `/wa-close` takes several tasks: ids, lists, ranges, sprint name (its `to-test` + `to-close` tasks). Validates then closes each, blocker first.
- Stacked tasks: never wait for a merge. Cascade: each task rebased on its blocker's new tip after the blocker's close commit, PR base stays the blocker branch, every PR marked ready. User merges bottom-up. Drop the "blocker not landed → stop" rule.
- A task stopped on review findings → back to `to-test`, the tasks stacked above it are not closed (said in the report). Independent tasks go on.
- Subagents at close: `wa-verifier` (review), new agent `wa-pr-writer` (title + body), `wa-screenshot` on Sonnet (`model: sonnet` frontmatter).
- PR flow with placeholders: `wa-pr-writer` writes the body with `<!-- shot:<id> -->` markers and returns the shots it wants (screen or component, state, crop, sequence steps). `/wa-close` hands that list to `wa-screenshot`, uploads, swaps markers for images, runs pr-check. A failed shot drops its marker, never blocks.
- PR images: `## Screenshots` stays for screens before/after. Changes lines about a component or a behavior get their own visual inside the fold: component → cropped shot (before/after when changed), behavior → 2–3 cropped shots in a row (start, action, result). Still images only.
- "Code changed since your test" warning only when the autofix rewrote a behavior the app user sees: implementer receipt gains one `BEHAVIOR:` line per such change, in app-user words. No line → no warning. Warning quotes it: `⚠️ retest #11 : …`.
- Landing component reworked per proto: one head line per outcome, PRs numbered in merge order in columns (`n.  #id  title  PR #n`), `⚠️` only when the user must act, `⛔` for what didn't close with its points, single URL in `→ next:`.

## Acceptance criteria

- `/wa-validate` no longer shows in the `/` menu; `/wa-close` runs its review steps.
- `/wa-close tui` on a stack of 3 `to-test` tasks: 3 PRs ready, each rebased on the one below, bases unchanged, no wait for a merge; Landing lists them numbered in merge order.
- A middle task with open findings: it goes back to `to-test`, tasks above it stay untouched and are named in Landing under `⛔`, tasks below are ready.
- A PR body for a task that changes a component holds a cropped image of that component inside its Changes fold; a behavior change holds a 2–3 image sequence; screens before/after stay in `## Screenshots`.
- `wa-screenshot` runs on Sonnet; its shot list comes from `wa-pr-writer`'s request.
- An autofix that only reformats code → no retest warning; one that changes a visible behavior → `⚠️ retest #n : <behavior>`.
- No skill, agent or README text tells the user to run `/wa-validate`.
- `scripts/lint-skills` green, budgets kept; `scripts/test-pr-check` green.

## Implementation

- `skills/wa-validate`: `user-invocable: false`, internal review routine run by `/wa-close`; returns clean, clean + `BEHAVIOR:`, or findings (task back to `to-test`).
- `skills/wa-close`: several tasks (ids, ranges, sprint), blockers first; a stop blocks only the tasks stacked above it (`⛔`); no wait for merges (**git → Stacking → Close cascade**); retest warning only from `BEHAVIOR:`; *PR text* block: `wa-pr-writer` → `wa-screenshot` request → **shots → Swap** → pr-guard.
- `agents/wa-pr-writer.md` (new): title + body with `<!-- shot:<id> -->` markers, pr-check green, returns `SHOTS:` (screen / component / behavior).
- `agents/wa-screenshot.md`: `model: sonnet`, shoots exactly the request.
- `agents/wa-implementer.md`: fix mode `BEHAVIOR:` lines.
- `reference/components.md`: Landing per proto v1 (columns), Shots component removed. `pr.md`, `how-it-works.md`, `shots.md`, `git.md` updated.
- `/wa-validate` mentions → `/wa-close` (references, skills, templates, README).
- Choices where the spec was silent: stacked task whose blocker is neither in the set nor closed → not closed, `⛔`; criteria echo dropped; findings as numbered lines, Next `/wa-feedback`; writer keeps an uploaded image when the diff didn't touch its shot.
- Release (version bump) left to landing.
- `scripts/lint-skills` green, `scripts/test-pr-check` green.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: copied templates changed without migration → `skills/wa-update/migrations/0.43-close-validate.md`
- fixed 🟠 correctness: wa-validate Ask offered accept / spin off with no step handling it → Ask removed, findings go back, `/wa-feedback` next
- fixed 🟡 structure: retest warning rule in wa-validate and wa-close → wa-close step 7 only
- fixed 🟡 correctness: merge `ok?` gate nested under Retest → own step 8 in wa-close
- fixed 🟡 elegance: `phrasing` dropped from wa-close Read
- fixed 🟡 correctness: migration github scope said task bodies live in issues → task files on current checkout rewritten, other branches left

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
