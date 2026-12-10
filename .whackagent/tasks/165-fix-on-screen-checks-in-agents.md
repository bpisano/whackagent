---
issue: 165
status: to-test
wiki:
note: wa-implementer cites ToolSearch for XcodeBuildMCP and mobile-mcp, absent from its tools list.
created: 2026-12-10
---

## Context / Decisions

- `wa-implementer` and `wa-screenshot` have a strict `tools:` list without `ToolSearch`: on-screen checks can fail silently and fall back to "can't run".
- Fix: add `ToolSearch` to `tools:`, then test whether deferred MCP tools (XcodeBuildMCP, mobile-mcp) are reachable.
- Not reachable → switch these two agents to `disallowedTools`. MCP server names vary per install: never list them by name.

## Acceptance criteria

- iOS project, `verify.mode` on → `wa-implementer` boots the simulator, launches the app and returns a screenshot path in CHECKS.
- `wa-screenshot` drives the app via XcodeBuildMCP and returns its shots.
- Neither agent reports "can't run" when the MCP server is installed.

## Implementation

- `tools:` allowlist hides deferred MCP tools, ToolSearch included: probe with `tools: [Read, ToolSearch]` found no figma tool; twin with `disallowedTools` found 5.
- Shipped task fallback: `disallowedTools`, no MCP server named.
  - `agents/wa-implementer.md` → `disallowedTools: [Agent, NotebookEdit, WebFetch, WebSearch]`
  - `agents/wa-screenshot.md` → `disallowedTools: [Agent, Edit, NotebookEdit, WebFetch, WebSearch]` (read-only on code)
  - `reference/shots-ios.md` Needs → ToolSearch `select:` line for XcodeBuildMCP, same as shots-android.
- After switch: both agents found the figma MCP tools first call (`claude -p --plugin-dir`, figma as stand-in).
- Deny lists looser than old allowlist: Skill, TodoWrite now allowed.
- Out of scope: `agents/wa-commit-split.md` same defect (strict `tools:` vs ToolSearch for `build_sim`) → follow-up task.
- Build + lint-skills green. `cargo test`: 1 failure pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`), same without the diff.

- User accepted the figma-based proof; iOS criteria verified by testing.

## Review

## Verification

- Reachability: `claude -p --plugin-dir`, figma MCP as stand-in. `tools:` + ToolSearch → no MCP tool found; `disallowedTools` → wa-implementer and wa-screenshot find 5 figma tools on first call.
- build ✅ · `lint-skills` ✅ · `cargo test`: 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)
- Unproven: iOS project with XcodeBuildMCP enabled → simulator boots, screenshot path in CHECKS, wa-screenshot shots.

## Feedback
