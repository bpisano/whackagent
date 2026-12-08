---
issue: 94
status: to-close
wiki: [[tui]], [[scripts-and-hooks]]
note: fait une release 1.0.0
created: 2026-12-07
---

## Context / Decisions

Main says `0.42.1` but carries ~158 unreleased commits (TUI, surfaces, close that validates, blocking archtest…). 1.0.0 ships that.

- Scope = main as it is today. Web board sprint (#86–#92) not waited for: it ships as `1.1.0`.
- Unreleased migrations renamed to the release that brings them: `0.43-close-validate`, `0.43-surfaces`, `0.44-archtest-build-phase` → `1.0-*`. Their `# 0.4x ·` heading and `## Plan` row follow. Independent: alphabetical order is fine.
- TUI moves to the same version: `tui/Cargo.toml` `0.1.0` → `1.0.0`. One repo, one number.
- `CLAUDE.md` → **Release**: bump list adds `tui/Cargo.toml`, so the two never drift again.
- Tag + GitHub Release this time only (no tag so far, not added to the Release rule). Tag `v1.0.0` on the merge commit on `main`, after the PR is merged. Notes in English, 5–8 lines: what's new since 0.42.1.
- README: nothing version-bound found, no change unless behavior text is stale.
- Commit per **CLAUDE.md → Release**: `refactor:` + summary + `v1.0.0`.

## Acceptance criteria

- `.claude-plugin/plugin.json` and both versions in `.claude-plugin/marketplace.json` read `1.0.0`.
- `tui/Cargo.toml` reads `version = "1.0.0"`, `Cargo.lock` follows, `whackagent --version` prints `1.0.0`.
- `skills/wa-update/migrations/` holds `1.0-close-validate.md`, `1.0-surfaces.md`, `1.0-archtest-build-phase.md`; no `0.43-*` or `0.44-*` left; headings and Plan rows say `1.0`.
- `grep -rn "0\.4[34]" skills reference README.md CLAUDE.md` finds no reference to the old migration names.
- `CLAUDE.md` → **Release** names `tui/Cargo.toml` in the bump step.
- `scripts/lint-skills` green, build command from config green.
- After merge: tag `v1.0.0` on `main` and a GitHub Release `v1.0.0` with 5–8 lines of notes.

## Implementation

- `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json` (both): `1.0.0`.
- `tui/Cargo.toml` + `Cargo.lock`: `1.0.0`.
- Migrations renamed `1.0-close-validate`, `1.0-surfaces`, `1.0-archtest-build-phase`; titles + Plan rows say `1.0`.
- `CLAUDE.md` → Release: bump names `tui/Cargo.toml`.
- `tui/src/cli.rs`: `Command::Version` (`--version` alone, extra arg → unknown), 2 tests. `tui/src/main.rs`: prints `CARGO_PKG_VERSION`. Added on user ok: criterion needed it, flag didn't exist.
- Proof: lint-skills ✅, clippy ✅, release build ✅, tests 690 ✅, `whackagent --version` → `1.0.0`, `grep 0\.4[34]` empty.
- Left for after merge: tag `v1.0.0` + GitHub Release.

## Review

### validation · 2026-12-07

✅ review clean · style ✓ · elegance ✓ · structure ✓ · correctness ✓
- Migrations 1.0 now run alphabetical (archtest first): independent, safe.
- Reviewed at `0caa6d2`.

## Verification

manual validation — not run by agent

## Feedback
