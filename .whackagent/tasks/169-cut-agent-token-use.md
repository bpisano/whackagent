---
issue: 169
status: todo
wiki:
note: Sonnet for pr-writer, section reads, wa-setup lazy reads, implementer fix mode.
created: 2026-12-10
---

## Context / Decisions

- `model: sonnet` for `wa-pr-writer`: machine-checked by the `pr-check` loop. Its final mode runs in the bench close step. Back to Opus at the first looping `pr-check`.
- `wa-commit-split` on Sonnet: done by #163.
- Section reads (`voice (User style, Tics)`) in `wa-draft`, `wa-pitch`, `wa-proto`, `wa-review`, `wa-update`, `wa-wording`: only the sections each uses.
- `wa-setup`: reads `store-<backend>` once the backend is picked, `shots-<surface>` for detected surfaces only.
- `wa-implementer` fix mode, resumed by SendMessage: re-read `style.md` + the module of the touched layer only. Fresh implementer → all modules (step 1, unchanged).
- `wa-implementer`, `wa-verifier` stay on Opus.
- Not done: shared prompt prefix for autopilot implementers (gain unmeasured).

## Acceptance criteria

- `scripts/bench` vs the previous release: fewer tokens, hidden tests still ✅.
- The 6 skills list sections in `Read:`; `lint-skills` green.
- `wa-setup` on a `files` project reads neither `store-github` nor `store-plane`.
- `wa-pr-writer` frontmatter has `model: sonnet`.

## Implementation

## Review

## Verification

## Feedback
