---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-autopilot.
model: sonnet
---

# /wa-feedback

Applies the user's notes on a coded task without losing rules. Ends at `to-test`, or stays `to-close` (ready to merge). `wa` runs the plumbing and the gates (task, branch, checks, task file, PR). You pilot: triage, rules, one coder agent.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call: it builds, it returns when done. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out (no `grep -v`). Exit 1 = stop, the message says why and what to run.
Exit 4 `🔧 repair` → one `wa-repair` (model sonnet), prompt = its WA-JSON, other tasks go on. `REPAIRED` → run its `AGAIN`. `STUCK`, or exit 4 again on that task → **Question**.

## Steps

1. **Open** — `wa feedback open "$ARGUMENTS"`: the task, its sections, JSON (`key`, `notes`, `round`, `files`, `take`, `mode`, `dir`).
   - Exit 3 `? which task` → pick from its list the task the user means (title, summary, sprint, this conversation), open again with its slug. Two fit → **Question**, best first.
   - `mode: worktree` → the code lives in `dir`, the task's worktree: the user's checkout stays as is.
   - `mode: test-branch-round` → *Test branch round*, nothing below.
   - `take` or `switch` → `wa feedback take <key>`: dirty tree carried, never asked.
   - Ambiguous task → **Question**.
2. **Triage** each note, one line each, bucket said out loud:
   - **defect** — misses criteria → fix, criteria unchanged.
   - **adjustment** — works, not what the user wants → fix + new criterion replacing any it contradicts.
   - **new scope** — never covered → not coded: propose `/wa-task <desc>`.
   - **rule** — durable preference ("always X", "never Y") → *Rule*, then adjustment.
   - Unclear → **Question**. Never widen scope.
3. **Fix** — one `wa-implementer` (model sonnet), fix mode, works in `dir`: task file, conventions, notes + triage, JSON `files`, `wa check --key <key> <dir>` line. Each fix = `git commit --fixup=<step sha>`. Resume a known `agentId` with `SendMessage`.
   - `RESULT: blocked` → its question as a **Question**, answer by `SendMessage`.
4. **Deliver** — one call:
   ```
   wa feedback done <key> <<'EOF'
   === ASKED ===     the user's words
   === TRIAGE ===    one line a note
   === CHANGES ===   one line a fix
   === VERIFY ===    runtime verdict (absent → "manual validation")
   === RULE ===      rule captured, optional
   === CRITERIA ===  new criterion, optional
   === REPLACES ===  criterion it contradicts, verbatim
   === FILES ===     changed paths
   === REPORT ===
   <components → Report, feedback variant>
   EOF
   ```
   - `⛔ checks red` → `SendMessage` the coder the ❌ lines, again. `stop at report` → fix the prose, again.
   - `needs_publish` → one `wa-pr-writer` (model sonnet), mode `draft`, JSON `writer`, then `wa feedback publish <key> --title <t> --body-file <f>`. `stop at pr-check` → `SendMessage` the writer the ❌ lines.
5. **Reply** — its output minus `WA-` lines into `{reports}/feedback-reply.md`, `wa say <file>` → reply = its output.

## Rule

Into `{conventions}/project.md`, under its topic section (`## UI`, `## Style`…), added if missing. Base modules read-only. Word choice, rewritten string → **voice → Learning**. Draft the line, show it, write only on yes.

## Test branch round

Fixes stay on the test branch, `/wa-close` moves them. JSON `tasks` = the branches it holds.

1. **Owner** per note: the task whose branch holds the code. Spans several → one fix per task when separable, else the lowest it needs. Unclear → **Question**.
2. **Each owner** — triage, rule, fix (steps 2–3) on the test branch, then `wa check --key <key> .` green, then:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-round commit <repo> <key> --title "<t>" --type <type> --message "fix(#<key>): <what changed>" [--body "criteria: <new criterion>"]… -- <paths>
   ```
   Adjustment → `--body`, one each. Rule → its own commit, `fix(#<key>): rule <module>`.
3. **Report** → **components → Report**, test branch round.

No push, no task file edit, no PR edit, no review there.

## Never

- Never read or edit the plugin's own files (`${CLAUDE_PLUGIN_ROOT}`), never offer to. A `wa` failure that isn't the task's code (tooling, plugin bug) → one line in the report, the task stays where it is, go on with the others: not a question.
- Never ask before a push or a PR (draft, edit, ready): the project's PR flow is the user's standing yes. `wa` publishes, you go on.
- Never code yourself: the coder does, even a one-liner.
- Never commit, push or touch git state yourself but in *Test branch round*: `wa`.
- Never widen scope, never set `done`.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <id>`.
