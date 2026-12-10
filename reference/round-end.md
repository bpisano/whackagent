# Round end

PR flow only (**pr-flow → When**), after the task file holds `status: to-test` + sections. Shared by `/wa-code` and `/wa-feedback`.

## Sequence

1. **One message**, both:
   - `round commit`: title, type, round paths + the task file (`files`: left out, written in the main checkout, **pr-flow → Files**).
   - `wa-pr-writer` mode `draft`: task file, base, PR number when one exists, template (`.github/pull_request_template.md`, else `{conventions}/pr.md`), `{conventions}/glossary.md`, `pr_language`, `pr_title_prefix`, reference dir, out file `{reports}/<key>/pr-body.md`. It reads the diff against base, not the commit.
2. Publish, with the writer's title + body file:
   - `board` → `round publish`: base, type, PR number, `build.command`.
   - `files` → `wa-git` job `publish`: task file, type, base, PR number, `build.command`. New PR → `pr: <n>` in the task file (**pr-flow → Rounds**).

- `#42 pushed · PR #140 · mergeable` (`round`: `· <url>`) → PR URL for the Report. `stop at pr-check` or failed on pr-check lines → resume the writer with the ❌ lines, publish again. Other `stop` → **Question**, files named.
- `board`, aborted before any push → release per **store → Locks** (abort), say why.
- Then `plan clear`.
- Subagents get the task file path only.

## Script

`round` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa-round`, Bash `timeout` 600000. No agent: it runs the job, returns one line. `<folder>` = repo root, or the task's worktree.

```
round take <folder> <n> --base <base> [--worktree <path>] [--claim coding|keep-state|none] [--dirty carry|stash]
round commit <folder> <n> --title "<title>" --type <type> [--message "<m>"] [--body "<line>"]… [--remove] -- <path>…
round publish <folder> <n> --base <base> --type <type> [--pr <pr>] [--title "<t>" --body-file <f>] [--build "<build.command>"] [--stacked] [--blocked "<question>"] [--remove]
```

- `take` — `board` only, task not stacked (stack → `wa-git` job `branch`). Lock, task branch, checked out in `<folder>` or a new `--worktree`. Base = sprint branch (**git → Sprint branch**), else `branch.base`.
- `commit` — given paths only. Message → **git → Commits**, from title + type; `--message` overrides.
- `publish` — `board` only, current branch. pr-check first, push, draft PR created or edited, card moved (**store → Rounds**). `--stacked` → `--force-with-lease`. `--blocked` → push only, nothing to push → lock freed.
- Lines: `#42 on <branch> (base: <base>)` · `committed <sha> <subject>` · `nothing to commit` · `pushed · blocked` · `released: nothing to push` · `skipped: 🔒 <owner> <age> | state <state> | busy at <path>` · `stop at <step>: …` · `failed at <step>: …`. Exit 3 = skipped.
- `--remove` → the worktree goes once done. `worktree kept <path>` → dirty, say so.
- `card not moved: …` → **store → Rounds**, reconcile.log.
