# Scripts and hooks

Plugin scripts in `scripts/`, run by skills and Claude Code hooks.

## Tool `wa`

`scripts/wa`: every mechanical step of command, run by model, never user. Skills pilot, `wa` holds gates.

- Verbs: `autopilot open`, `take`, `check`, `done`, `publish`, `finish`, `feedback …`, `close …`, `plan`, `fixup`, `doctor`, `ids`, `clean`, `say`, `shots …`. Listed in `scripts/wa` header.
- Gates: `done` and `close finalize` need green check; `close finalize` also needs fresh review with no open finding + wiki answer; `publish` needs green PR check. Exit 0 ok · 1 stop · 2 usage.
- Plumbing called: `wa-flow`, `wa-round`, `wa-build`, `wa-plan`, `wa-clean`, `voice-check`.
- Backends `files`, `github`. Plane gone: no `plane-board`.
- `wa plan` writes `plan-<key>.json`, TUI reads it for plan progress.
- Stop hook `scripts/wa-stop`: end-of-turn checks (task taken not delivered, close not finalized, answer wording), max 2 blocks in a row.
- `wa-worktree-seed` also sets up git submodules, from main checkout copy when present.
- `scripts/bench <base sha> <branch sha> --fixture <name>`: two plugin versions on fixed project, hidden tests + blind quality score. Fixtures in `scripts/bench-fixtures/`. Spends subscription tokens.

## Git helpers

`scripts/git_tools.py` (stdlib): `git(cwd, …)` = output or none, `main_checkout(cwd)` = project worktree belongs to, `task_key(stem)` = task a file stem names, keyed as in TUI (`12-add-login` → 12). Imported by `workspaces.py` and board scripts.

## Workspace journal

`scripts/workspaces.py` appends to `~/.cache/whackagent/workspaces.jsonl` (`$WA_WORKSPACES_FILE` in tests): one JSON event per line, stamped `at`, under `flock`, so two writers never tear line. Replaces session links (`links.json`, `session_links.py`, removed, no migration). TUI folds it → [[tui]].

- Event: task events carry `event`, `task`, `project` (main checkout), optional `phase`, `from`, `to`, and `ws` = `$WA_WORKSPACE`. Variable unset → no `ws`: task outside any workspace.
- Writers:
  - `github-board` on create, claim, release, state change. `files-board` has no such verb: its changes reach journal through hook.
  - `wa-flow` on each state change it makes (`wa take`, `done`, close…).
  - `scripts/board-hook` (PostToolUse): edit of `{tasks}` file whose `status:` changed → `state` (or `create`); `git push`, `gh pr merge|close` → reconcile, its moves journaled too. `/clear` (SessionStart) → `job` line: new session id stays in its workspace.
  - TUI: `launch` (id, kind, command, project), `launch-failed` (command never reached its session → [[tui]]), `job` (names session once started), `resume`, `move`, `archive`, `unarchive`, `absorb`, `restoring` / `restore-refused` (undo of cancel asked, then refused), `state` for `files` tasks it cancels or puts back.
- Failed write never fails board action: caller reports error text.
- Fold rules (Rust, `domain/workspaces.rs`): one task = one workspace; event from project other than workspace's skipped; state event in same command run extends its timeline entry; only `launch` opens entry; `launch-failed` drops latest one, if it did nothing and isn't only one. Same file, same result.