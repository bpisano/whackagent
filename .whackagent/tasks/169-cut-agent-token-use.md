---
issue: 169
status: to-test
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

stacked on: wa/166-speed-up-build-runs @ a7fd327

- Section reads in `Read:` of wa-draft, wa-pitch, wa-proto, wa-review, wa-update, wa-wording: only sections used. voice Language added to every skill with output (components.md:3); Readers to draft + pitch. store, pr, phrasing kept whole.
- wa-setup: store-files/github/plane + shots-ios out of `Read:`; line "Later: `store-<backend>.md` once picked (`plane`: + `store-github`), `shots-<kind>.md` per detected surface." 8 words cut elsewhere, 1999/2000.
- wa-implementer fix mode: resumed → `style.md` + module named for each touched layer or folder (`swiftui.md` for views); none → `style.md` alone; no `style.md` → language module. Fresh → every module. 782/800 words.
- wa-pr-writer: `model: sonnet`. wa-commit-split already sonnet.
- "Back to Opus at first looping pr-check" stays in Context only (agents carry no rationale, README has no models).

## Review

## Verification

- `lint-skills` ✅ (section names checked) · build ✅ 36s via `scripts/wa-build`
- `cargo test`: 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)
- Unproven: `scripts/bench` vs previous release (bench on #164's branch, real cost).

## Feedback
