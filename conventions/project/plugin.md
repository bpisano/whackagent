# Project — Plugin

> whackagent convention module · verifier: **conventions**. Trait `plugin`: the project extends a host tool (editor, agent, build system).

## Rules

- **Host contract only.** Use the host's documented API, manifest, hooks and file formats. Nothing else.
- **No host internals.** Never read private files, undocumented fields, internal state, or patch the host. Undocumented need → ask or drop it.
- **Declare what you use.** Manifest lists every entry point, permission, hook, command. Nothing registered at runtime that the manifest hides.
- **Fail open.** A hook or extension error never blocks the host: log, return the neutral answer, let the host go on. Block only when blocking is the feature, and say why.
- **Fast hooks.** Hooks on the host's hot path return quickly; heavy work deferred or bounded by a timeout.
- **Host version pinned.** Minimum host version stated; feature checked before use when the host varies.
- **Stored formats versioned.** Anything the plugin writes in the user's project or config carries a version.
- **Format change = migration.** Changed stored format ships a migration: detects the old shape, re-run safe, same release. Never read two formats forever.
- **User's files are theirs.** Never overwrite a file the user owns without asking; plugin-owned files marked as such.
- **Plugin logic testable without the host.** Core logic behind the host adapter, run in tests with fakes.

## Review checklist (architecture category)

- Only documented host API, hooks and formats used.
- No read of host internals, private paths or undocumented fields.
- New entry point, hook or permission declared in the manifest.
- Hook error path returns the neutral answer; host not blocked.
- Hot-path hook bounded in time.
- Stored format change → migration in the same diff, re-run safe.
- No user-owned file overwritten silently.
- Core logic tested without the host.
