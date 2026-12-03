---
issue: 40
status: to-close
wiki: [[tui]], [[skills]]
note: Grilled 2026-12-03.
created: 2026-12-03
---

## Context / Decisions

proto: [[protos/40-offer-plugin-update-per-project-row.html]] · https://claude.ai/artifact/J9DcamqWG3nPkQdGttnT33 (validated v2, row alone above sprints, `↻` glyph)

> je veux pouvoir update le whackagent depuis un projet. actuellement je dois faire un wa-update manuellement dans une conv du projet et je sais jamais si je dois update. Ce serait bien que ça me le propose auto si ma version diffère.

- Version stamp: `/wa-setup` and `/wa-update` write `whackagent_version: <x.y.z>` at the top of `.whackagent/config.md`. No key → behind. Installed version from `~/.claude/plugins/installed_plugins.json` (`whackagent@…` entry).
- `/wa-update` becomes a task, wherever it runs (TUI or conversation): creates the task `Update whackagent to <version>` (type refactor, no sprint), claims `coding`, works in a worktree on its task branch (user's checkout stays clean), runs migrations + sync, writes the stamp, commits, pushes, PR ready (`board`) / lands per `close.strategy` (`files`). Ends `to-close`. Nothing to change → no task, says so.
- Module diffs it used to ask about: in background, copy the plugin's version and list each copied module in the PR body (reviewer sees the diff there). Attended: same, no question.
- TUI: project whose stamp ≠ installed version → one row above the sprints: `↻ Mettre à jour whackagent 0.41.0 → 0.42.1` (update glyph `↻`, one column, in `theme/glyphs.rs`), `↵ mettre à jour`. ↵ → `claude --bg "/wa-update"` in that repo. Once the task exists, the row is that task (spinner, `?`, PR) like any other; row gone when the stamp matches.
- Installed version read on the sync worker, cached with the project; refreshed on each sync.

## Acceptance criteria

- ↵ on the update row: the row spins at once; a second ↵ starts nothing; the job's session asks → `?`, ↵ opens it; the session goes idle with no task → the row is offered again.

- Project config without `whackagent_version`: the board shows the update row above the sprints; with the installed version: no row.
- ↵ on the row: a background session runs `/wa-update`; task `Update whackagent to 0.42.1` appears with a spinner; the user's checkout stays clean.
- At the end: config holds `whackagent_version: 0.42.1`, PR ready (`board`), task `to-close`, row gone after merge or sync.
- `/wa-update` from a conversation does the same task flow; nothing pending → no task, one line.
- `/wa-setup` writes the stamp.
- `cargo test` / clippy green, snapshot of the update row; `scripts/lint-skills` green.

## Implementation

stacked on: wa/29-show-who-holds-a-task

- Skills: `wa-update` rewritten as a task flow (read-only detection in the main checkout, nothing pending → no task; else task `Update whackagent to <v>` quickwin, draft → `set-state todo` → `claim coding`, worktree, migrations + sync + stamp, commit, push, PR ready / land, `to-close`; open update task for the same version → resumed; plan applied without `ok?`). `wa-setup` writes the stamp. `templates/config.md`: `whackagent_version`. README row.
- TUI: `sources/installed_plugin.rs` (installed_plugins.json: project-scope entry, else user scope, else plugin.json), stamp in `sources/project_config.rs`, `domain/plugin_versions.rs` (numeric compare: row only when stamp missing or older). `BoardRow::Update` own section on top, `↵` → `claude --bg /wa-update`, footer `↵ mettre à jour`, glyph `↻`. Hidden when a task `Update whackagent to <installed>` exists (any state but canceled).
- Build, clippy -D warnings, fmt, cargo test (538), `scripts/lint-skills` green.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: an update session idle before its prompt dropped the pending update, second ↵ started a second /wa-update → `UpdateJob` drops on idle only from `Busy`
- fixed 🟠 correctness: wa-update didn't say which installed entry to read → same order as the TUI (repo projectPath, user scope, plugin.json)
- fixed 🟡 structure: French update label built in domain → `update_label` in task_list.rs
- fixed 🟡 elegance: `Option<StartedJob>` hid the asked state → `UpdateJob` enum
- fixed 🟡 correctness: wa-setup "No wiki seeding, compression." → "no compression"
- fixed 🟡 correctness: files task created before its worktree → worktree first
- fixed 🟡 structure: domain test in board screen tests → domain/project.rs
- fixed 🟡 style: `inset` lost its doc to `update_label` → restored

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback

### round 2 · 2026-12-03

- Asked: « il se passe rien sur la tache quand je clique sur update, du coup je peux clic plein de fois et ça va lancer plein d'agents d'update. La tache doit instant passer en in progress et ne peut pas être executée plusieurs fois d'affilé »
- Triage: adjustment (criterion added).
- Changes: `app.rs` pending update per project root (`updates`, reuses `StartedJob` / `after_sync`), `Msg::UpdateStarted { root, job }` from the worker; `Actions::run` returns the job id; ↵ ignored while pending; spinner in place of ↻; footer without ↵. Implementer.
- Review: at close. Verify: manual, run: yours. Build, clippy, cargo test green (527 + 13).

### round 3 · 2026-12-03

- Asked: « l'agent est arrêté mais la tache d'update non. L'agent dit "The project is already up to date". je devrais plus avoir le in progress sur la tache. Soit je suis à jour et ça disparait, soit ça me met dans un état ask ou autre avec PR. »
- Triage: defect (a `--bg` session stays alive idle: pending never cleared). "Up to date" came from the installed plugin's old wa-update, which ignores the stamp; the new one counts a missing stamp as pending.
- Changes: `update_progress()` (offered / running / asking) from the job's session; idle → offered again; question or blocked → `?`, ↵ opens the conversation (`Msg::OpenSession`), footer `↵ répondre`. Implementer.
- Edge: a session seen idle before its prompt starts clears the row early.
- Review: at close. Verify: manual, run: yours. Build, clippy, cargo test green (531 + 12 + 1).
