# Project — Data

> whackagent convention module · verifier: **conventions**. Trait `data`: the project owns stored data (database, files, cache, schema).

## Rules

- **One persistence boundary.** Storage reached through one interface per store (repository, store). Callers depend on the interface, never on the database, ORM or file layout.
- **Domain models ≠ storage records.** Domain models plain value types. Storage records (rows, ORM entities, DTOs, file formats) stay behind the boundary; mapped both ways there.
- **No storage type leaks up.** No ORM entity, row, query builder, managed object or storage error in views, view models or business logic.
- **Typed storage errors.** Boundary maps driver errors to its own error type. Callers never match on driver codes.
- **Schema changes = versioned migrations.** Every schema or format change ships a migration: numbered or dated, ordered, run once, never edited after release.
- **Migrations forward-safe.** No data dropped without an explicit step. Default for every new required field.
- **Stored formats carry a version.** Files and blobs the project writes hold a format version; reader checks it before parsing.
- **Writes atomic.** Multi-step writes in a transaction, or write-then-rename for files. No half-written state on crash.
- **One owner per store.** Single writer (actor, queue, store); no concurrent writes from scattered call sites.
- **Fake behind the interface.** Tests run business logic on an in-memory store, no real database needed.

## Review checklist (architecture category)

- Storage reached only through its boundary interface.
- No storage record, ORM type or driver error outside the boundary.
- Domain models separate from records; mapping in one place.
- Schema or format change → new migration in the diff; released migrations untouched.
- New required field has a default or a backfill step.
- Written files or blobs versioned.
- Multi-step writes atomic.
- Logic tested against a fake store.
