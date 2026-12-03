---
issue: 33
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03. Goal: feedback on an autopilot or sprint much faster than today's per-task rounds.
created: 2026-12-03
---

## Context / Decisions

> à la fin d'un autopilot, si je fais des feedback, il ne faut pas fix la tache et rebase en cascade. Le close le fait. Il faut aller vite pour les feedback des autopilot car il peut y avoir plusieurs taches dedans. Si je fais un close sur un autopilot ça fait le rebase et tout. Mais si j'ai des feedbacks sur un autopilot, ça applique les feedback sur la branche de test puis ça rapattrie ensuite sur la branche des taches

- Trigger: user on a test branch holding several tasks (sprint test branch or autopilot run test branch) → `/wa-feedback` fixes there. On a single task's branch: unchanged.
- Fast round, per note: `claim <n> coding --keep-state` the owning task → fix (inline or implementer, triage unchanged) → build + tests → commit `fix(#n): <what changed>` on the test branch → rebuild the binary/app → `release <n> coding`. Nothing else: no push, no task-file log, no PR edit, no report, no review. Report = one line per fix.
- Note spanning several tasks → one commit per owning task when separable, else tagged with the lowest task it needs.
- Test branch with `fix(#n)` commits → never rebuilt, never deleted until `/wa-close` moved them. Rule change in **git → Sprint test branch** (today: never committed on). Stays local.
- `/wa-close` (from #31) does the rest, before review: moves every `fix(#n)` commit of the test branch to task branches, then logs `## Feedback` per task from the commit messages, pushes, rebases the stack, updates PRs.
- Moving a fix: try its task's branch; doesn't apply cleanly or breaks that branch's build/tests → next branch up the stack, up to the top. Fix order kept: a fix never lands below the branch of the fix before it. No hand conflict resolution. The task file says where its fix landed. Final top branch tree = test branch tree (checked).
- Blocked by #31: the new `/wa-close` runs this.

## Acceptance criteria

- On a sprint test branch with 3 tasks, `/wa-feedback "<note about #11>"`: one commit `fix(#11): …` on the test branch, #11 shows `coding` during the fix then `to-test`, nothing pushed, no task file changed, binary rebuilt; report is one line.
- `/wa-feedback` on a single task's branch behaves as before.
- A rebuild of the test branch (new delivery) keeps its `fix(#n)` commits.
- `/wa-close <sprint>` after 3 fix commits: each lands on its task branch when it applies, else on the next one up; each task's `## Feedback` lists its fixes and where they landed; the top branch matches the test branch; PRs updated.
- A fix that breaks its own branch's tests lands one branch higher, never on a red branch.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/32-review-only-at-close

- `skills/wa-feedback`: **Test branch round** when the test branch holds several tasks: owner per note, `claim --keep-state`, fix on the test branch, build + tests, commit `fix(#n): …`, `release`, rebuild, one-line report. No push, no task file, no PR edit, no review.
- `reference/git.md`: **Sprint test branch** allows **Fix commits**; rebuild merges the delivered branch on top, fixes stay; never deleted while fixes are unmoved. New **Moving fixes**: cherry-pick `-n` onto #n's branch + build/tests, else next branch up, order kept, `git cherry` skip on re-run, `## Feedback` logs where it landed, tree check vs a rebuild without fixes.
- `skills/wa-close`: step 1 runs Moving fixes first. `## Ask` removed for budget.
- `skills/wa-autopilot`: Test branch keeps fix commits on rebuild.
- `reference/components.md`: Report test-branch-round variant.
- Open edge: a fix moved up onto a stacked branch outside the close set vs "never touch a branch outside the set".
- `scripts/lint-skills`, `scripts/test-pr-check` green.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: board tree check rebuilt from origin, never had moved fixes → rebuild from local task branches + kept fixes
- fixed 🟠 correctness: criteria adjustment and rule capture lost in a test branch round → `criteria:` commit body lines applied by Moving fixes, rule in its own commit
- fixed 🟠 correctness: Moving fixes touched branches outside the close set → only fixes in the set move, others stay, said in Landing
- fixed 🟠 structure: Size emoji line cut for budget → restored
- fixed 🟡 correctness: "next branch up" undefined for unstacked tasks → not stacked: none, ⛔ applies nowhere
- fixed 🟡 correctness: rebased branch merged over held fixes → keep old merge, ⚠️ stale
- fixed 🟡 correctness: `--keep-state` vs criterion "shows coding" → plain claim + release --reset-to to-test
- fixed 🟡 structure: Labels citation cut → restored
- fixed 🟡 structure: kept / nowhere fix lines had no Landing shape → added to components → Landing
- fixed 🟡 structure: `→ **wa-autopilot**` citation cut → restored
- fixed 🟡 style: Report "a fix" wording and git "never in config" → restored

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
