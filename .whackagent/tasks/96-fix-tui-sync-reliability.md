---
issue: 96
status: to-close
wiki: [[tui]], [[scripts-and-hooks]]
note: User report 2026-12-07 — stale warning always on, FitnessPark tasks missing after `n` + /wa-task, no progress bar on `r`. FitnessPark's 8 Circuits tasks installed by hand from the job's tmp folder (job a8b24f76).
created: 2026-12-07
---

## Context / Decisions

> la synchro ça va pas du tout. J'ai tout le temps le warning de data en cache. Sur fitness park j'ai créé plein de tache aucun n'aparait sur le dashboard. quand j'appuie sur r, je ne vois pas la progress bar en haut qui indique que ça synchro. […] Je veux que ce soit extrêmement fiable.

Root causes found:

1. **Always stale.** `plugin_root()` (`tui/src/main.rs`) looks at `$WHACKAGENT_ROOT`, then the binary's parents for `scripts/github-board`. A `cargo install` binary lives in `~/.cargo/bin`: no root → `remote_for` returns none → every `github` / `plane` project gets `Fetch::failed()` for good, never fetched, tasks from the snapshot only. `Actions` (cancel, sprint, release) share the same root and fail too.
2. **Tasks missing (files backend).** Every TUI launch is `claude --bg`. Claude Code refuses edits from a bg session outside a worktree (`worktree.bgIsolation`). `files` backend keeps `.whackagent/` gitignored in the main checkout only → /wa-task can't write the task file nor the backlog. `github` works because the grill writes in its own worktree.
3. **No progress on `r`.** `Launch` in `app.rs` shows the progress for the first sync only, by design.
4. **Warning says nothing.** One badge `données en cache · r réessayer` for 4 causes: config unreadable, task files unreadable, board failed, `gh pr list` failed. The snapshot saves `stale: true`, so the badge shows at launch before any answer.

Decisions:

- **Plugin root**: `$WHACKAGENT_ROOT` → binary's parents (`cargo run`) → `installPath` from `~/.claude/plugins/installed_plugins.json` (project install, else user install), keeping only a path whose `scripts/github-board` exists. Re-resolved at each discovery: the path changes with each plugin update (`…/0.42.1` → `…/1.0.0`). Sync and actions use the same resolution.
- **Bg jobs**: every `claude --bg` the TUI starts (new, resume, prompt) gets `--settings '{"worktree":{"bgIsolation":"none"}}'`. whackagent skills isolate code in `.wa-worktrees` themselves. No project file touched, no migration.
- **Progress**: shown at launch and after each `r`. Automatic refreshes (TTL, watcher, board stamp) stay silent.
- **Warning**: names its cause in plain words + the action, worst cause first. Cause carried on `Project` instead of the `stale` bool. Wording, UI strings in French:
  - plugin not found → `scripts du plugin introuvables · réinstalle whackagent`
  - `gh` not logged in / missing `project` scope → `board injoignable : gh non connecté · r réessayer`
  - network → `hors ligne · r réessayer`
  - config unreadable → `config illisible · r réessayer`
  - task files unreadable → `tâches illisibles · r réessayer`
  - other board or `gh` failure → `board en échec · r réessayer`
- **Snapshot**: the cause is never saved. Warning only after a failure of the running sync.
- Out of scope: the `↻ Mettre à jour` row, sessions panel, plugin skills.

## Acceptance criteria

- `cargo install --path tui`, `WHACKAGENT_ROOT` unset → `whackagent --render 160x20 whackagent --live` shows the live board (same tasks as `github-board list`), no warning.
- `cargo run --manifest-path tui/Cargo.toml -- --render 160x20 whackagent --live` → same board, no warning.
- `installed_plugins.json` pointing at a folder without `scripts/` → warning `scripts du plugin introuvables · réinstalle whackagent`.
- Plugin updated while the TUI runs (installPath changes) → next discovery uses the new path, board still live.
- `gh` failing with an auth error → `board injoignable : gh non connecté · r réessayer`; offline → `hors ligne · r réessayer`.
- Launch with a snapshot saved while stale, sources answering → no warning at any frame.
- `r` → progress bar in the nav bar until every fetch answers, then gone. 30 s auto refresh → no progress bar.
- Files-backend project: `n` then `/wa-task <idea>` in the TUI-launched session → task file in `{tasks}/` and backlog line written, task on the board within a second.
- `x`, `s`, `R` work from a `cargo install` binary.
- Each cause above covered by a unit test (fake runner / temp `installed_plugins.json`).

## Implementation

- **Plugin root** — `sources/plugin_root.rs` (new, `PluginRoots`): `$WHACKAGENT_ROOT` → binary's parents → `installPath` (`InstalledPlugin::root_for`, project then user, only with `scripts/github-board`). Collector re-resolves at each discovery, `ProjectSync::repoint` rebuilds the remote when the path moves. `Actions::board(backend, root)` resolves per request.
- **Named warning** — `domain/sync_trouble.rs` (new, `SyncTrouble`, `Ord` = worst first) replaces `Project.stale`, `#[serde(skip)]`. `sync/trouble.rs` (new): pure stderr classifier (gh auth / network / other). Board screen badge + empty state `Rien en cache : <cause>.` from it.
- **Progress on `r`** — `App.refresh`; collector sends `Msg::RefreshStarted` after the refresh round's fetches start, UI ignores earlier `Progress(None)` (race). Auto rounds silent, tab order untouched.
- **Bg jobs** — `actions/background.rs`: every `claude --bg` gets `--settings {"worktree":{"bgIsolation":"none"}}`.
- Choices: plane 401 → `board en échec` (not a gh login). Board-changing actions (`x`, `s`, `R`) trigger a refresh → bar shows.
- Build: `scripts/lint-skills` + clippy `-D warnings` + release build ✅. `cargo test`: 698 + 16 + 1 passed.
- Live: copied release binary outside the repo, `WHACKAGENT_ROOT` unset, `--render 160x50 whackagent --live` → same 8 tasks as `github-board list`, no warning. `cargo run … --live` same. Temp HOME with installPath lacking `scripts/` → `scripts du plugin introuvables · réinstalle whackagent`.

## Review

### Round validation · 2026-12-08

LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

- 🟡 `domain/sync_trouble.rs` — [elegance] unused `Display` impl → removed · fixed
- 🟡 `app.rs` — [style] second `impl App` block → merged into main block · fixed
- 🟡 `app.rs` — [style] `is_animating` doc line over 100 cols → rewrapped · fixed

✅ review clean · clippy, build, tests 698 + 16 + 1 green

## Verification

manual validation — not run by agent

## Feedback
