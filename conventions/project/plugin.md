# Project — Plugin

> whackagent convention module · verifier: **conventions**. Trait `plugin`: the project extends a host tool (editor, agent, build system).

## Rules

- **Host contract only.** Use the host's documented API, manifest, hooks and file formats. Nothing else.
- **No host internals.** Never read private files, undocumented fields, internal state, or patch the host. Undocumented need → ask or drop it.
- **Declare what you use.** Manifest lists every entry point, permission, hook, command. Nothing registered at runtime that the manifest hides.
- **Fail open.** A hook or extension error never blocks the host: log, return the neutral answer, let the host go on. Block only when blocking is the feature, and say why.
- **Bounded hooks.** Hot-path hook does no unbounded work: heavy work deferred or under a timeout.
- **Host version pinned.** Minimum host version stated; feature checked before use when the host varies.
- **User's project migrated.** Changed format of a file the plugin writes in the user's project → migration in the same release: detects the old shape, re-run safe.
- **User's files are theirs.** Never overwrite a file the user owns without asking.
- **Host behind an adapter.** Host API called from one adapter; core logic never calls the host directly.

## Review checklist (architecture category)

- Only documented host API, hooks and formats used.
- No read of host internals, private paths or undocumented fields.
- New entry point, hook or permission declared in the manifest.
- Hook error path returns the neutral answer; host not blocked.
- Hot-path hook: no unbounded work, heavy work deferred or under a timeout.
- New host feature used → minimum version stated or feature checked.
- Format change in user's project files → migration in the same diff, re-run safe.
- No user-owned file overwritten silently.
- Host API calls only in the adapter.
