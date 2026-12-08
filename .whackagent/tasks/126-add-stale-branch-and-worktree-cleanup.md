---
issue: 126
status: to-close
wiki: [[scripts-and-hooks]], [[skills]]
note: Split from #125 Speed up worktree builds.
created: 2026-12-08
---

## Context / Decisions

> Free disk and git from finished tasks
>
> Split from #125. Idea: /wa-clean command, script-first (no AI). Removes local branches merged on GitHub, autopilot test branches, worktrees with no live task, orphan DerivedData under ~/Library/Caches/whackagent/dd. Run auto after CLI merge: the post-merge reconcile hook (gh pr merge) could call it. Open: what is safe to delete without asking, dirty worktrees, Xcode default DerivedData of old worktrees.
>
> Small model: skill frontmatter `model: haiku`, the script does the work.

- **No skill, no `/wa-clean`.** Script `scripts/wa-clean`, Python stdlib, no AI. Called by `board-hook`: after `gh pr merge` (post-tool, after reconcile) and at SessionStart, both in the background. One run at a time (lock file in `<git-common-dir>/whackagent/`).
- **`board` backends only** (github, plane): runs where `board-hook` runs. `files` → `/wa-close` **Cleanup** already covers it. Gap left: `close.strategy: pr` branch after web merge, out of scope.
- **Auto rule**: delete only what is already on GitHub or rebuildable. Dirty worktree, unpushed commits, failed check → kept and listed, never deleted, never asked.
- **Task branch `wa/<n>-…`** dead when card `done` or `canceled` AND local tip already on GitHub:
  - `done` → tip ancestor of the merged PR `headRefOid` (works after squash).
  - `canceled` → tip ancestor of `origin/<branch>`.
  - Not `gone` alone: a remote branch deleted by hand would be a false positive.
- **Test branches** (`<prefix>autopilot-*-test`, `<sprint_prefix>*-test`), never pushed: dead when every `wa/<n>-…` merged into it has a `done` / `canceled` card AND no commit absent from `origin/<base>` (`git cherry`, merges excluded). Protects an unmoved `fix(#n)`.
- **Checked-out branch** dead → skipped, listed with `git switch <base>`. Never switch the user's checkout.
- **User branches** outside `branch.prefix` / `branch.sprint_prefix` → never touched.
- **Remote**: never deleted. `git fetch --prune` drops dead `origin/*` refs. Merged remote branches → GitHub "Automatically delete head branches".
- **Worktrees**: only `../.wa-worktrees/*`. Removed when its branch is dead (rules above), or `split-<key>` of a `done` / `canceled` task. Then `git worktree prune`. `.claude/worktrees/` (`claude --worktree` sessions) never touched.
- **Build caches**: in-tree ones (`node_modules`, `target/`, `.build`, `worktree.share` clones of #125) go with the worktree. Global caches (`~/.gradle`, `~/.npm`, `~/.cargo`) never touched. Only out-of-tree case: **Xcode DerivedData**.
  - Base: `IDECustomDerivedDataLocation` (Xcode defaults) if set, else `~/Library/Developer/Xcode/DerivedData`.
  - Folder removed when its `info.plist` `WorkspacePath` is under this repo's `../.wa-worktrees/` and no longer exists. Other projects' folders never touched.
  - `~/Library/Caches/whackagent/dd` dropped by #125: nothing plugin-owned to clean.
- **Report**: script writes `<git-common-dir>/whackagent/clean.json` (removed items + freed bytes since last shown, kept items with why + command). `/wa-board` shows one **Warning** per kept item (`⚠️ wa/117 merged, you're on it · git switch main`) and one total line since last shown (`🧹 5 branches · 2 worktrees · 3.1 GB freed`), then resets the total. Deletions never itemized. Same pattern as `reconcile.log`.
  - New display need → line added to `reference/components.md` first.
- Script fails open: own error → logged in `clean.json`, never blocks the hook.
- No stored format change → no migration.

## Acceptance criteria

- Card `done`, local `wa/115-…` tip = merged PR head, not checked out → after `scripts/wa-clean`, branch gone.
- Same with one extra local commit not on GitHub → branch kept, `clean.json` lists it with why.
- Card `done`, branch checked out in the main checkout → branch kept, checkout untouched, listed with `git switch main`.
- Card `canceled`, tip pushed → local branch deleted, `origin/<branch>` still on GitHub.
- Card `todo` with upstream `gone` → branch kept.
- `wa/autopilot-…-test` whose merged tasks are all `done`, no own commits → deleted. Same with one `fix(#n)` not in `origin/main` → kept, listed.
- Branch `try-maplibre` (no plugin prefix), merged → untouched.
- `../.wa-worktrees/118-…` clean, task `done` → removed. Same with an uncommitted file → kept, listed.
- `.claude/worktrees/foo` → untouched.
- DerivedData folder with `WorkspacePath` = removed `../.wa-worktrees/118-…/App.xcodeproj` → deleted. Folder pointing at a missing path outside `.wa-worktrees` → untouched.
- `gh pr merge 130` in a session → cleanup runs in the background, hook returns without waiting for it.
- Project on `files` backend → `wa-clean` never runs.
- `/wa-board` after a cleanup → `🧹 … freed` line once, gone on the next `/wa-board`; one `⚠️` per kept item.
- Two sessions starting at once → one cleanup runs, the other exits.
- `scripts/test-wa-clean` green on a fixture repo covering the cases above. `scripts/lint-skills` green.

## Implementation

- New `scripts/wa-clean` (Python stdlib). `run` cleans, `shown` prints `clean.json` and zeroes the totals (used by `/wa-board`). Exits at once on `files` backend or when `<git-common-dir>/whackagent/clean.lock` is held. Git runs from the main checkout only.
- Card states from `<backend>-board list --all`. Merged PR head from `gh pr list --state merged --head <branch> --json headRefOid`, fetched if missing. gh failure → branch kept, "PR check failed".
- Test branch own commits = first-parent non-merge commits `git cherry` finds missing from `origin/<base>`. No `origin/<base>` → kept.
- `clean.json`: `removed` totals summed across runs, `kept` replaced each run, `error` for failures. Never raises, exit 0.
- `board-hook`: wa-clean detached after reconcile on `gh pr merge`, and at session start beside the sweep. `detach()` helper factored out.
- Extra: worktree holding the session cwd kept + listed; dead branch checked out in a worktree outside `.wa-worktrees` kept + listed with `git -C <path> switch <base>`.
- `components.md`: new **Cleanup** line; cut Size bullet to stay at 1000 words. `wa-board` step 2 reads `clean.json` (only reader → rule stays there).
- New `scripts/test-wa-clean`, README section.
- `wa-split/<key>` branch of a removed split worktree left alone (outside `branch.prefix`).

## Review

Round `validation`, 2026-12-08 · lenses: style ✓ elegance ✓ structure ✓ correctness ✓ · autofix 1 round → clean.

- 🟡 fixed: config / git-dir error before any guard never reached `clean.json` → `report_dir()` first, `save_run` logs it.
- 🟡 fixed: Xcode cache counted when delete failed → counted only once gone, else error.
- 🟡 fixed: kept reason hardcoded "done," → real label (merged, canceled, task state).
- 🟡 fixed: **Cleanup** example names every part.
- 🟡 fixed: wa-board `· <command>` when set.
- 🟡 fixed: dead `return` in `human()`, duplicate `self.root`.

Reviewed tree: `git diff origin/main` at close commit.

## Verification

- `verify.mode: off`: build + tests are the proof.
- Build command green. `scripts/test-wa-clean` 15/15, `scripts/test-board-hook` 14/14.
- `cargo test`: 806 passed, 1 pre-existing failure (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`), no `tui/` change.
- Not proved here: real `gh` + board against GitHub (faked in test), `IDECustomDerivedDataLocation` read from Xcode defaults (test uses `WA_DERIVED_DATA`), `/wa-board` showing 🧹 and ⚠️ lines live, session-cwd worktree case.

## Feedback
