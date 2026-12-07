---
issue: 81
status: to-close
wiki: [[tui]], [[skills]]
note: "Tab merging #65 then #66 (both on main, not stacked): 'PR #66 non mergée : GraphQL: Pull Request has merge conflicts (mergePullRequest)'."
created: 2026-12-07
---

## Context / Decisions

> Je viens de faire un merge de deux PR qui s'enchaînent. J'ai eu "PR #66 non mergée : GraphQL: Pull Request has merge conflicts (mergePullRequest)". Si je fais un tab qui merge plusieurs PR, il faut résoudre les conflits ensuite.

- Cause: #65 and #66 both target `main`, independent. #65 merged → #66 `CONFLICTING`. `merge_all` (`tui/src/actions.rs`) stops at the first refusal.
- **Merge pass goes on**: a refused PR is set aside with every PR stacked on it; independent PRs still merge.
- **Conflict = `CONFLICTING`**: after a refusal, `gh pr view <pr> --json mergeable`. Only `CONFLICTING` tasks get a resolver. Other refusals (red checks…) set aside, reported, nothing launched.
- **Resolver = `/wa-close`**: end of the pass → one `claude --bg /wa-close <ids>` over the conflicting tasks + the ones stacked on them. wa-close orders them (blocker first). No rebase logic in the TUI.
- **wa-close resolves conflicts**: Board landing step 2 no longer stops on every conflict. Mechanical conflict (both sides kept, build + tests green) → resolved, pushed. Design call → stop, name files, rebase left in progress. Cite **store → Rounds** (same rule), drop "Never guess a conflict resolution" from `## Never` or narrow it to design calls.
- After wa-close pushes, task back to `to-close` with a mergeable PR: next Tab merges it.
- Error line lists set-aside PRs, conflicting ones marked as sent to wa-close, e.g. `PR #66 en conflit → /wa-close #64`.
- Files: `tui/src/actions.rs` (`merge_all`, `next`), `tui/src/sources/pull_requests.rs` (mergeable query), `tui/src/domain/next_step.rs` if merges need their task key, `skills/wa-close/SKILL.md`.
- No stored format change: no migration.

## Acceptance criteria

- Tab merging #A then #B, #B `CONFLICTING`, #C independent → #A and #C merged, #B not; one background `/wa-close <task of #B>` started.
- #D stacked on #B in the same pass → not merged, its task in the same `/wa-close` call after #B's.
- #B refused for red checks (mergeable not `CONFLICTING`) → set aside, reported, no `/wa-close` started.
- No refusal → behavior unchanged, no session started.
- Error line names each set-aside PR and says which went to `/wa-close`.
- `/wa-close` on a `to-close` task whose PR is `CONFLICTING` with a mechanical conflict → rebased, conflict resolved, build + tests green, pushed, PR mergeable.
- Same with a conflict needing a design call → stops, names files, task stays `to-close`.
- FakeRunner tests cover: conflict mid-pass, stacked child set aside, non-conflict refusal.

## Implementation

- `tui/src/sources/pull_requests.rs`: `is_conflicting(pr)` → `gh pr view --json mergeable`, true on `CONFLICTING` only. 1 test.
- `tui/src/actions.rs`: `merge_all` goes on past a refusal. Refused retarget/merge → mergeable query: `CONFLICTING` → task to the resolver; else reported with gh's reason. PR based on a set-aside PR's head → set aside, sent to the resolver only if its blocker was. End of pass → one `claude --bg /wa-close <keys>`, pass order. Task key from head branch (prefix stripped, `TaskKey::from_stem`).
- `ActionError::Merge` → `ActionError::SetAside(Vec<SetAside>)`, joined ` · `: `PR #59 en conflit → /wa-close #43`, `PR #61 empilée sur #59 → /wa-close #45`, `PR #59 non mergée : <why>`, `PR #61 empilée sur #59`.
- Tests: `a_conflict_sets_its_pr_aside_and_sends_it_with_the_stacked_one_to_one_close`, `a_refusal_other_than_a_conflict_is_only_reported`; old "stops the next ones" test replaced.
- `skills/wa-close/SKILL.md`: Board landing step 2 → mechanical conflict resolved (**store → Rounds**), design call → stop. `## Never` narrowed to design-call conflicts. Trimmed 2 phrases to stay under 1200 words.
- Edge: mergeable `UNKNOWN` right after a refusal → reported, not sent. `live_base` failure shares the refusal path (extra query, harmless).
- `domain/next_step.rs` untouched.
- build ✅ (lint-skills, clippy -D warnings, release) · tests ✅ (581; `loads_a_large_snapshot_within_its_budget` timing flake once under parallel load, green on rerun)

## Review

Round validation (2026-12-07), base 463773c. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓
- 🟡 actions.rs [correctness] set-aside list lost when `/wa-close` launch fails → fixed (`unlaunched` kept next to the list)
- 🟡 actions.rs [correctness] stacked PR could merge after its blocker's branch lookup failed → fixed (pass stops, later PRs `Hold::Unreached`)
- 🟡 actions.rs [structure] merge-pass report code → fixed (`actions/set_aside.rs`)
- 🟡 actions.rs [style] `SetAside` variant fields undocumented → fixed
- verdict: clean · lint-skills ✅ · clippy ✅ · tests ✅ (583)

## Verification

manual validation — not run by agent (verify.mode: off). wa-close conflict criteria = skill behavior, unchecked.

## Feedback
