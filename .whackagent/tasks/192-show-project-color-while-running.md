---
issue: 192
status: to-close
wiki: [[tui]]
note: pour les inbox en cours, le nom du projet doit rester coloré
created: 2026-12-11
---

## Context / Decisions

> pour les inbox en cours, le nom du projet doit rester coloré

- Inbox, running thread: project name is gray today (`ThreadRow::at`, `ThreadLevel::Running` sets `hue: colors::DIM`).
- Running thread keeps its project hue. Icon and title stay dim.
- Idle threads unchanged: project stays faintest, idle stays the level that steps back most.
- Attention threads unchanged (already in hue).
- Selected row: same rule, project in hue.

## Acceptance criteria

- Inbox, running thread → project name at the right end in its project color, title still gray.
- Same running thread selected → project name still in its color.
- Idle thread → project name still faintest gray.
- Attention thread → unchanged: bold title, project in color.

## Implementation

- `tui/src/screens/inbox/thread_row.rs`: `ThreadRow::at` Running arm no longer overrides `hue` with `colors::DIM` → project name keeps project hue. Icon, title stay `Tone::Dim`. Idle (FAINT), Attention unchanged. Struct doc updated.
- `tui/src/screens/inbox.rs` (tests): running row project expects hue; attention row project in hue; new `a_selected_running_thread_keeps_its_project_color` (bg SELECTION, fg hue).
- Built in worktree `.wa-worktrees/192-show-project-color-while-running`: main checkout held by #193 session (user choice).
- build ✅ (lint-skills, clippy -D warnings, release build). tests: 21 inbox ✅; suite 859 ✅ / 3 ❌ in `sync::worker`, pre-existing (one fails on baseline, two timing-flaky).

## Review

### validation · 2026-12-11

- clean. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent

## Feedback
