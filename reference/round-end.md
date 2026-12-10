# Round end

PR flow only (**pr-flow → When**), after the task file holds `status: to-test` + sections. Shared by `/wa-code` and `/wa-feedback`. **Script**: every skill, any flow.

## Sequence

1. **One message**, both:
   - `round commit`: title, type, round paths + the task file (`files`: left out, written in the main checkout, **pr-flow → Files**).
   - `wa-pr-writer` mode `draft`: task file, base, PR number when one exists, template (`.github/pull_request_template.md`, else `{conventions}/pr.md`), `{conventions}/glossary.md`, `pr_language`, `pr_title_prefix`, reference dir, out file `{reports}/<key>/pr-body.md`. It reads the diff against base, not the commit.
2. `round publish`: base, type, PR number, the writer's title + body file, `build.command`.

- `#42 pushed · PR #140 · mergeable · <url>` → URL for the Report. `stop at pr-check` or failed on pr-check lines → resume the writer with the ❌ lines, publish again. Other `stop` → **Question**, files named.
- `board`, aborted before any push → release per **store → Locks** (abort), say why.
- Then `plan clear`.
- Subagents get the task file path only.

## Script

Any backend, any flow, every git and board job of a task. Flow read from config + origin (**pr-flow → When**). `round` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa-round`, Bash `timeout` 600000. No agent, no state: each call gets all its inputs, runs the job, returns one line, never decides. `<folder>` = repo root, or the task's worktree. `<n>` = number (`board`) or key (`files`).

```
round land <folder> <n> --slug <slug> --title "<t>" --summary "<s>" --file <temp file> --tasks <{tasks}> --prefix <branch.prefix> --base <branch.base> [--sprint "<name>" --sprint-branch <b>] [--size <s>] [--type <t>] [--blocked-by <n,…>]
round take <folder> <n> --base <branch.base> [--branch <b>] [--sprint-branch <b>] [--worktree <path>] [--claim coding|keep-state|none] [--dirty carry|stash] [--stack <blocker branch>]… [--stacked-at <sha>] [--unstack <sha>]
round commit <folder> <n> --title "<title>" --type <type> [--message "<m>"] [--body "<line>"]… [--remove] -- <path>…
round publish <folder> <n> --base <base> --type <type> [--pr <pr>] [--title "<t>" --body-file <f>] [--build "<build.command>"] [--stacked] [--blocked "<question>"] [--ready] [--remove]
round close <folder> <n> --base <base> --title "<t>" --type <type> [--branch <b>] [--commit] [--prepare | --split wa-split/<key> | --split-fallback "<reason>"] [--build "<build.command>"] [--stacked] [--sprint-branch <b>] [--strategy <s>] [--target <t>] [--delete-branch <d>] [--no-branch] [--worktree <path>] -- <path>…
round test-branch <folder> <name> --base <branch> --task <n>=<branch>[:<blocker n>]… [--sprint] [--fixes <sha,…>] [--build "<cmd>"] [--test "<cmd>"] [--dirty worktree] [--delete <branch>]…
round sprint <folder> <sprint branch> --base <branch.base> [--ship] [--strategy <s>] [--target <t>] [--delete-branch <d>] [--title "<t>" --body-file <f> --milestone "<Sprint>"]
```

- `land` — `board`, ends the grill. Sprint branch, task branch, task file pushed alone, fields, card reconciled.
- `take` — task branch checked out in `<folder>` or a new `--worktree`, synced. `board`: branch from the board, lock per `--claim`. `files`: `--branch <branch.prefix><key>`, created off the fork point, no lock. Sprint task → `--sprint-branch` (**git → Sprint branch**), created when missing (PR flow: on origin).
  - Stacked (**git → Stacking**) → `--stack` per open blocker branch, chained → last only; already stacked → `--stacked-at` = the recorded sha. Blocker merged → `--unstack <recorded sha>`.
  - `stacked on <branch> @ <sha>` → first line of `## Implementation`, written or updated. `unstacked` → line dropped.
- `commit` — given paths only. Message → **git → Commits**, from title + type; `--message` overrides. `files` PR flow: task file + backlog dropped (**pr-flow → Files**).
- `publish` — PR flow round, or `--ready`. Current branch. pr-check first, push, PR created (draft unless `--ready`) or edited, recorded (`board`: `link-pr`; `files`: `pr: <n>` in the main-checkout task file), reconciled (**pr-flow → Rounds**, **Reconcile**). `--stacked` → `--force-with-lease`. `--blocked` → push only, `board` + nothing to push → lock freed. `--ready` (`/wa-close`, any flow) → PR marked ready.
- `close` — PR flow, or `--commit`: commits the paths. PR flow: rebased when behind, rebuilt, pushed (`--stacked` → forced), reconciled; never merged, never `done`. Local flow: lands on `--sprint-branch`, else per `--strategy` (`close.*`). `commit.steps: on` → `--prepare`, then **steps → Split**, then `--split` or `--split-fallback`.
- `test-branch` — **git → Sprint test branch**, main checkout. Sprint: name `<sprint branch>-test`, `--base <sprint branch> --sprint`.
- `sprint` — sprint landing. `--ship`: PR flow → sprint PR onto `--base`; local flow → `--strategy` onto `--target`. Deletes the sprint test branch, kept while it holds fixes.
- Lines: `#42 on <branch> (base: <base>)` · `committed <sha> <subject>` · `nothing to commit` · `pushed <branch> · fields ok` · `pushed · blocked` · `released: nothing to push` · `ready to split · HEAD <sha>` · `landed <where>` · `test branch: <name> = <tasks>` · `skipped: 🔒 <owner> <age> | state <state> | busy at <path> | nothing to stack on <branch>` · `stop at <step>: …` · `failed at <step>: …`. Exit 3 = skipped.
- Lines after the first: `⚠️` / `⛔` → **components → Branch line** or **Landing**. `moved <sha> → <branch>` → **git → Sprint test branch → Moving fixes** step 4.
- `stop … conflict … · in progress` → left for you. Mechanical → resolve, `git add`, same call again. Other `stop … conflict` → aborted, **Question**, files named.
- `stop … dirty` → **Warning**: carry over, stash or stay? Pick → same call with `--dirty`. Never stash or discard yourself.
- `--remove` → the worktree goes once done. `worktree kept <path>` → dirty, say so.
- `card not moved: …` → reconcile.log: `board` **store → Rounds**, `files` **pr-flow → Reconcile**. `link-pr failed: …` → PR not recorded, say so.
