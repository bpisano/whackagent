---
issue: 15
status: to-test
wiki: [[architecture]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

- `conventions/project/{cli,data,network,server,plugin}.md`, agnostic, checklist style, short.
  - cli: args, exit codes, stdout for data / stderr for messages, no prompt when not a tty.
  - data: persistence boundary, models vs DTO, migrations versioned.
  - network: one client per API, typed errors, retries with backoff, offline state.
  - server: endpoints, error shape, config from env, no secret in code.
  - plugin: host contract, fail-open hooks, no host internals.

## Acceptance criteria

- Each module lists reviewable rules, ≤ 400 words.
- `/wa-setup` copies a module when its trait is set.
- `scripts/lint-skills` green.

## Implementation

stacked on: wa/6-change-conventions-to-traits @ a3eb995

- Filled `conventions/project/{cli,data,network,server,plugin}.md` (≤ 320 words each): `## Rules` + review checklist, same shape as app.md / library.md, every item pass/fail on a diff.
- Extras beyond the brief, easy to drop: NO_COLOR (cli), atomic writes (data), cancellation (network), graceful shutdown (server), fast hooks (plugin).
- No `arch:` / `lint:` tags. `/wa-setup` copies them through **modules → Combination** (#6), no skill change.
- Proof: `scripts/lint-skills` ✅.

## Review

## Verification

manual validation — not run by agent

## Feedback
