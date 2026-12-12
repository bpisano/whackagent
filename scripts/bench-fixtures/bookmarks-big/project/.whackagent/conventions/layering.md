# Conventions — Layering

> whackagent convention module · read by both verifiers. The package `bookmarks/` has four layers.

## Layers

| module | role | may import |
|---|---|---|
| `domain.py` | rules, types, errors. No I/O | nothing of the package |
| `storage.py` | the JSON file: format, read, write | `domain` |
| `service.py` | what a user can do: glues domain and storage | `domain`, `storage` |
| `cli.py` | arguments in, text out | `service`, `domain` (errors, types) |

## Review checklist

1. **Direction** — imports point down the table, never up, never sideways. `cli` never imports `storage`.
2. **Rules in domain** — validation and normalization live in `domain`, not in `cli` or `storage`.
3. **Format in storage** — only `storage` knows the file format, and how to read older files.
4. **No I/O outside storage** — no `open`, `json`, `Path` reads in `domain`, `service`, `cli`; printing only in `cli`.
5. **Tests** — through the CLI, in `tests/`.
