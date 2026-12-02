---
name: wa-update
description: Brings a project up to the installed plugin version: runs pending migrations, syncs config, modules and board.
---

# /wa-update

Run after a plugin update. Migrates old formats, syncs what the plugin ships. Safe to re-run.

Read: voice, components, tasks, modules, git, lint, archtest, store

## Steps

1. **Read config** → **tasks → Config and paths**.
2. **Dirty tree** → say so before the plan. Never stash or move edits.
3. **Detect migrations** — every `migrations/*.md` beside this file, version order (`0.9` < `0.12`). Its `## Detect` matches → one row from its `## Plan`.
4. **Check sync** → **Sync**: one row per drift.
5. **Plan** — one **Plan**: migrations first, then sync. `ok? [y/n] (or skip <n>)`.
   - Nothing → `✅ up to date`, stop.
6. **Apply** in plan order: migration → its `## Apply`, sync row → its **Sync** step.
   - Failure → stop. Rows after it untouched.
7. **Report** — the **Plan** rows, each ✅ / ❌ / skipped, then **Next**.

## Sync

Project vs this plugin version. Runs after migrations: they read keys sync would drop.

1. **Config keys** vs `${CLAUDE_PLUGIN_ROOT}/templates/config.md`:
   - In template, not config → add with default + its comment.
   - In config, not template → remove, name it.
   - Key by key. Never change a value. Rest byte-for-byte.
2. **Modules** — owner per **modules → Ownership**; `traits` + `primary_language` → **modules → Combination**:
   - Plugin module differs from `${CLAUDE_PLUGIN_ROOT}/conventions/<same path>` → replace, no question. Row names it.
   - Combination module not copied → copy, add to `review.modules`.
   - Plugin-owned module in `review.modules`, gone from `${CLAUDE_PLUGIN_ROOT}/conventions/` → name it, delete + drop on yes. Never `glossary.md`, `wording.md`, `pr.md`, `rules/`.
   - `wording/` differs → replace whole.
   - `language/swift/apple/` present: re-export (**wa-setup → First setup** 1), `diff -rq --exclude=SKILL.md` on `swiftui-*`. Differs, folder added or gone → delete `swiftui-*` (read-only), copy whole. Only `SKILL.md` differs, or no Xcode 27 → no row.
   - No `{conventions}/glossary.md` → copy `${CLAUDE_PLUGIN_ROOT}/templates/glossary.md`, add to `review.modules`.
   - No `{conventions}/pr.md`, no `.github/pull_request_template.md` → copy `${CLAUDE_PLUGIN_ROOT}/templates/pr.md`.
   - Glossary `## Rules` ≠ template's → replace that section only. Rows never touched.
   - Trait `ui`, no `wording.md` → ask **wa-setup → Questions** 11, copy per **wa-setup → Scaffold**.
   - `apple.md` / `wording.md` never without their folder.
   - Project-owned (**modules → Ownership**): only the glossary, pr and wording steps above. Never `rules/`, glossary rows, `wording.md`, `pr.md`.
3. **Lint** (`lint.tool` ≠ `none`) — project linter config vs `${CLAUDE_PLUGIN_ROOT}/templates/lint/<tool>/`: rules in template, not project → one row, offer them, never remove the user's. Yes → their violations join the baseline (**lint → Rules**).
4. **Archtest** (`archtest.tool` ≠ `none`) — project `Architecture/Tests/` vs `${CLAUDE_PLUGIN_ROOT}/templates/archtest/<lang>/` folders the traits pick (**archtest → Setup**): rule id in template, not project → one row, offer it, never remove the user's. Yes → copy its file, its violations join the baseline (**archtest → Rules**).
5. **Board** (`board` only) → **store → Upkeep**.

## Never

- Never change a config value: keys added or removed only.
- Never write a project-owned file (**modules → Ownership**) beyond **Sync**. Never overwrite another user file without diff + yes.
- Never run a migration whose `## Detect` doesn't match.
- Never commit, except where a migration says so.
- Never ask setup questions beyond a new module: that's `/wa-setup`.

## Ask

- A migration hits a case its file doesn't cover → stop that row, ask.

## Next

- Changes made → `→ next: review the diff, commit`.
- Up to date → `→ next: /wa-board`.
- Failure → fix, re-run `/wa-update`.
