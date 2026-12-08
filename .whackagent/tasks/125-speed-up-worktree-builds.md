---
issue: 125
status: to-close
wiki: [[skills]], [[scripts-and-hooks]], [[agents]]
note: Split → #126 Add stale branch and worktree cleanup.
created: 2026-12-08
---

## Context / Decisions

> Big projects (French map compiles maplibre, Fitnesspark) rebuild from scratch in every worktree. Builds run several times per task: slowest part of the flow.

- Scope: worktrees the plugin creates and builds in: `/wa-autopilot`, `wa-screenshot` (base side), `wa-commit-split`, `/wa-update`. Not the grill worktree (no build). Not user's own `claude --worktree` sessions.
- Root cause (French map): MapLibre built by Bazel from `vendor/maplibre-native` into gitignored `cli/.run/maplibre`; DerivedData in `cli/.run/DerivedData`, owned by `ign app`. Plugin never calls `xcodebuild` there → Xcode flags alone can't help. Generic mechanism needed.
- **`worktree.share`** config key: list of gitignored paths, relative to repo root. Empty default.
  - After every building `git worktree add` → each path cloned from the main checkout with `cp -c -R` (APFS clone: instant, no extra disk until changed).
  - Source path missing → skipped silently. Target exists → left as is.
  - Done by a script, no AI: `scripts/wa-worktree-seed`, verbs `seed <worktree>` and `detect`.
- **Detection** (`detect`): gitignored folders > 100 MB in the main checkout. `/wa-setup` proposes them as a **Question**, user picks. `/wa-update` runs the same detection when **Sync** adds the key.
- **Xcode compilation cache** on every Apple build the plugin runs itself (XcodeBuildMCP `extraArgs`, raw `xcodebuild` in shots refs), main checkout included: `COMPILATION_CACHE_ENABLE_CACHING=YES COMPILATION_CACHE_CAS_PATH=~/Library/Developer/Xcode/DerivedData/CompilationCache.noindex`. Content-addressed, path-independent, parallel-safe. Flags written in one place, cited elsewhere. `build.command` set → only `worktree.share` applies.
- Dropped: shared `-clonedSourcePackagesDirPath` (parallel resolves collide), single shared DerivedData (`build.db` lock), cloning default `~/Library` DerivedData (absolute paths break it).
- Out of scope: cleanup of stale branches, worktrees, DerivedData → #126. Bazel `--disk_cache` in French map → task in that repo.
- Config key added → **wa-update → Sync** adds it, no migration.

## Acceptance criteria

- `worktree.share: [cli/.run/maplibre]`, main checkout has it built → `/wa-autopilot` worktree has `cli/.run/maplibre` before the first build, and `ign app` does not rebuild MapLibre.
- `scripts/wa-worktree-seed seed <wt>`: source path absent → exit 0, nothing created; target exists → untouched.
- Cloned path takes no extra disk: `df` before/after seeding a 1 GB folder differs by < 10 MB.
- `scripts/wa-worktree-seed detect` in a repo with an ignored 200 MB folder and an ignored 50 MB folder → lists only the 200 MB one.
- `/wa-setup` on French map → **Question** listing `cli/.run/maplibre` and `cli/.run/DerivedData`; picked ones written to `worktree.share`.
- `/wa-update` on a project without `worktree.share` → key added, same Question shown.
- Screenshot base worktree seeded before its build.
- Plugin's own `xcodebuild` / XcodeBuildMCP calls carry both `COMPILATION_CACHE_*` settings; a second build of the same commit in another worktree shows cache hits in the build log.
- `scripts/lint-skills` green.

## Implementation

- New `scripts/wa-worktree-seed` (Python stdlib): `seed <worktree>` clones each `worktree.share` path from the main checkout with `cp -c -R`; absent source skipped, existing target kept, absolute or `..` paths refused, failed clone cleaned up and exit 0. `detect` lists gitignored folders over 100 MB, biggest first.
- New `scripts/test-wa-worktree-seed`: 7 fixture cases.
- New `reference/build.md`: **Seed**, **Detect**, **Xcode cache** written once. Cache path uses expanded `$HOME` (XcodeBuildMCP `extraArgs` gets no shell, `~` would stay literal).
- `templates/config.md`: `worktree.share: []`.
- Seeding cited from `wa-autopilot` step 4 (covers `wa-update` step 6), `wa-screenshot` base worktree, `wa-commit-split`. Grill worktree and autopilot test worktree never seeded.
- `wa-setup` Q4 and `wa-update` Sync ask `worktree.share` via **build → Detect**.
- Compilation cache flags cited from `wa-implementer`, `wa-commit-split`, `shots-ios`, `shots-macos`.
- README: "Faster builds in worktrees".
- `detect` lists folders as git reports them: if a project ignores `cli/.run/` whole, it shows `cli/.run`, not its subfolders. Check on French map.

## Review

Round `validation`, 2026-12-08 · lenses: style ✓ elegance ✓ structure ✓ correctness ✓ · autofix 3 rounds → clean.

- 🟠 fixed: `detect` never looked inside an ignored folder → lists children over 100 MB, one level below the deepest listed folder; nested listed folders keep the deeper one.
- 🟠 fixed: **build → Detect** wiped current `worktree.share` on re-run → options = listed ∪ current, current pre-picked.
- 🟡 fixed: scalar `share:` ignored → one-item list.
- 🟡 fixed: config comment typo.
- 🟡 deferred to user: `CLAUDE.md` Release checklist could name `scripts/test-wa-worktree-seed`.

Reviewed tree: `git diff origin/main` at close commit.

## Verification

- `verify.mode: off`: build + tests are the proof.
- Build command green (lint-skills, clippy, cargo build).
- `scripts/test-wa-worktree-seed` green.
- `cargo test`: 806 passed, 1 failed, `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`. No `tui/` file touched: pre-existing.
- Not proved here: MapLibre not rebuilt in a French map worktree, `df` delta on a real 1 GB clone, setup/update Question shown live, Xcode cache hits in a second build.

## Feedback
