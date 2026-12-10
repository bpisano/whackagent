---
issue: 166
status: to-test
wiki:
note: scripts/wa-build replaces the wa-build agent, same output.
created: 2026-12-10
---

## Context / Decisions

- `scripts/wa-build <kind> <folder> <key> [command] [--files …]` replaces the `wa-build` agent: kinds `build`, `test`, `lint`, `archtest`. Agent removed, every caller runs the script through Bash.
- Same return as today: `✅ build 42s`, or error lines verbatim (`file:line` first, max 20, `… <n> more in the log`) + `log: <path>`. The `cause:` line goes: the caller diagnoses.
- Keeps every build speed-up in `reference/build.md`:
  - Seed once per worktree (marker under `<common>/whackagent/`), never the main checkout. Warning → build from scratch.
  - Apple: raw `xcodebuild` (a script can't call XcodeBuildMCP), `-skipPackagePluginValidation` + Xcode compilation cache args on every build.
  - Fixed `-derivedDataPath` per worktree, so the second build is incremental. Main checkout uses the same layout so Seed can clone it.
- Handles cases cleanly: no command for the kind, missing folder, lint with no touched files, timeout, crash without `file:line`.
- `scripts/test-wa-build` like the other test scripts.
- New rule in `CLAUDE.md`: deterministic job → script, not agent.

## Acceptance criteria

- Green build → `✅ build <s>s`, nothing else.
- Red build → error lines verbatim + log path, same format as the old agent.
- iOS project: second build in the same worktree with no change is much faster than the first.
- iOS project: first build in a seeded worktree is faster than a cold build.
- `wa-implementer`, `wa-verifier`, `/wa-feedback` micro-fix and `wa-commit-split` call the script; `agents/wa-build.md` gone.
- `scripts/test-wa-build` green; `lint-skills` green.

## Implementation

stacked on: sprint/context-diet @ 1619795

- `scripts/wa-build <kind> <folder> <key> [command] [--files …]` replaces `agents/wa-build.md` (deleted). Exit 0 green · 1 red · 2 nothing ran (`❌ <kind> · <reason>`).
  - Green → `✅ build 42s`. Red → `❌ build 38s · N errors`, lines verbatim (dedup, 20 max, `… n more in the log`), `log: <path>`. No `cause:`. Crash → `· exit <code>` + log tail. Timeout → `· timed out`, process group killed.
  - Timeout default 570s (`WA_BUILD_TIMEOUT`), under the Bash 10 min cap; build.md: Bash timeout 600000, rerun once on timeout.
- DerivedData: `-derivedDataPath <git-dir>/whackagent/DerivedData` per checkout → removed with the worktree, `wa-clean` unchanged. Seed clones main checkout's one.
- Seed marker `<common>/whackagent/seeded/<worktree git-dir name>`, ignored when older than the worktree's `commondir`. Main checkout never seeded.
- Apple: first `*.xcworkspace` else `*.xcodeproj`; scheme = shared project-named, else `xcodebuild -list -json`; platform from `SDKROOT`; one simulator for build + test (booted first, else newest runtime, iPhone first).
- Lint: no touched files → `✅ lint 0s · no touched files`. Default runners: Package.swift, Cargo.toml, package.json, gradlew, go.mod; archtest `swift test --package-path Architecture`.
- Callers on Bash: wa-implementer (app path from build.md → Runs), wa-verifier, wa-commit-split, wa-feedback micro-fix. `Agent` + `SendMessage` dropped from their tools.
- CLAUDE.md: rule "Deterministic job → a script in `scripts/`, not an agent"; Release line for `scripts/test-wa-build`. templates/config.md + wa-setup wording: xcodebuild (comment only, no migration).
- `scripts/wa-worktree-seed` + its test changed: overlaps #152 (same files) → expect a conflict when both land.

## Review

## Verification

- `scripts/test-wa-build` ✅ · `test-wa-worktree-seed` ✅ · `test-wa-clean` ✅ · `lint-skills` ✅
- build.command run through `scripts/wa-build` itself: `✅ build 38s`
- `cargo test` 806 ✅, 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)
- Unproven (no iOS project): second build faster, seeded first build faster, real xcodebuild/simctl parsing (fakes only).

## Feedback
