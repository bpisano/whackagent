---
issue: 101
status: to-close
wiki: [[scripts-and-hooks]]
note: Claude command that bumps the version and publishes a GitHub release with notes. Preview first. No AI wording.
created: 2026-12-08
---

## Context / Decisions

- Maintainer-only skill, local to the repo: `.claude/skills/release/SKILL.md`, invoked as `/release [X.Y.Z]`. Not shipped in the plugin. Commit `.claude/skills/` (rest of `.claude/` stays untracked).
- **Version**: argument given → that number, as is. None → proposed from commits since the last tag: any `feat:` → minor, only `fix:` → patch. Shown in the preview, changeable there.
- **Notes**: `feat:` + `fix:` commits since the last tag, rewritten for the user, English, sections `## New` and `## Fixed` (empty section omitted). `refactor:`, `docs:`, `chore:` skipped. Style → **voice → Human style** + **Tics**: must read like a dev wrote it, no AI wording.
- **Wording check**: new `scripts/pr-check words <file>` = same banned-word + `→` chain check the PR body gets. Notes rewritten until green, only then previewed.
- **Preview**: version + notes shown, user validates or corrects; correction → rewrite, re-check, preview again. Nothing changes before validation.
- **Preconditions**, stop on any failure: on `main`, clean tree, up to date with origin, `scripts/lint-skills` green, a previous `v*` tag exists, at least one `feat:`/`fix:` commit since it.
- **After validation**:
  1. bump `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, `tui/Cargo.toml` (+ `tui/Cargo.lock`)
  2. commit `chore: Release vX.Y.Z`
  3. tag `vX.Y.Z`, push `main` + the tag
  4. `gh release create vX.Y.Z --title vX.Y.Z --notes-file <notes>`
- `CLAUDE.md` → **Release**: version bump + push replaced by `/release`; `feat:`/`fix:` commits no longer carry the version. Other release checks (README, migration, test scripts) stay.
- One-time, part of this task: tag `v1.0.0` on `da68257` (`chore: Version 1.0.0 in the plugin and the TUI`), push it. No GitHub release for it.
- Unblocks #100 (TUI reads the tags).

## Acceptance criteria

- `git ls-remote --tags origin` lists `v1.0.0` pointing at `da68257`.
- `/release` with no tag in the repo → stops, says no previous tag.
- `/release` off `main`, or with a dirty tree, or behind origin → stops, names the cause, nothing changed.
- `/release` after one `feat:` + one `fix:` since `v1.0.0` → preview shows `1.1.0`, a `## New` line and a `## Fixed` line in plain English; no file changed, no tag yet.
- `/release 2.0.0` → preview shows `2.0.0`.
- Correction given at preview → notes rewritten, preview shown again.
- Validated → the 3 manifests + `Cargo.lock` at the new version, one commit `chore: Release vX.Y.Z` on `main`, tag pushed, `gh release view vX.Y.Z` shows the previewed notes.
- `scripts/pr-check words` on a file containing `seamless` → exit 1 naming the word; on clean notes → exit 0.
- `scripts/test-pr-check` green, `scripts/lint-skills` green.

## Implementation

- `scripts/pr-check words <file>`: banned words + `→` chains via `wording()`. Exit 0 clean · 1 miss · 2 usage.
- `scripts/test-pr-check`: words block (bad fixture exit 1 names `seamless`, good exit 0, no arg exit 2). Fixtures `scripts/pr-check-fixtures/words/`.
- `.claude/skills/release/SKILL.md`: `/release [X.Y.Z]`. Last tag = `git tag -l 'v*' --sort=-v:refname | head -1`. Sync check strict: `HEAD` = `origin/main`. Refuses existing tag. Push `--atomic origin main vX.Y.Z`. Lock via `cargo update -p whackagent --offline`. Both `version` keys of marketplace.json.
- `CLAUDE.md` → **Release**: `/release` replaces bump + push; commits carry no version.
- `v1.0.0` tagged on `da68257`, pushed.
- Not linted: `scripts/lint-skills` scans `skills/` only.
- build ✅ (lint-skills, clippy, release build) · tests ✅ (`cargo test` 698, `scripts/test-pr-check`).

## Verification

manual validation — not run by agent (verify.mode off). `/release` never run for real.

## Review

Round `validation`, 2026-12-08, base origin/main @ 7a10421 + autofix. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓.

- 🟠 [correctness] dirty-tree check counted untracked files → `--untracked-files=no` · fixed
- 🟡 [correctness] `v` prefix, version not above last tag accepted → stripped, refused · fixed
- 🟡 [style] Read line restated rules → `Read: voice`, rules cited where used · fixed
- 🟡 [correctness] version corrected at preview skipped checks → back to step 2 · fixed

✅ review clean (3 rounds)
