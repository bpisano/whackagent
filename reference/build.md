# Build

Builds the plugin runs itself: worktree setup. Config `worktree.share`.

## Seed

Right after a `git worktree add` the plugin builds in, before its first build: `${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed seed <worktree>`.

- Clones each `worktree.share` path from the main checkout. Missing there, or already in the worktree → skipped.
- Warning on stderr → the build still runs, from scratch. Never stop for it.
- Worktree without a build (grill, test-branch merge) → never seeded.

## Detect

Proposes `worktree.share`: `${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed detect`, from the repo. One line per gitignored folder over 100 MB: `<path>\t<size>`.

- Options = listed ∪ current `worktree.share` (re-run).
- No options → no question, `share: []`.
- Else one **Question**, each folder an option with its size, all recommended: build outputs rebuilt in every worktree. Current ones pre-picked. Picked ones → `worktree.share`.
