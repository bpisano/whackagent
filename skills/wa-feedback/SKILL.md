---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-autopilot.
model: opus
---

# /wa-feedback

Applies the user's notes on a coded task. Each note becomes a criterion the task must meet. Ends at `to-test`, or stays `to-close`. `wa` does the plumbing (task, branch, checks, task file, draft PR) and never refuses. You pilot: triage, rules, the coder.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out.

## Steps

1. **Open** — `wa feedback open "$ARGUMENTS"`: the task, its sections, JSON (`key`, `notes`, `round`, `files`, `take`, `mode`, `dir`, `dossier`).
   - Exit 3 `? which task` → pick from its list the task the user means, open again with its slug. Two fit → **Question**, best first.
   - `take` or `switch` → `wa feedback take <key>`: a dirty tree rides along, never asked.
2. **Triage** — split the notes into sentences. Each one, bucket said out loud:
   - **defect** — misses a criterion → fix.
   - **adjustment** — works, not what the user wants → fix + a new criterion in the user's words, replacing any it contradicts.
   - **new scope** — never covered → not coded: propose `/wa-task <desc>`.
   - **rule** — durable preference ("always X", "never Y") → *Rule*, then adjustment.
   - Never "already in place": the user saw the app. What they ask is not on screen yet.
3. **Fix** — the `wa-implementer` (model opus) that coded the task:
   - its `agentId` is known in this session → `SendMessage` it the notes, the triage, the new criteria.
   - else → a new one, prompt = the `dossier` file, the notes, the triage, the new criteria, the `wa check --key <key> <dir>` line.
   - `RESULT: blocked` → its question as a **Question**, answer by `SendMessage`.
4. **Deliver** — one call:
   ```
   wa feedback done <key> <<'EOF'
   === ASKED ===     the user's words
   === TRIAGE ===    one line a note
   === CHANGES ===   one line a fix
   === VERIFY ===    the coder's CRITERIA lines for the new criteria
   === RULE ===      rule captured, optional
   === CRITERIA ===  one line a defect or adjustment sentence, as a checkable criterion
   === REPLACES ===  criterion it contradicts, verbatim, optional
   === FILES ===     changed paths
   === REPORT ===
   <components → Report, feedback variant>
   EOF
   ```
   - `🔁 checks red` → `SendMessage` the coder the ❌ lines, again. Still red after 2 → add `--anyway`.
   - `needs_publish` → `wa feedback publish <key>`: the branch pushed, the draft body by script.
   - `⚠️ git: …` → sort it out with git in `dir` (facts given), then the same call again.
5. **Reply** — its output minus `WA-` lines into `{reports}/feedback-reply.md`, `wa say <file>` → reply = its output.

## Rule

Into `{conventions}/project.md`, under its topic section (`## UI`, `## Style`…), added if missing. Base modules read-only. Draft the line, show it, write only on yes.

## Never

- Never code yourself, even a one-liner: the coder does.
- Never ask before a push or a PR edit: the PR flow is the user's standing yes.
- Never widen scope, never set `done`.
- Never leave the user stuck: worst case one **Question**, your recommendation first, and you do it on yes.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <id>`.
