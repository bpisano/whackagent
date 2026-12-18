---
name: wa-close
description: Finishes tested tasks: reviews and fixes them, writes the PR, shoots and checks the screens, syncs the wiki, finalizes each branch.
model: opus
---

# /wa-close

Finalizes tested tasks, blocker first. A `wa-captain` runs the close in a fresh context; you relay it.

Read: voice, components

## Steps

1. **Start** — one `wa-captain` (`whackagent:wa-captain`), background. Prompt: `Command: wa-close` · `Args: $ARGUMENTS` · `Project: <cwd>`. End the turn with one line: what it closes.
2. **User writes mid-run** — about the close → `SendMessage` the captain their words, one line back. Else answer them yourself.
3. **Captain returns**
   - `QUESTIONS` → each one **Question**, recommendation first. Answers → `SendMessage` the captain, back to 3.
   - Else reply in your words per **components → Close report**, from `FINISH`: each `WARNINGS` line, `GLOSSARY` as **Glossary rows**, one line per NOTE of the args. No file, no `wa say`. The end-of-turn hook checks the voice.
4. **Captain's finish notice** after its return was relayed → one short line ("already reported above", user's language), never the report again.

## Run

The captain's block. Shots and wiki run in the background while you review, fix and write the PR; then `wa` folds the fixups, pushes and marks the PR ready. `wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa close`. Bash `timeout` 600000 on every call. Every call prints lines, then `WA-JSON: {…}`: read it, never filter it out. `wa` never refuses: a red line says what to do, you do it.

1. **Split the arguments** — leading task refs (id, slug, title, range, sprint) = REFS. The rest = NOTES: the user's instructions for this close.
2. **Open** — `wa open "<REFS>"` (NOTES say stash → `--stash`). Set in order + JSON. Nothing to close → say why, stop. One task → already taken: JSON `taken`, skip 3.
   - Exit 3 `? which task` → pick from its list the task the user means, open again with its slug. Two fit → **Question**, best first.
3. **Take** — each task, `wa take <key>`: a dirty tree rides along. NOTES say stash → `--stash`.
   - `conflict … in progress` → resolve it: keep both sides, follow the blocker's latest code, `git add`, same call again. Only a true product choice → **Question**, files named, recommendation first.
   - `⚠️ git: …` → sort it out with git (facts given), same call again.
4. **Background** — Take's `tier` (care by the real diff) decides. In one message, per task: *Shots*; *Wiki* unless `quick`; `careful` → *Reviewer* too. Then go on, never wait for them.
5. **Review** — `quick` → none: the coder walked the criteria, scripts check the rest. `careful` → the *Reviewer*'s findings, at step 7. `normal` → yourself: every `review_modules` file of Take's JSON, then its `review_pack` (criteria + whole diff). `archtest.command` set → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-build archtest`. Lenses: style, elegance, structure, correctness against each criterion. `review.public_doc: false` → no doc finding.
   - 🔴 / 🟠 → **Fixes**. 🟡 → recorded, not fixed.
6. **PR text** — PR flow → **PR text**.
7. **Wait** — an agent still running → end the turn with one line; their result wakes you. Never poll files or processes, never sleep.
   - Shot `❌` verdicts → fix them (`wa fixup <key>`), `SendMessage` the screenshot agent `Only` = those ids, once. Still `❌` → `⚠️` for the reply.
8. **Record the review** — `wa reviewed <key> --autofixed`, stdin = one line per finding `<emoji> <path>:<line> — [<lens>] <problem> → <fix>`, fixed ones `✅ fixed · <path>:<line> — [<lens>] <problem>`. Clean → empty stdin.
9. **Finalize** — tasks on different stacks: in parallel, one Bash call each in one message, at most `parallel.max`. Same stack: blocker first. `wa finalize <key> --wiki <PAGES paths> [--glossary]`, or `--wiki-none "<why>"` (`quick`: `--wiki-none "quick: no new file"`). It checks the build, folds the fixups into their steps, pushes.
   - `🔁 build red` → fix the ❌ lines, again. Still red after 2 → add `--anyway`.
   - `stop … dirty: <files>` → they are the task's work: same call with `--include <files>`.
   - `stop … unmerged` → **Question**, say what would be lost.
10. **Publish** — shot markers into the body (**PR text → Place**), `pr-check` again, then `wa publish <key> --title <t> --body-file <f>`: shots attached, PR ready. `stop at pr-check` → fix the ❌ lines, again.
11. **Finish** — `wa finish`, once.

## Fixes

🔴 / 🟠 of one task → fix it yourself, `wa fixup <key>`. Several tasks with some → one `wa-implementer` (model opus) each, background, in one message: key, `dir`, the findings, "fixes round: `wa fixup <key>`, checks through `wa check`". Never a general-purpose agent.

## Shots

Config `pr_screenshots.mode` not `off` → one `wa-screenshot` (model sonnet), background: task file (criteria and feedback pick the shots), diff range, glossary, `surfaces:`, `{wiki}/screenshots.md`, out dir `{reports}/<key>/shots/`, the tool's absolute path `${CLAUDE_PLUGIN_ROOT}/scripts/wa`.

## Reviewer

`careful` only. One `wa-reviewer` (model opus), background: `review_modules`, `review_pack`, `tier_why`, `archtest.command` when set, NOTES. Its 🔴 / 🟠 → **Fixes**.

## Wiki

One `wa-wiki` (model sonnet), background, mode `close`: Take's `dir`, Take's `wiki` and `conventions` (pages written there, never the config's paths), `compress_wiki`, task file, diff range (`<base>..HEAD`), NOTES. `PAGES: none` + its reason → `--wiki-none`. `RESULT: question` → its **Question**, answer by `SendMessage`.

## PR text

1. **Read** `${CLAUDE_PLUGIN_ROOT}/reference/` `pr.md`, `phrasing.md`, `how-it-works.md`; the glossary; the template; `## Pull requests` of `.whackagent/config.md` (it wins over `pr.md`).
2. **Signals** — `${CLAUDE_PLUGIN_ROOT}/scripts/pr-check signals <base>` in `dir`: every rule there holds.
3. **Write** title (**pr → Titles**) and body (**pr → Body**) to `{reports}/<key>/pr-body.md`, `pr_language`, `pr_title_prefix`. Truth from the diff and `## Context / Decisions`.
4. **Check** — `pr-check check <file> <base>` until green.

**Place** — per shot id that came out, one `<!-- shot:<id> -->` line: changed screen → `## Screenshots`; a part or behavior one `Changes` fold explains → inside it. No shot → no marker, no screenshots section.

## Never

- Never run the close in the user's session: the captain does. Never poll it: its return wakes you.
- PR text: the captain writes it, never an agent.
- Never ask before a push or a PR change: the PR flow is the user's standing yes.
- Never commit but `fixup!` commits. Never push, merge, set `done` or delete a branch yourself: `wa` does. Never `gh pr merge`.
- Never leave a conflict unresolved: resolve it, or ask on a true product choice.
- Never leave the user stuck: worst case one **Question**, your recommendation first, and you do it on yes.

## Next

- `finish` prints it.
