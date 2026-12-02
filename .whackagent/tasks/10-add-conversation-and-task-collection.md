---
issue: 10
status: todo
wiki: [[tui]], [[scripts-and-hooks]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Same sources as the legacy prototype: `~/.claude/sessions/*.json`, transcripts, subagent meta, task files, GitHub board (`scripts/github-board list`), PRs (`gh pr list`). Plus Plane (`scripts/plane-board list`).
- One `TaskSource` trait, one impl per backend (files, github, plane), picked from each project's config.
- Sync must be flawless: fast, local cache like today (`~/.cache/whackagent/snapshot.json` shown at launch), TTLs kept (board 60 s, PR 20 s, git 10 s).
- Collection on worker threads; the UI thread never waits on IO or a subprocess. Anything slow shows a progress indicator (nav bar).
- Failure of one source (gh offline, Plane token missing) → that source marked stale with its last data, others keep updating.

## Acceptance criteria

- Launch shows the cached snapshot in < 100 ms, then live data.
- Holding ↓ during a board refresh scrolls without a stutter (no frame > 50 ms).
- `gh` offline: tasks from the last snapshot stay, a stale marker shows, nothing freezes.
- A Plane project lists its tasks like a GitHub one.
- A task moved on the board appears in its new state within one TTL.

## Implementation

## Review

## Verification

## Feedback
