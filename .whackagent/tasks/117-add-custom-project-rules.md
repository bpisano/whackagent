---
issue: 117
status: to-close
wiki: [[skills]], [[agents]], [[architecture]]
note: Today a local rule in a base module (`## UI` in generic.md) makes /wa-update ask overwrite or keep, every time, answer always keep.
created: 2026-12-08
---

## Context / Decisions

> Today a local rule in a base module (e.g. a ## UI section in generic.md) makes /wa-update ask overwrite or keep, every time, and the answer is always keep. Projects add custom rules often: they must not pollute the plugin's base rules. Wanted: a documented custom rules module (setup creates it, review.modules lists it, verifier and implementer read it), and sync moving extra project sections out of a base module into it automatically, then copying the plugin's module.

- New project-owned module `{conventions}/project.md`, copied from new `templates/project.md` (like `glossary.md`). One `##` section per topic (`## UI`, `## Style`…).
- `/wa-setup` copies it for every project, adds it to `review.modules`.
- Sync never rewrites `project.md`.
- Agents: no change. `wa-implementer` and `wa-verifier` already read every `review.modules` file.
- Precedence: `project.md` wins over base modules. One line in the template header. Conflict → flagged, never silently picked.
- **wa-update → Sync**, per base module (`review.modules` file copied from `conventions/`) differing from the plugin's:
  - `##` section absent from the plugin's module → moved to `project.md`, same heading. Heading already there → appended under it.
  - Then copy the plugin's module, no question. Moved sections + overwritten sections named in the PR body.
  - Line changed inside a plugin section → overwritten, named in PR body. Never moved (old plugin rules would come back as duplicates).
  - `wording.md` keeps its own rules (**Project voice**, **Voice**, **Validated examples**), `glossary.md` untouched: not extracted.
  - No `project.md` → copy template, add to `review.modules` (like glossary).
- Fixes the gap: Sync text says "copy, no question" (would wipe `## UI`), runtime asks every time. After: neither.
- **wa-feedback** step 5: durable rule → always `project.md`, under its topic section. Base modules read-only for the project. Fallback "free-form notes in config.md" → `project.md` too. **voice → Learning** (glossary, wording) unchanged.
- No migration: Sync catches it (module added, sections moved each run).
- `README.md`: document `project.md` (where custom rules go, sync never touches it).

## Acceptance criteria

- Fresh `/wa-setup` → `{conventions}/project.md` exists from template, listed in `review.modules`.
- Project with `## UI` in `{conventions}/generic.md`, no `project.md` → `/wa-update`: `project.md` created holding `## UI` verbatim, `generic.md` identical to the plugin's, `review.modules` lists `project.md`, PR body names the moved section. No question asked.
- Same project, `project.md` already has `## UI` → extra lines appended under it, nothing lost or duplicated.
- Line edited inside a plugin section of `generic.md` → `/wa-update` overwrites it, PR body names that section, nothing moved to `project.md`.
- Second `/wa-update` right after → no module row, `project.md` unchanged.
- `/wa-feedback` with "always X" → drafted line targets `project.md` under the right section, base modules untouched.
- `templates/project.md` header states project rules win over base modules.
- `scripts/lint-skills` green, budgets kept (wa-update, wa-setup, wa-feedback).

## Implementation

- `templates/project.md` (new): project-owned, never rewritten by `/wa-update`, wins over base modules, conflict flagged. One `##` section per topic.
- `wa-setup` Scaffold: copies it for every project, `review.modules` lists it.
- `wa-update` **Sync** 2: no `project.md` → template + `review.modules`, first. Base module differing → extra `##` sections moved verbatim (heading there → appended, duplicates skipped), changed lines overwritten, plugin's copied, no question. No counterpart in `conventions/` → untouched. PR body names moved sections. `## Never`: never rewrite `project.md`.
- `wa-feedback` step 5: rule → `project.md` under its topic section, still on yes. Base modules read-only. config.md fallback removed.
- `templates/config.md`: `review.modules` comment names `project.md`. README "Your rules" documents it.
- No migration: Sync catches it.
- Open: this repo's `custom.md` (#119) does the same job; next `/wa-update` adds `project.md` beside it.
- Glossary row "Project rule" `Code` → `conventions/project.md` (review autofix).
- lint-skills ✅ (wa-setup 1997/2000). Build ✅. Tests: 1 ❌ pre-existing `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`.
- Autopilot 2026-12-08.

## Review

- round validation (2026-12-08, base 56c4440, head bee9eed): 🟠 [correctness] wa-update:48 extra `wording.md` sections wiped by copy · 🟡 [correctness] wa-update:51 "never touched" vs glossary `## Rules` · 🟡 [style] wa-update:46 ordering wording · 🟡 [style] glossary "Project rule" `Code` = `rules/`. Autofix: `wording.md` extra sections kept + re-added after copy, glossary exception, "Runs before the moves below.", `Code` = `conventions/project.md`. Re-verify ✅ clean, all 4 fixed. LENSES style ✓ elegance ✓ structure ✓ correctness ✓. lint-skills ✅.

## Verification

manual validation — not run by agent (verify.mode off)

## Feedback
