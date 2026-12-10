---
issue: 165
status: todo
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

## Review

## Verification

## Feedback
