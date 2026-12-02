---
issue: 6
status: to-close
wiki: [[architecture]], [[skills]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

> Raw idea: language style rules (swift, ts, rust) are mixed with project rules (an app always has a design system, components, composition, no inheritance, self-documenting code). Every project is different but shares parts: an iOS app and a TUI both have a UI. Custom rules whackagent adds per project land inside the copied modules; they need their own place.

- `project_kind` (one value) → `traits:` list, cumulative: `cli`, `ui`, `app`, `library`, `server`, `data`, `network`, `plugin`. Detected at `/wa-setup`, confirmed by the user.
- New tree in the plugin:
  - `conventions/principles.md`: always copied. Ex `swift/architecture-global.md`, made language-agnostic (YAGNI SOLID DRY, composition, self-documenting code).
  - `conventions/project/<trait>.md`: agnostic rules per trait. This task moves existing content: `app.md`, `library.md` (from architecture-package). Empty-but-valid stubs for the others; content in #8 (ui) and #15 (the rest).
  - `conventions/language/<lang>/…`: how to write it. `swift/` keeps style, elegance, testing, apple; `swift/app.md` ← architecture-app, `swift/ui.md` ← swiftui, `swift/library.md` ← architecture-package specifics. `typescript.md`, `generic.md` move under `language/`.
- Combination rule: `principles` + `project/<trait>` per trait + `language/<lang>/` base files + `language/<lang>/<trait>.md` when it exists.
- Project rules: `{conventions}/rules/<topic>.md`, owned by the project. `/wa-feedback` writes captured rules there, never in a copied module. Verifier reads them last; they win over modules.
- Copied modules become plugin-owned: `/wa-update` replaces them without asking. `glossary.md`, `wording.md` stay project-owned.
- verify and PR screenshots: trigger on trait `app` (iOS/Android), same as today's kind `app`.
- Migration (stored format changes): `project_kind` → `traits` (app + SwiftUI → [app, ui], package → [library], cli → [cli], server → [server]); copied files renamed into the new tree; diff of each copied module vs plugin → the difference moves to `rules/`; `review.modules` rewritten.
- Touches: `conventions/`, `templates/config.md`, `skills/wa-setup`, `wa-update`, `wa-feedback`, `wa-pitch` (UI detection), `agents/wa-verifier`, archtest/lint templates that cite module names, `reference/` where modules are named, README, CLAUDE.md budgets if needed.

## Acceptance criteria

- `/wa-setup` on a Rust TUI repo proposes `traits: [cli, ui]` and copies `principles.md`, `project/cli.md`, `project/ui.md`, `language/generic/*` (Rust modules come with #7).
- `/wa-setup` on a SwiftUI app proposes `[app, ui]` and copies `language/swift/app.md` and `language/swift/ui.md`.
- `/wa-feedback` with "always use X" writes the rule to `{conventions}/rules/<topic>.md`; no copied module changes.
- `/wa-update` on an old project (`project_kind: app`, edited `style.md`) ends with `traits: [app, ui]`, files in the new tree, the edit preserved in `rules/style.md`; running it twice changes nothing.
- `/wa-update` replaces a changed plugin module without asking, never touches `rules/`, `glossary.md`, `wording.md`.
- No skill, agent or reference still reads `project_kind`.
- `scripts/lint-skills`, `scripts/test-archtest` green.

## Implementation

- Tree: `conventions/principles.md` (agnostic, ex architecture-global), `conventions/project/<trait>.md` (app, library extracted; ui, cli, data, network, server, plugin stubs for #8 / #15), `conventions/language/<lang>/` (swift: style, elegance, testing, apple, app, ui, library; typescript/style, generic/style). Moves by `git mv`, `arch:` / `lint:` tags kept on their rule.
- `reference/modules.md`: trait list + detection, Combination rule, Ownership (plugin-owned modules vs project `rules/`). Cited by wa-setup, wa-pitch, wa-review, wa-update.
- Config `traits:` replaces `project_kind`. verify / screenshots questions on trait `app`.
- Rules: `/wa-feedback` writes `{conventions}/rules/<topic>.md`; verifier + implementer read `rules/` last, rules win. `/wa-update` replaces plugin modules without asking; never touches rules/, glossary rows, wording.md, pr.md.
- Migration `0.43-traits.md` + `0.43-traits/` (the 0.42 module copies it diffs against: install cache has no git history). Delete both together.
- archtest fixHints, `reference/archtest.md`, `scripts/lint-skills`, README updated.
- Proof: `scripts/lint-skills` ✅, `scripts/test-archtest` ✅ (needs Xcode swift first in PATH: swiftly 6.2.3 fails on the macOS 28 SDK), no `project_kind` outside the migration.
- Open: Rust project falls back to `language/generic/` until #7. Version bump to 0.43.0 at release.

## Review

### Round validation — 2026-12-02

- Round 1: 8 findings (2 🟠, 6 🟡). `/wa-update` offered to delete the project glossary; Swift cli/server got package archtests pointing to a module never copied; wa-pitch added `ui` without its modules; migration lost lines the user deleted and mapped executable packages to `[library]`; "architecture module" stale in wa-task, wa-pitch, wa-code; CLAUDE.md one-file migration rule vs `0.43-traits/`; criterion on `language/rust/*` not met.
- Autofix: all applied. Archtest: global/* always, app/* on `app`, package/* on `library`. Criterion reworded: Rust falls back to `language/generic/` until #7.
- Round 2: 2 new 🟡 (migration matched a `package/` folder that doesn't exist; `extension_folder` cited modules a Swift cli never gets) → rules named by id; `extension_folder` moved to `language/swift/style.md`.
- Round 3: clean. LENSES style ✓ elegance ✓ structure ✓ correctness ✓.
- Pre-existing, out of scope: app/ and package/ both ship `FileTree/TypeBucketTests.swift`; library.md bans a top-level `Extensions/` its own example shows.

## Verification

manual validation — not run by agent

## Feedback
