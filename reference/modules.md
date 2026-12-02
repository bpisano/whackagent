# Modules

Convention modules: which a project gets, who owns them. Plugin tree `${CLAUDE_PLUGIN_ROOT}/conventions/` → `{conventions}/`, same paths.

## Traits

Config `traits:`, a list, cumulative. Detected at `/wa-setup`, user confirms. Several fit → all.

| trait | signal |
|---|---|
| `app` | installed and run by a user: app target, `@main App`, UIKit lifecycle, Android app module, desktop bundle |
| `ui` | draws an interface: SwiftUI, UIKit, Compose, React/Vue/Svelte, terminal UI (ratatui, ink) |
| `cli` | terminal entry point: Rust `[[bin]]`/`main.rs`, `bin` in `package.json`, Swift executable target, clap/argparse |
| `library` | imported by other code: lib target, published package, `Package.swift` library product |
| `server` | serves requests: Vapor, Express, Axum, a daemon |
| `data` | owns stored data: database, ORM, migrations, SwiftData/Core Data |
| `network` | calls remote services: HTTP client, API SDK |
| `plugin` | extends a host: editor extension, Claude Code plugin, build plugin |

## Combination

Copied, same path under `{conventions}/`:

1. `principles.md`, always.
2. `project/<trait>.md`, per trait.
3. `language/<lang>/` base files: every file not named after a trait (`style`, `elegance`, `testing`). `apple.md` only when Xcode guidance was exported, its `apple/` beside it. No `language/<lang>/` → `language/generic/`.
4. `language/<lang>/<trait>.md`, per trait, when it exists.

`review.modules` = those paths, relative to `{conventions}`, + `glossary.md`, + `wording.md` for a `ui` project. `pr.md` never.

## Ownership

- **Plugin's**: every copied module, `wording/`, `apple/`. `/wa-update` replaces them, never asks. Never edited in the project.
- **Project's**: `glossary.md`, `wording.md`, `pr.md`, `rules/`. Never overwritten.
- **Project rules** = `{conventions}/rules/<topic>.md`, topic = the module it refines (`style`, `ui`, `testing`) or a new one. Captured rules land here, never in a copied module.
- Implementer and verifier read `rules/` last: a project rule wins over any module.
