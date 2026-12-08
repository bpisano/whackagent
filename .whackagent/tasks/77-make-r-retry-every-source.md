---
issue: 77
status: to-close
wiki: [[tui]]
note: Split from #76
created: 2026-12-07
---

## Context / Decisions

> Split from #76. french-map stays 'données en cache · r réessayer' after r. Refresh does reset TTLs (collector.rs:406). Board list + gh pr list answer by hand → likely git local or config failing (project_sync.rs:275). Open: which source, show it how.

- `Event::Refresh` (`tui/src/sync/collector.rs`) resets board, PR and git fetch TTLs only. A failed local task file read keeps `local_error` until the next file event: project stays stale, `r` does nothing.
- Config is read once, when the project is tracked (`collector.rs` `track`). A failed read leaves `config_failed` (and no remote) until restart.
- Likely trigger on french-map: wa-close's scratch worktree (`/private/tmp/wa-split-510`) created and removed mid-read. `read_task` `NotFound` in a worktree is an error (`tui/src/sources/files.rs`), while a missing worktree folder is skipped.
- Decisions:
  - `r` retries every source: local task files and config too, on top of board, PRs, git fetch.
  - Config now readable after a failed read → project rebuilt with its remote, cached tasks kept.
  - A task file vanishing in a secondary worktree (index > 0) → skipped, like a vanished folder. Main checkout read errors stay errors.
  - Badge text unchanged, no failing source shown (YAGNI).

## Acceptance criteria

- Local read failed once, folder fixed, no new file event → `r` clears the stale mark.
- Config read failed at tracking, config fixed → `r` re-reads it: board fetched, stale mark cleared.
- Task file deleted in a worktree between listing and reading → no error, project not stale, other copies listed.
- Same `NotFound` in the main checkout → still an error.
- Unit tests in `collector.rs` / `project_sync.rs` / `files.rs` cover each case.

## Implementation

- `tui/src/sources/files.rs`: task file `NotFound` while reading in a worktree (index > 0) → skipped, like a vanished folder. Main checkout → still an error. Tests `a_task_file_gone_from_a_worktree_is_skipped`, `a_task_file_gone_from_the_main_checkout_is_an_error` (dangling symlink, `#[cfg(unix)]`).
- `tui/src/sync/collector.rs`: `Event::Refresh` → `retry_configs()`. Failed config now readable → project re-tracked with it, cached project + merge kept, remote set, board fetched next round. Still failing → untouched. `track` takes the config result.
- `tui/src/sync/project_sync.rs`: `config_failed()` getter.
- Local files: `r` already re-read them (`discovered_at = None` → `refresh_checkouts` + `reread`). Covered by `refresh_reads_task_files_that_failed_again`. Likely french-map cause: config, or a task file vanishing in a worktree mid-read.
- Tests: `refresh_reads_a_fixed_config_and_fetches_its_board`.
- build ✅ (lint-skills, clippy -D warnings, release) · tests ✅ (576 + 12 + 1)

## Review

Round validation (2026-12-07), base ea117d1. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓
- 🟠 collector.rs:246 [correctness] backend stuck at `Files` after `r` → fixed (autofix: `ProjectSync::new` sets `backend` from config; `unreachable` from config alone)
- verdict: clean · clippy ✅ · tests ✅ (576 + 12 + 1)

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
