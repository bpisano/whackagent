---
name: wa-close
description: Finishes tested tasks: reviews them, shoots and checks the screens, writes the PR and the wiki, finalizes each branch.
model: opus
---

# /wa-close

Finalizes tested tasks, blocker first. Review, screenshots, PR text and wiki run side by side; then `wa` folds the fixups, pushes and marks the PR ready. `wa` never refuses: a red line says what to do, you do it.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa close`. Bash `timeout` 600000 on every call. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out.

## Steps

1. **Split the arguments** — leading task refs (id, slug, title, range, sprint) = REFS. The rest = NOTES: the user's instructions for this close.
2. **Open** — `wa open "<REFS>"`. Set in order + JSON. Nothing to close → say why, stop.
   - Exit 3 `? which task` → pick from its list the task the user means, open again with its slug. Two fit → **Question**, best first.
3. **Take** — each task, `wa take <key>`: a dirty tree rides along. NOTES say stash → `--stash`.
   - `conflict … in progress` → resolve it: keep both sides, follow the blocker's latest code, `git add`, same call again. Only a true product choice → **Question**, files named, recommendation first.
   - `⚠️ git: …` → sort it out with git (facts given), same call again.
4. **Side by side** — in one message, per task: *Review*, *Shots*, *PR text*, *Wiki*. Several tasks → all of them at once.
5. **Fixes** — review findings and shot `❌` verdicts go to one `wa-implementer` (model opus): `SendMessage` the task's coder when known, else a new one with the task file and the findings. Each fix = a `fixup!` commit. Then:
   - findings → the verifier again, once (`SendMessage`).
   - `❌` verdicts → `wa-screenshot` again, `Only` = those ids, `after` side.
   - Two rounds at most; still open → keep them as `⚠️` for the reply.
6. **Record the review** — `wa reviewed <key> --autofixed`, stdin = one line per finding `<emoji> <path>:<line> — [<lens>] <problem> → <fix>`, fixed ones `✅ fixed · <path>:<line> — [<lens>] <problem>`. Clean → empty stdin.
7. **Finalize** — `wa finalize <key> --wiki <pages> [--glossary]`, or `--wiki-none "<why>"`. It checks the build, folds the fixups into their steps, pushes.
   - `🔁 build red` → the coder with the ❌ lines, again. Still red after 2 → add `--anyway`.
   - `stop … dirty: <files>` → they are the task's work: same call with `--include <files>`.
   - `stop … unmerged` → **Question**, say what would be lost.
8. **Publish** — `SendMessage` the writer the shot list (`id · side · path`): it places the markers, reruns pr-check. Then `wa publish <key> --title <t> --body-file <f>`: shots attached, PR ready. `stop at pr-check` → the writer the ❌ lines, again.
9. **Finish** — `wa finish`, once. Reply to `{reports}/close-reply.md`: its output minus `WA-` lines, each `⚠️` left (finding, shot verdict, red check), **Glossary rows** from *Wiki*, one line per NOTE, per **components → Close report**. `wa say <file>` → reply = its output.

## Review

One `wa-verifier` (model sonnet): `modules` = config `review.modules`, task file, Take's `review_pack`, `review.public_doc`, `archtest.command` when set, NOTES. Findings 🔴 / 🟠 → *Fixes*. 🟡 → recorded, not fixed.

## Shots

Config `pr_screenshots.mode` not `off` → one `wa-screenshot` (model sonnet): task file (criteria and feedback pick the shots), diff range, glossary, `surfaces:`, `{wiki}/screenshots.md`, out dir `{reports}/<key>/shots/`. Its `VERDICTS:` `❌` lines → *Fixes*.

## PR text

PR flow → one `wa-pr-writer` (model sonnet): repo root, task file, base, PR number, template, glossary, `pr_language`, `pr_title_prefix`, out file `{reports}/<key>/pr-body.md`, NOTES. It returns a body without shots, then waits for the list (step 8).

## Wiki

One `wa-wiki` (model sonnet), mode `close`: repo root, `wiki`, `conventions`, `compress_wiki`, task file, diff range (`<base>..HEAD`), NOTES. `PAGES: none` + its reason → `--wiki-none`. `RESULT: question` → its **Question**, answer by `SendMessage`.

## Never

- Never ask before a push or a PR change: the PR flow is the user's standing yes.
- Never commit, push, merge, set `done` or delete a branch yourself: `wa` does. Never `gh pr merge`.
- Never end the turn while an agent runs.
- Never leave a conflict unresolved: resolve it, or ask on a true product choice.
- Never leave the user stuck: worst case one **Question**, your recommendation first, and you do it on yes.

## Next

- `finish` prints it.
