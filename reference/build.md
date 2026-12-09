# Build

Builds the plugin runs itself: worktree setup, Apple build flags. Config `worktree.share`, `build.command`.

## Runs

Every build, test, lint, archtest a plugin agent or micro-fix runs → agent `wa-build`. It alone applies **Seed** and **Xcode cache** to them. wa-screenshot builds to shoot, not to check: keeps its own. wa-git keeps its conflict rebuild and test-branch build until moved.

- Payload: kind `build` | `test` | `lint` | `archtest`, working folder, key (task key, `42`, from the task ref the caller holds; wa-commit-split → `split-<key>`), the kind's command when set (`build.command`, `build.test_command`, `lint.fix_command`, `archtest.command`), Apple project + scheme or none, `lint` → touched files.
- One wa-build per worktree and caller: spawned on the first run, later runs → `SendMessage` to it. Caller needs `Agent` + `SendMessage` in `tools:`.
- Reply = its return, as is: `✅ build 42s`, or each error + cause + log path. Never open the log for a line the reply holds.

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

## Xcode cache

Every Apple build the plugin runs itself, main checkout too: XcodeBuildMCP `extraArgs`, raw `xcodebuild`. Add:

```
COMPILATION_CACHE_ENABLE_CACHING=YES
COMPILATION_CACHE_CAS_PATH=<home>/Library/Developer/Xcode/DerivedData/CompilationCache.noindex
```

- `<home>` = `$HOME` expanded: `extraArgs` gets no shell, `~` stays literal.
- One cache for every worktree: content-addressed, path-independent, parallel-safe.
- `build.command` set → the project builds itself: only **Seed** applies.
