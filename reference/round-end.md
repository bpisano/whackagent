# Round end

PR flow only (**pr-flow → When**), after the task file holds `status: to-test` + sections. Shared by `/wa-code` and `/wa-feedback`.

## Sequence

In order:
1. `wa-git` job `commit`: task file, title, type, round paths + the task file (`files`: left out, written in the main checkout, **pr-flow → Files**).
2. `wa-pr-writer` mode `draft`: task file, base, PR number when one exists, template (`.github/pull_request_template.md`, else `{conventions}/pr.md`), `{conventions}/glossary.md`, `pr_language`, `pr_title_prefix`, reference dir, out file `{reports}/<key>/pr-body.md`.
3. `wa-git` job `publish`: task file, type, the writer's title + body file, base, PR number, `build.command`. New PR, `files` → `pr: <n>` in the task file (**pr-flow → Rounds**).

- `#42 pushed · PR #140 · mergeable` → PR URL for the Report. `stop` → **Question**, files named. Failed on pr-check lines → resume the writer with them, publish again.
- `board`, aborted before any push → release per **store → Locks** (abort), say why.
- Then `plan clear`.
- Subagents get the task file path only.
