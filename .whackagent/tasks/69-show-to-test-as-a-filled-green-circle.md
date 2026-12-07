---
issue: 69
status: to-close
wiki: [[tui]]
note: je veux changer l'icone du to-test. Je veux un cercle fill vert à la place d'une checkmark verte
created: 2026-12-07
---

## Context / Decisions

> je veux changer l'icone du to-test. Je veux un cercle fill vert à la place d'une checkmark verte

- `glyphs::TO_TEST` (`tui/src/theme/glyphs.rs`): `✓` → `●` (U+25CF, one column). Pairs with `○` of `todo`.
- Tone unchanged: `Tone::SuccessStrong` (green).
- One constant, everywhere: board rows, autopilot batch rows (`Delivered`), help legend. No second glyph.
- Snapshots showing `✓` for to-test updated. `✓` in skill text (`LENSES`) untouched: not this badge.
- Wiki `tui` page: `✓ delivered` → `● delivered`.

## Acceptance criteria

- Board: a `to-test` task row shows a green `●` where `✓` was, columns still aligned.
- Autopilot session panel: a delivered task shows green `●`.
- Help (`?`): `à tester` line shows `●`.
- No `✓` left in `tui/src` for the to-test state; `cargo test` green.

## Implementation

- `glyphs::TO_TEST`: `✓` → `●` (U+25CF, one column). `Tone::SuccessStrong` unchanged.
- Board rows, autopilot `Delivered` rows and help legend read the constant: no other code change.
- Snapshots updated: 2 unit (`task_list`, `sessions_panel`), 8 render (`tui/tests/snapshots/`). No `✓` left in `tui/src`, `tui/tests`.
- Wiki `tui` page (`✓ delivered` → `● delivered`): left for `/wa-close`.
- build ✅ (lint-skills, clippy -D warnings, release) · tests ✅ (546 unit + 12 render + 1)

## Review

### validation · 2026-12-07

- at: 1e693e7
- ✅ review clean · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (`verify.mode: off`)

## Feedback
