# Build

Builds the plugin runs itself: worktree setup, Apple build flags. Config `worktree.share`, `build.command`.

## Runs

Every build, test, lint, archtest a plugin agent or micro-fix runs → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-build`, Bash `timeout` 600000. It alone applies **Seed** and **Xcode cache** to them. wa-screenshot builds to shoot, not to check: keeps its own. `wa-round publish` rebuilds through it after a conflict rebase. wa-git keeps its close rebuild and test-branch build until moved.

```
wa-build <kind> <folder> <key> "<command>" [--files <file>…]
```

- kind `build` | `test` | `lint` | `archtest`. key = task key (`42`, from the task ref the caller holds; wa-commit-split → `split-<key>`).
- command = the kind's config value handed in (`build.command`, `build.test_command`, `lint.fix_command`, `archtest.command`), `""` when empty. `lint` → `--files` + touched files.
- Output = the reply, as is: `✅ build 42s`, or error lines verbatim + `log: <path>`. Never open the log for a line the output holds.
- Exit 2 (`❌ test · no test command`, no folder, no simulator) → nothing ran: report it, never build another way.
- `· timed out` → run once more: the build resumes where it stopped.
- Apple app built → `<git-dir>/whackagent/DerivedData/Build/Products/Debug-<platform>/<App>.app`, `<git-dir>` = `git rev-parse --path-format=absolute --git-dir` in the folder.

## Seed

`${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed seed <worktree>`. wa-build runs it on its first run in a linked worktree (marker `<common>/whackagent/seeded/<name>`). Other worktree the plugin builds in → right after `git worktree add`.

- Clones each `worktree.share` path from the main checkout, and its `<common>/whackagent/DerivedData` into the worktree's git dir. Missing there, or already in the worktree → skipped.
- Warning on stderr → the build still runs, from scratch. Never stop for it.
- Worktree without a build (grill, test-branch merge) → never seeded.

## Detect

Proposes `worktree.share`: `${CLAUDE_PLUGIN_ROOT}/scripts/wa-worktree-seed detect`, from the repo. One line per gitignored folder over 100 MB: `<path>\t<size>`.

- Options = listed ∪ current `worktree.share` (re-run).
- No options → no question, `share: []`.
- Else one **Question**, each folder an option with its size, all recommended: build outputs rebuilt in every worktree. Current ones pre-picked. Picked ones → `worktree.share`.

## Xcode cache

Every Apple build the plugin runs itself, main checkout too. wa-build adds it; any other raw `xcodebuild` too:

```
COMPILATION_CACHE_ENABLE_CACHING=YES
COMPILATION_CACHE_CAS_PATH=<home>/Library/Developer/Xcode/DerivedData/CompilationCache.noindex
```

- `<home>` = `$HOME` expanded: `~` stays literal in an argument.
- One cache for every worktree: content-addressed, path-independent, parallel-safe.
- wa-build also passes `-skipPackagePluginValidation` and `-derivedDataPath <git-dir>/whackagent/DerivedData`: the next build in the folder is incremental, the main checkout has the same layout for **Seed**, removing the worktree removes it.
- `build.command` set → the project builds itself: only **Seed** applies.
