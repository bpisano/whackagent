---
issue: 34
status: to-close
wiki: [[skills]], [[agents]]
note: Grilled 2026-12-03. Split: drivers in #35 web, #36 terminal, #37 Android, #38 macOS.
created: 2026-12-03
---

## Context / Decisions

> il faut améliorer la partie screenshots. Je crois que pour le moment on ne peut mettre qu'un type de screenshot (iOS). Mais le truc c'est que dès qu'il y a de la UI je veux pouvoir screenshot. Et il peut y avoir plusieurs types de UI dans le meme projet. Genre si je suis dans un monorepo web + TUI j'ai deux types de screenshots à faire. Je veux pouvoir screenshots n'importe quel type de projet UI

- Config list `surfaces:`, one entry per UI of the repo: `name` (`web`, `tui`), `kind` (`ios` | `android` | `web` | `terminal` | `macos` | `other`), `root` (folder), `run` (how to launch it), optional `shot` (command for `other`).
- A changed file belongs to the surface whose `root` holds it (deepest root wins). Changed files outside every root → no shot.
- `surfaces:` replaces `verify.platform` / `verify.target` for both runtime checks and screenshots → migration (value reshaped): `ios` → one `ios` surface at the app root, `android` / `both` likewise, `target` kept per surface.
- `/wa-setup` detects surfaces (Xcode project, Gradle app, web package with a dev script, ratatui/bubbletea/ink crate or package, macOS app target) and asks to confirm the list.
- Drivers per kind, built in: iOS = today's XCUITest replay, now reached through its surface. Web, terminal, Android, macOS → #35–#38. Kind `other` → surface `shot` command: gets the wanted state, writes a PNG; missing → no shot, warning.
- `wa-screenshot` takes the shot request from `wa-pr-writer` (#31), groups it by surface, runs each surface's driver; before = same driver on a base worktree.
- `pr_screenshots.width` per kind (iPhone 250, web/terminal/macOS wider), overridable per surface.

## Acceptance criteria

- A repo with `surfaces:` web + tui: a task touching both gets shots of each surface in its PR, each under its surface name.
- A task touching only `tui/` shoots only the tui surface.
- A surface of kind `other` with a `shot` command: its PNG lands in the PR; without one → `⚠️` shot line, PR still published.
- `/wa-update` on a config with `verify.platform: ios` → one `ios` surface, `verify.platform` gone, iOS shots unchanged.
- `/wa-setup` in a monorepo with an Xcode app and a web app proposes both surfaces.
- `scripts/lint-skills` green, budgets kept.

## Implementation

- `templates/config.md`: top-level `surfaces:` list (name, kind, root, run, target, shot, width). `verify.platform`, `verify.target`, `pr_screenshots.width` removed.
- `reference/shots.md`: generic. Surfaces (deepest root owns a file, driver = `reference/shots-<kind>.md`, missing → `no <kind> driver yet`), Driver contract (Needs / Setup / Launch / Shoot / Rules), kind `other` via `shot` command, Upload width per kind (ios/android 250, else 600, surface `width` wins).
- `reference/shots-ios.md` (new): iOS driver, Device + Replay + Drive moved from `wa-screenshot`, Target + Setup moved from `shots.md`.
- `agents/wa-screenshot.md`: groups the request by surface, one base worktree, runs each surface's driver. Return `RUNNER: <surface> · <runner>`.
- `agents/wa-pr-writer.md`, `reference/pr.md`: shots on = mode auto + a surface; `SHOTS:` lines lead with the surface; `### <surface>` when several.
- `agents/wa-implementer.md`, `skills/wa-proto/SKILL.md`: runtime check and screen size read the surface.
- `skills/wa-setup/SKILL.md`: detects surfaces (Xcode / macOS app, Gradle app, web dev script, ratatui / bubbletea / ink), confirms the list.
- `skills/wa-update/migrations/0.43-surfaces.md` (new): `verify.platform` → surfaces, custom width kept.
- `skills/wa-close/SKILL.md`, `README.md`, migration 0.32 citation.
- Build: `scripts/lint-skills` ✅, clippy ✅, release build ✅, `cargo test` ✅ (no Rust changed).

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: README promised Android tap-by-tap shots, none without driver → README cites `reference/shots-<kind>.md`, lists no drivers; migration 0.43 warns Android shots wait for its driver
- fixed 🟠 correctness: driver contract handed one side per call, iOS runs both in one pass → driver runs once per surface, both worktrees, orders its own sides
- fixed 🟡 correctness: budget trim dropped "Never overwrite one present." (wa-setup Re-run) and "dead input" (wa-implementer) → restored
- fixed 🟡 correctness: component / behavior shots had no surface label → caption prefixed by surface name when several
- fixed 🟡 correctness: migration put `surfaces:` before `verify:`, template after → after
- fixed 🟡 style: wa-screenshot Return mixed schema and example → schema
- fixed 🟡 style: config example `kind: ios` with `width: 600` → 250
- fixed 🟡 style: blank line split the driver contract list
- rebased onto sprint/tui (#31 landed there): README + wa-setup conflicts resolved by hand, checked by the verifier

## Verification

manual validation — not run by agent (verify.mode: off). Acceptance criteria walked by reading. Budgets: wa-setup 1999/2000, pr.md 797/800, wa-implementer 798/800.

## Feedback
