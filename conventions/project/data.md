# Project — Data

> whackagent convention module · verifier: **conventions**. Trait `data`: the project owns stored data (database, files, cache, schema).

## Rules

- **One persistence boundary.** Storage reached through one interface per store (repository, store). Callers depend on the interface, never on the database, ORM or file layout.
- **Domain models ≠ storage records.** Domain models plain value types. Storage records (rows, ORM entities, DTOs, file formats) stay behind the boundary; mapped both ways there.
- **No storage type leaks out.** No ORM entity, row, query builder, managed object or driver error outside the boundary. Driver codes never reach callers.
- **Schema changes = versioned migrations.** Every schema or format change ships a migration: numbered or dated, ordered, run once, never edited after release.
- **Migrations forward-safe.** No data dropped without an explicit step. Default for every new required field.
- **Stored formats carry a version.** Files and blobs the project writes hold a format version; reader checks it before parsing.
- **Writes atomic.** Multi-step writes in a transaction, or write-then-rename for files. No half-written state on crash.

## Review checklist (architecture category)

- Storage reached only through its boundary interface.
- No storage record, ORM type or driver error outside the boundary.
- Domain models separate from records; mapping in one place.
- Schema or format change → new migration in the diff; released migrations untouched.
- New required field has a default or a backfill step.
- Written files or blobs versioned; reader checks the version.
- Multi-step writes atomic.
