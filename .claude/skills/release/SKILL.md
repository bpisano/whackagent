---
name: release
description: Publishes a whackagent release: bumps the version, commits, tags, pushes and writes the GitHub release notes.
---

# /release

Maintainer only. `/release [X.Y.Z]` → version bumped, tag `vX.Y.Z` pushed, GitHub release with notes.

Read: voice (repo `reference/`)

## Steps

1. **Check** — from the repo root, `git fetch origin --tags` first. Stop on the first failure, name its cause, change nothing:
   - branch is not `main` → `on <branch>, not main`.
   - `git status --porcelain --untracked-files=no` not empty → `dirty tree`.
   - `HEAD` ≠ `origin/main` → `not in sync with origin/main (ahead <a>, behind <b>)`.
   - `scripts/lint-skills` red → its failing lines.
   - `git tag -l 'v*' --sort=-v:refname | head -1` empty → `no previous v* tag`. Else = last tag.
   - `git log <last>..HEAD --no-merges --format=%s`: no subject starting `feat` or `fix` → `nothing to release since <last>`.
2. **Version** — arg given → strip a leading `v`. Else from the last tag: any `feat` → minor (`1.0.3` → `1.1.0`), only `fix` → patch (`1.0.3` → `1.0.4`).
   - Not `X.Y.Z`, not above the last tag, or tag `vX.Y.Z` exists → say so, ask for another.
3. **Notes** — write to `mktemp -t release-notes`, never in the repo.
   - `feat` subjects → `## New`, `fix` → `## Fixed`. Empty section omitted. `refactor`, `docs`, `chore` skipped.
   - One bullet per change, English, rewritten for the plugin user: what they see or do, not the code. Read a commit body when the subject is unclear.
   - **voice → Human style**, **voice → Tics**. Merge duplicates, drop internal-only changes.
4. **Check wording** — `scripts/voice-check --human <notes>`. Red → rewrite the named lines, run again until green.
5. **Preview** — show the version and the notes as written, ask to validate.
   - Version correction → back to step 2. Notes correction → rewrite, back to step 4. Preview again.
   - Nothing in the repo changes before an explicit yes.
6. **Publish** — on yes, in order:
   1. Version `X.Y.Z` in `.claude-plugin/plugin.json`, both `version` keys of `.claude-plugin/marketplace.json`, `tui/Cargo.toml`. Then `cargo update -p whackagent --offline --manifest-path tui/Cargo.toml` and check `tui/Cargo.lock` shows it.
   2. `git commit -am "chore: Release vX.Y.Z"`: exactly these 4 files.
   3. `git tag vX.Y.Z`, then `git push --atomic origin main vX.Y.Z`.
   4. `gh release create vX.Y.Z --title vX.Y.Z --notes-file <notes>`.
   - Step fails → stop, say what is done and what is left, with the command to finish.
7. **Report** — version, commit sha, release URL from `gh`.

## Never

- Never a `Co-Authored-By` or any AI credit in the commit.
- Never `--force`, never move or delete an existing tag.
- Never `--no-verify`.
- Never publish notes `voice-check` refuses.
