# Project — Library

> whackagent convention module · verifier: **conventions**. Trait `library`: a package other code imports. Module + file-tree rules, any language; `language/<lang>/library.md` names them. Freer than app — not free-for-all.

No layer mandate here (app-only). Surviving discipline:

## Rules (file tree / modules)

- **Group by feature/domain, never by type.** No top-level `Models/`, `Services/`, `Extensions/`, `Helpers/` buckets holding whole codebase. Feature/domain folder own own types.
- **No flat tree.** More than ~5–7 files in folder → add sub-folders. Nest as area grow.
- **Modules = independent responsibilities.** Split into modules when concerns genuinely independent (e.g. `Core`, `Networking`, `FeatureX`). Dependencies point one direction; no cycles.
- **Public API surface intentional.** Export only what consumers need; rest stay internal. Document public API (per `public_doc` toggle). Exported surface = its contract.
- **Tests mirror source tree.**
- **Value types first** for models.

## Review checklist (architecture category)

- No flat dump of files at module root.
- Group by domain, not file type.
- Folder nesting reflect size of each area; large areas get sub-folders.
- Module boundaries coherent; dependency direction clean.
- Public surface intentional and minimal.
- Tests mirror source structure.
