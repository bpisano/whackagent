---
issue: 8
status: todo
wiki: [[architecture]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

- `conventions/project/ui.md`, agnostic (iOS, web, TUI); each `language/<lang>/ui.md` says how.
- Design system: tokens for colors, spacing, typography, icons. No literal value in a screen.
- Components: one file, one responsibility. Layers primitives (design system) → domain components → screens. A screen assembles, never draws. Used twice → extracted.
- Composition: no inheritance; variants by parameter or style. Data in, events out. State held as high as possible; components pure.
- Self-documenting code: names carry intent; no comment paraphrasing code.
- States: empty, loading, error designed for each screen.
- `swift/ui.md` (ex swiftui) aligned on these terms.

## Acceptance criteria

- `project/ui.md` holds the five sections above, each rule reviewable (a verifier can say pass/fail on a diff).
- A screen with a hard-coded color, or a component subclassing another, is flagged by `wa-verifier` with this module loaded.
- `scripts/lint-skills` green.

## Implementation

## Review

## Verification

## Feedback
