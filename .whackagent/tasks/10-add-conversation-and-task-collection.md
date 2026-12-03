---
issue: 10
status: to-close
wiki: [[tui]], [[scripts-and-hooks]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Same sources as the legacy prototype: `~/.claude/sessions/*.json`, transcripts, subagent meta, task files, GitHub board (`scripts/github-board list`), PRs (`gh pr list`). Plus Plane (`scripts/plane-board list`).
- One `TaskSource` trait, one impl per backend (files, github, plane), picked from each project's config.
- Sync must be flawless: fast, local cache like today (`~/.cache/whackagent/snapshot.json` shown at launch), TTLs kept (board 60 s, PR 20 s, git 10 s).
- Collection on worker threads; the UI thread never waits on IO or a subprocess. Anything slow shows a progress indicator (nav bar).
- Failure of one source (gh offline, Plane token missing) → that source marked stale with its last data, others keep updating.
- Local-first task state: watch task files and git refs (main checkout, `../.wa-worktrees/*`, `git fetch` results) with a file watcher (`notify`), so a task an implementer moves to `to-test` shows at once, before the board catches up. The remote board then confirms; a local change newer than the board wins until the board agrees.

## Acceptance criteria

- The sync progress shows at launch only, until the first answer of every project.
- A task file on another branch than the task's own (sprint test branch, base) never changes the task.

- A task whose PR is merged shows done within one PR TTL, even while the board still lags; it keeps its sprint.

- Launch shows the cached snapshot in < 100 ms, then live data.
- Holding ↓ during a board refresh scrolls without a stutter (no frame > 50 ms).
- `gh` offline: tasks from the last snapshot stay, a stale marker shows, nothing freezes.
- A Plane project lists its tasks like a GitHub one.
- A task moved on the board appears in its new state within one TTL.
- An autopilot worker sets `status: to-test` in its worktree: the row changes in < 1 s, without waiting for the board TTL.

## Implementation

stacked on: wa/9-add-tui-skeleton-and-components @ 0bd4818

- `sources/`: one `TaskSource` trait, `FilesSource` / `GithubSource` / `PlaneSource` picked from each project's `tasks.backend`; sessions (`~/.claude/sessions`, transcripts, subagents), pull requests, git, `runner` (subprocess, faked in tests), `watch` (`notify` on task files + git refs, main checkout and `../.wa-worktrees/*`).
- `sync/`: worker thread on TTLs (board 60 s, PR 20 s, git 10 s), `cache` (snapshot `{saved_at, projects}` in `~/.cache/whackagent/snapshot.json`, tmp + rename), `merge` (local change wins until the board agrees or moves on its own).
- UI thread does no IO: `Msg::Projects`, `Msg::Progress` (nav bar `synchro`), `Msg::Refresh` (`r`).
- Failing source → project `stale`, last data kept, nav bar notice `! données en cache · r réessayer`.
- Board: loading, error (`r pour réessayer`), stale, minimal list (sessions waiting, tasks, sprint brackets). Full look = #11.
- Liveness: `rustix::process::test_kill_process`, no unsafe.
- Domain: `Task.key: TaskKey` (number or slug, `files` backend), `Project::new(root)`, `Session` status/pid/project.
- Plugin root: `$WHACKAGENT_ROOT`, else parent of the binary holding `scripts/github-board`.
- Legacy snapshot fails to parse → empty start, replaced at next save.
- UI strings French (proto) while `ui_strings_language: en` → to settle.
- Proof: clippy clean, build ✅, `cargo test` 142 unit + 6 render. Hermetic tests per criterion: snapshot first (<100 ms on 20×60), offline board stale + kept, Plane like GitHub, board move within TTL, worktree `status: to-test` <1 s via watcher only.
- Round 2 (feedback): task file read from task branch tips (`sources/branches.rs`: `for-each-ref` on `refs/heads/<prefix>*` + `refs/remotes/origin/<prefix>*`, one `cat-file --batch`, no network). Newest copy wins across worktree file, local branch, remote-tracking ref (`Listed::newest`). Merge state (board + pending) saved in the snapshot, restored at launch. Local copy wins when newer than the date the board first showed its current state (lagging board no longer beats a pushed state). Ref watcher covers `refs/**`, `logs/refs/**`, `packed-refs`, `FETCH_HEAD`; a push's event burst re-reads each project once. Background `git fetch --quiet --prune origin` every 60 s and on `r`. Claim `coding` still from the board only. First launch without cache: board wins.
- Round 2 proof: 157 unit + 6 render. Real-git scenarios: pushed delivery shows < 1 s, survives worktree removal + restart while board says `coding`; delivery pushed while TUI closed shows from its branch; teammate push shows after next fetch.
- Round 3 (feedback): merged PR (own head branch) → local `done` until the board agrees or moves (PR number kept, applied once); done tasks kept 7 days with `done_at` (PR `mergedAt`, else file date, else first seen), saved in the snapshot; board fields (title, size, sprint) kept for tasks it stops listing (`Merge.unlisted`); done task files shown without a board entry; `Listed::newest` through a BTreeMap → stable order. `tasks()` = live then done. Dep `humantime` (mergedAt).
- Round 3 proof: 165 unit + 6 render. Merged PR → done < 2× PR TTL, survives restart with gh offline, board stops listing → done with merge date, gone after 8 days; closed unmerged → board kept; Conventions sprint kept after unlisting.
- Round 4 (feedback): board backends read a task file only from a checkout on the task's own branch (`Copies::OwnBranch`); copies on the sprint test branch, sprint, base or current branch are ignored; `task.branch` only from the own branch. Sync progress at launch only (`Launch` in App). `--render WxH [project] --live`: one real sync, then the screen as text (PM check on the real machine). 179 tests; live run on the real machine: #6–8 done, TUI tasks to-test, no ↑.
- Manual: real launch feel, no frame > 50 ms while holding ↓ (no scrolling before #11).

## Review

### validation · 2026-12-03

Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓.
16 findings, 1 major. Fixed at top of stack (#13 branch): own-branch task copy wins under `files` (major, criterion), PR heads checked against branch prefix, quoted titles keep ` #`, deepest watched path, `Fetch` → enum keeping the source error, PR dedup by set + `GhPullRequest`, worker split (`collector.rs`, `config.rs`), test indexing, `let _ =`, `Duration` import, repeated `--live` refused. Already fixed later: `TaskRow` own file, `super::super` import, sprint filter.

## Verification

manual validation — not run by agent (`verify.mode: off`). Criteria proved by hermetic tests, see Implementation.

## Feedback

- Round 4 · "ces taches sont done j'ai mergé, pourquoi je suis encore dans un état chelou ?" · "je devrai avoir le prêt à merger en icone non ?" · "cette progress bar de synchro qui apparait tout le temps en haut … juste au début" · "Fix tout ça c'est vraiment inutilisable" → defects: stale copies on the sprint test branch beat the board and gave every task its branch; adjustment: progress at launch only; added `--render --live`. Review deferred. Run: yours.

- Round 3 · "\"Conventions\" est mergé donc je devrais plus le voir ici" · "On peut garder le groupement dans le sprint" · "L'ordre des taches change" → defects: merged PR → done, sprint kept for unlisted tasks, stable order. Review deferred (on_validation). Run: yours.

- Round 2 · "pendant un autopilot le board était pas à jour. Tu as livré la #10 mais c'était pas affiché. Je veux vraiment une synchro parfaite" → state read from pushed task branches + persisted merge (see Implementation).

### sprint test · 2026-12-03

The sprint was tested on one branch (`sprint/tui-test`). Every feedback fix from that testing, and every review fix, sits at the top of the stack on `wa/13-add-multi-select-actions` (PR #26): they build on #13 code, so they couldn't go back to their own branch (user call).
