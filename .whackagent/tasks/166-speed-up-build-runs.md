---
issue: 166
status: todo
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

## Review

## Verification

## Feedback
