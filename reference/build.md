# Build

Builds the plugin runs itself: worktree setup, Apple build flags. Config `worktree.share`, `build.command`.

## Seed

Right after a `git worktree add` the plugin builds in, before its first build: `${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed seed <worktree>`.

- Clones each `worktree.share` path from the main checkout. Missing there, or already in the worktree → skipped.
- Fills every empty submodule, nested too, at the worktree's commit: local clone of the main checkout's submodule, fetch from its remote when the commit is missing. Shared `.git/config` untouched.
- Warning on stderr → the build still runs, from scratch. Never stop for it.
- Worktree without a build (grill, test-branch merge) → never seeded.

## Detect

Proposes `worktree.share`: `${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed detect`, from the repo. One line per gitignored folder over 100 MB: `<path>\t<size>`.

- Options = listed ∪ current `worktree.share` (re-run).
- No options → no question, `share: []`.
- Else one **Question**, each folder an option with its size, all recommended: build outputs rebuilt in every worktree. Current ones pre-picked. Picked ones → `worktree.share`.

## Xcode cache

Every Apple build the plugin runs itself, main checkout too: XcodeBuildMCP `extraArgs`, raw `xcodebuild`. Add:

```
COMPILATION_CACHE_ENABLE_CACHING=YES
COMPILATION_CACHE_CAS_PATH=<home>/Library/Developer/Xcode/DerivedData/CompilationCache.noindex
```

- `<home>` = `$HOME` expanded: `extraArgs` gets no shell, `~` stays literal.
- One cache for every worktree: content-addressed, path-independent, parallel-safe.
- `build.command` set → the project builds itself: only **Seed** applies.
