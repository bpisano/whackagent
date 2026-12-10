---
name: wa-update
description: Brings a project up to the installed plugin version as a task: runs pending migrations, syncs config, modules and board, stamps the version, opens the PR.
---

# /wa-update

Run after a plugin update, from a conversation or the TUI row. One task on its own branch: the user's checkout stays clean. Safe to re-run.

Read: voice (Human style, User style, Tics, Language), components (Question, Plan, Next), tasks (Config and paths, States, Ids, Types), git (Commits), pr-flow (When, Rounds, Files), pr, phrasing, lint (Rules), archtest (Rules), build (Detect), store

## Steps

1. **Read config** → **tasks → Config and paths**.
2. **Versions** — installed = `version` of a `whackagent@…` entry in `~/.claude/plugins/installed_plugins.json`: `projectPath` = repo root first, else one without `projectPath`, else `${CLAUDE_PLUGIN_ROOT}/.claude-plugin/plugin.json`. Stamp = config `whackagent_version`, missing = behind.
3. **Resume** — open task titled `Update whackagent to <installed>` (**store** list) → resume it from its state, its branch. Never a second one.
4. **Detect**, read only, from the main checkout:
   - migrations: every `migrations/*.md` beside this file, version order (`0.9` < `0.12`). Its `## Detect` matches → one row from its `## Plan`.
   - sync → **Sync**: one row per drift.
   - stamp ≠ installed → row `stamp : <old> → <installed>`.
   - Nothing → `✅ up to date (<installed>)`, stop. No task.
5. **Task** — title `Update whackagent to <installed>`, type `refactor`, no sprint, size `quickwin`. Criteria: one per row, last `config holds whackagent_version: <installed>`.
   - `files` → key = slug of the title (**tasks → Ids**), file written in step 6.
   - `board` → `create`, `set-state <n> todo` (setup op, **store → Helper**), `claim <n> coding` (**store → Locks**), `develop` on `branch.base`.
6. **Worktree** at `../.wa-worktrees/<key>` on the task branch, as **wa-autopilot** step 4. Every later step runs there.
   - `files` → create the task there (**store**), state `coding`: the main checkout stays clean.
7. **Plan** — echo the rows as one **Plan**, migrations first, then sync, stamp last. No `ok?`: the PR is the review.
8. **Apply** in plan order: migration → its `## Apply` (own branch or commit there → as it says), sync row → its **Sync** step.
   - Failure → stop, rows after it untouched. Task stays `coding`, lock held: say so.
9. **Stamp** — `whackagent_version: <installed>` at the top of `.whackagent/config.md`, under the header comment. Key there → value replaced, the one value this skill changes.
10. **Deliver** — `## Implementation`: the rows, each ✅ / skipped. State `to-close`. Commit (**git → Commits**), task file included. `files` PR flow: moved to the main checkout, never committed (**pr-flow → Files**).
    - PR flow → push, PR per **pr-flow → Rounds** then **wa-close → Board landing** 5. Body (**pr**): what changes for the team, each copied module and moved section named.
    - Local flow → **wa-close → Land**, standalone.
    - Remove the worktree. Branch stays.
11. **Report** — the **Plan** rows, each ✅ / ❌ / skipped, PR link, then **Next**.

## Sync

Project vs this plugin version. Runs after migrations: they read keys sync would drop.

1. **Config keys** vs `${CLAUDE_PLUGIN_ROOT}/templates/config.md`:
   - In template, not config → add with default + its comment. `whackagent_version` → step 9. `worktree.share` → **build → Detect**.
   - In config, not template → remove, name it.
   - Key by key. Never change a value. Rest byte-for-byte.
2. **Modules** — each `review.modules` file vs `${CLAUDE_PLUGIN_ROOT}/conventions/`:
   - No `{conventions}/project.md` → copy `${CLAUDE_PLUGIN_ROOT}/templates/project.md`, add to `review.modules`. Runs before the moves below.
   - Base module (has a counterpart in `conventions/`) differs → no question:
     - `##` section absent from the plugin's → moved to `project.md` verbatim, same heading. Heading there → its lines appended under it, lines already there skipped. `wording.md` → kept in place, never moved.
     - Line changed inside a plugin section → overwritten, never moved.
     - Then copy the plugin's, `wording.md` kept sections re-added. Moved and overwritten sections named in the PR body.
   - No counterpart (`project.md`, hand-made module) → never touched. Except `glossary.md`: `## Rules` below.
   - `wording/` differs → replace whole. Never **Project voice**, **Voice**, **Validated examples**.
   - `apple/` present: re-export (**wa-setup → First setup** 1), `diff -rq --exclude=SKILL.md` on `swiftui-*`. Differs, folder added or gone → delete `swiftui-*` (read-only), copy whole. Only `SKILL.md` differs, or no Xcode 27 → no row.
   - No `{conventions}/glossary.md` → copy `${CLAUDE_PLUGIN_ROOT}/templates/glossary.md`, add to `review.modules`.
   - No `{conventions}/pr.md`, no `.github/pull_request_template.md` → copy `${CLAUDE_PLUGIN_ROOT}/templates/pr.md`.
   - Glossary `## Rules` ≠ template's → replace that section only. Rows never touched.
   - UI project, no `wording.md` → ask **wa-setup → Questions** 10, copy per **wa-setup → Scaffold**.
   - `apple.md` / `wording.md` never without their folder.
3. **Lint** (`lint.tool` ≠ `none`) — project linter config vs `${CLAUDE_PLUGIN_ROOT}/templates/lint/<tool>/`: rules in template, not project → one row, offer them, never remove the user's. Yes → their violations join the baseline (**lint → Rules**).
4. **Archtest** (`archtest.tool` ≠ `none`) — project `Architecture/Tests/` vs `${CLAUDE_PLUGIN_ROOT}/templates/archtest/<lang>/`: rule id in template, not project → one row, offer it, never remove the user's. Yes → copy its file, its violations join the baseline (**archtest → Rules**). `Architecture/build-phase.sh` → **archtest → Rules**.
5. **Board** (`board` only) → **store → Upkeep**.

## Never

- Never change a config value but the stamp: keys added or removed only.
- Never touch the user's checkout: worktree only.
- Never a task when nothing is pending.
- Never run a migration whose `## Detect` doesn't match.
- Never ask setup questions beyond a new module or `worktree.share`: that's `/wa-setup`.
- Never rewrite `project.md`: Sync only creates it or appends moved sections.

## Ask

- A migration hits a case its file doesn't cover → stop that row, ask.

## Next

- PR open → `→ next: review the PR, merge`.
- `files`, landed or left → `→ next: /wa-close <id>`.
- Up to date → `→ next: /wa-board`.
- Failure → fix, re-run `/wa-update`.
