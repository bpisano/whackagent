---
issue: 98
status: to-close
wiki:
note: run by /wa-update
created: 2026-12-08
---

## Context / Decisions

Bring the project to plugin 1.0.0. Config and conventions were never committed: now tracked, so the board settings and version stamp are shared.

## Acceptance criteria

- `.whackagent/reports/` git-ignored
- no `/wa-validate` in config comments
- `verify.platform`, `verify.target`, `pr_screenshots.width` gone, `surfaces: []` added
- `review.when` removed
- `.whackagent/config.md` and `.whackagent/conventions/` tracked
- config holds whackagent_version: 1.0.0

## Implementation

- ✅ 0.25 reports-ignored : `.whackagent/reports/` → `.gitignore`
- ✅ 1.0 close-validate : `/wa-validate` → `/wa-close` in config
- ✅ 1.0 surfaces : no iOS or Android app in the repo → `surfaces: []`
- ✅ sync config : `review.when` removed
- ✅ stamp : none → 1.0.0
- ✅ config + conventions tracked

## Review

## Verification

## Feedback
