---
issue: 116
status: to-close
wiki:
note: run by /wa-update
created: 2026-12-08
---

## Context / Decisions

Bring the project to plugin 1.1.0. The project's `## UI` rule in `generic.md` would be lost by the module sync: it moves to a project module, `custom.md`, that sync never touches. Proper custom rules → #117.

## Acceptance criteria

- `.whackagent/conventions/generic.md` matches the plugin's
- `.whackagent/conventions/custom.md` holds the `## UI` rule, listed in `review.modules`
- config holds whackagent_version: 1.1.0

## Implementation

- ✅ sync generic.md : project `## UI` rule → `custom.md`, plugin's `generic.md` copied
- ✅ stamp : 1.0.0 → 1.1.0

## Review

## Verification

## Feedback
