---
issue: 8
status: to-close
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

stacked on: wa/6-change-conventions-to-traits @ 2dd7144

- `conventions/project/ui.md` (548 words): definitions (token, primitive, domain component, screen) + Design system, Components, Composition, Self-documenting code, States; each bullet a pass/fail check with its review category.
- Choices past the spec: zero and platform semantic values count as tokens; callbacks named after the user action; empty / error content rules; each state reachable without the backend (preview, story, test); framework base view (UIView, React class) exempt from no-inheritance.
- `conventions/language/swift/ui.md` aligned: tokens as static members, icons in one enum, data in / events out (`let`, `onX`, `@Binding` only for parent-owned values), previews for content, empty, loading, error. Lint tags unchanged.
- Proof: `scripts/lint-skills` ✅.

## Review

### Round validation — 2026-12-02

- Round 1: 7 findings (1 🟠, 6 🟡). "System colors" exemption let named hues through (`.red`, `systemBlue`); rules restated principles (single responsibility, DRY, self-documenting); "architecture" category isn't a lens; ProfileView read a store; `Color("Accent")` clashed with Xcode's generated symbol; "inputs = let" contradicted modifier-set vars.
- Autofix: all 7 applied. Round 2: 1 new 🟡 (example used `\.dismiss`, i.e. navigation) → replaced by `horizontalSizeClass` + custom `\.theme`.
- Round 3: clean. LENSES style ✓ elegance ✓ structure ✓ correctness ✓.

## Verification

manual validation — not run by agent

## Feedback
