---
issue: 100
status: to-close
wiki: [[tui]]
note: Header shows "version X available · u to update". Today no way to know an update exists.
created: 2026-12-08
---

## Context / Decisions

- **Latest version**: `git ls-remote --tags https://github.com/bpisano/whackagent`, highest `vX.Y.Z` tag. No `gh`, no new crate. Runs on the sync worker at launch, then every 6 h. Offline or error → nothing shown, no warning.
- Compared to the TUI's own version (`CARGO_PKG_VERSION`). Plugin and TUI share one number.
- **Notice**: nav bar, right side, badge `v1.1.0 disponible · u installer`. Board and agents panel only; not in a conversation (keys go to Claude). "installer" on purpose: `↵ mettre à jour` already means the project update row (↻). Toolbar unchanged; help lists `u` under Actions.
- **`u`** runs in the background, TUI stays usable:
  1. `claude plugin marketplace update whackagent`
  2. `claude plugin update whackagent@whackagent`
  3. `cargo install --git https://github.com/bpisano/whackagent --tag vX.Y.Z whackagent --force`
- **Progress**: top right, `Mise à jour n/3` with spinner, per step (no %: cargo gives no reliable total). Takes the place of the sync progress while it runs.
- **Done** → TUI restarts itself (`exec` of the new binary, same args), from any screen. `claude --bg` sessions survive the attach being dropped.
- **Failure** → danger notice `mise à jour échouée : <step>`, full output in `~/.cache/whackagent/update.log`, notice and `u` stay.
- Blocked by #101: needs `v*` tags on the remote.

## Acceptance criteria

- Remote has `v1.1.0`, TUI is `1.0.0` → nav bar shows `v1.1.0 disponible · u installer` on the board.
- Remote highest tag = TUI version, or no network → no badge, no warning.
- In a conversation → no badge; `u` typed there goes to Claude.
- `?` help lists `u` under Actions.
- `u` → top right shows `Mise à jour 1/3`, then `2/3`, `3/3`; board stays navigable meanwhile.
- All 3 steps succeed → TUI relaunches by itself; `whackagent --version` = new version; badge gone.
- Step fails (e.g. no network during `cargo install`) → notice `mise à jour échouée : cargo install`, `~/.cache/whackagent/update.log` holds the output, badge still there.
- Snapshot tests cover badge shown, badge absent, progress at 2/3. `cargo test` + clippy green.

## Implementation

stacked on: wa/101-add-release-command @ 9948931

- Check: `domain/release.rs` `newer_release` (highest strict `vX.Y.Z` > `CARGO_PKG_VERSION`), `sources/releases.rs` (`git ls-remote --tags` via Runner), collector `release_checked_at` gate, `Ttls.release` 6 h. Offline/none → no message.
- `domain/version.rs`: `is_older`/`numbers` moved out of `plugin_versions.rs`.
- Badge: nav bar `offer` slot, first right. Board + agents panel only. Conversation untouched (`u` → Claude, test).
- `u`: `actions/install_release.rs` `ReleaseInstaller`, 3 steps, log `~/.cache/whackagent/update.log` (emptied each install). Progress `Mise à jour n/3` replaces sync progress. Failure → notice `mise à jour échouée : <step>`, badge stays. `u` during install → nothing.
- Relaunch: `Flow::Relaunch` → `main.rs` `Exit::Relaunch` → exec `current_exe()` same args, after terminal restore.
- App: `Msg::Release(ReleaseMsg)` grouped (clippy fn length).
- Help label `u nouvelle version` (short help layout ≤ 19 cols), not "installer".
- Badge + progress overlap title at 80 cols, same as existing notice + progress.
- Log on success = stdout only.
- build ✅ · tests ✅ (`cargo test` 716 + 16 + 1). Snapshots: badge shown, absent, install 2/3; help snapshots updated.

## Verification

manual validation — not run by agent (verify.mode off). Real `claude plugin`, `cargo install`, exec never run.

## Review

Round `validation`, 2026-12-08, stack point origin/wa/101-add-release-command + autofix. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓.

- 🟠 [correctness] Linux relaunch: `current_exe()` → `(deleted)` path after `cargo install` → suffix stripped · fixed
- 🟡 [correctness] mouse release ignored before relaunch → checked · fixed
- 🟡 [correctness] `u` cleared unrelated notices → only its own failure · fixed
- 🟡 [correctness] help overflowed toolbar at 120x30 → sections move under states, `u` stays in Actions · fixed
- 🟡 [style] help hardcoded `u` → shared `INSTALL_KEY` · fixed
- 🟡 [elegance] side effect in `&&` → take first · fixed
- 🟡 [style] help test name stale → renamed · fixed

✅ review clean (4 rounds). Known pre-existing failure, not this task: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`.
