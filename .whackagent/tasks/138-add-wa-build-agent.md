---
issue: 138
status: to-close
wiki: [[agents]], [[scripts-and-hooks]]
note: Context diet sprint. One agent owns every build, test, lint and archtest run, with the build speed rules (#125, Xcode cache) in one place.
created: 2026-12-09
---

## Context / Decisions

Builds are run today by wa-implementer, wa-commit-split (each step), wa-verifier (archtest), wa-screenshot and wa-feedback micro-fixes, each with its own copy of the rules. Full build output fills their context.

- **New agent `wa-build`**, `model: haiku`. Input: `build` | `test` | `lint` | `archtest`, the working folder, the config values it needs (`build.command`, `build.test_command`, `lint.fix_command`, `archtest.command`, Apple target or not).
- **It runs the command** and owns all of **reference/build.md**:
  - **Seed**: first build in a worktree → `wa-worktree-seed seed <worktree>` (no-op when already seeded). Callers stop seeding.
  - **Xcode cache**: `extraArgs` on XcodeBuildMCP and raw `xcodebuild`.
  - `build.command` / `test_command` / `lint.fix_command` / `archtest.command`, else the language default.
- **Output**: full log to `<git-common-dir>/whackagent/logs/<key>-<kind>.log`, outside the worktree, overwritten each run.
  - Green → one line: `✅ build 42s`.
  - Red → errors copied verbatim with `file:line`, one probable cause line each, log path. Never a fix.
- **Callers**: wa-implementer, wa-commit-split, wa-verifier (archtest), wa-feedback micro-fixes (replaces the `tail -30` rule from #134). Each loses its build rules and gets `Agent` in `tools:` (subagents can spawn subagents, 3 levels).
  - wa-screenshot keeps its own build: it builds to run and shoot the app, not to check.
- **One wa-build per worktree, continued with SendMessage**: wa-commit-split's step builds reuse it, no 5–10 s start per step.
- **Check at start of coding**: `model: haiku` works in a plugin agent; XcodeBuildMCP tools reach the agent. Not the case → stop, ask.
- Budget: wa-build ≤ 800 words. Callers shrink.

## Acceptance criteria

- A green build through wa-build returns one line; the caller's context gets nothing else.
- A red Swift build returns each error line verbatim with its `file:line`, one cause line each, and the log path; the log file holds the full output.
- First wa-build call in a fresh worktree seeds it; a second call does not seed again.
- On an Apple target, every build wa-build runs carries the Xcode cache `extraArgs`.
- A 4-step wa-commit-split on an Apple app uses one wa-build resumed by SendMessage, Xcode cache on every build, and takes no longer than before the change.
- `grep -n "Xcode cache\|wa-worktree-seed" agents/wa-implementer.md agents/wa-commit-split.md agents/wa-verifier.md agents/wa-git.md skills/wa-feedback/SKILL.md skills/wa-autopilot/SKILL.md` finds nothing.
- A wa-feedback micro-fix gets its build result from wa-build.
- `scripts/lint-skills` green: wa-build ≤ 800 words.

## Implementation

stacked on: wa/135-lighten-wa-close-and-wa-autopilot @ cf82e45

- `agents/wa-build.md` (new): one build, test, lint or archtest run per call. Seeds a linked worktree on its first run, Xcode cache on Apple builds, full log in `<git-common-dir>/whackagent/logs/<key>-<kind>.log`. Green → `✅ build 42s`. Red → errors verbatim + `cause:` line each (max 20) + log path. `model: haiku`, no `tools:` list (inherits MCP tools), `disallowedTools: [Edit, NotebookEdit, Agent]`.
- `reference/build.md`: new **Runs**: what callers send, one wa-build per worktree and caller, resumed by SendMessage.
- Callers routed, each gets `Agent, SendMessage` in `tools:`: wa-implementer (lint, build, test; iOS runtime check installs the app wa-build built), wa-commit-split (one wa-build across steps), wa-verifier (archtest), wa-git (Seed dropped), wa-feedback micro-fix (replaces `tail -30`).
- wa-screenshot and `reference/shots-*.md` keep their own builds.
- Start checks confirmed (code.claude.com/docs/en/sub-agents.md): `model: haiku` valid in plugin agents; subagents inherit MCP tools unless a `tools:` list omits them; `Agent` in tools spawns up to 3 levels (main → wa-git → wa-commit-split → wa-build = 3). Resuming needs `SendMessage` too.
- Follow-up: wa-git Close step 2 still rebuilds after a rebase on its own.
- Build: green (lint-skills clean, clippy, cargo build). AC grep empty.
- Tests: 806 passed, 1 failed `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`: fixture hardcodes `mergedAt: 2026-12-01`, older than `DONE_KEPT` 168 h today. No Rust touched: unrelated, fails on base too.

## Review

Round validation · base cf82e45 · LENSES style ✓ elegance ✓ structure ✓ correctness ✓
- 🟠 agents/wa-build.md: lint autofix contradicted Never rules → fixed (autofix named as allowed write)
- 🟡 reference/build.md: `key` undefined for callers → fixed (defined in Runs)
- 🟡 agents/wa-git.md: own rebuilds vs Runs → fixed (exception in Runs until follow-up)
Re-verify: clean. Autofix files: agents/wa-build.md, reference/build.md.

## Verification

manual validation — not run by agent (`verify.mode: off`). No runtime surface.

## Feedback
