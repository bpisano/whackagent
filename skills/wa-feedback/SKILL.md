---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-code or /wa-autopilot.
---

# /wa-feedback

Applies the user's notes on a coded task, without losing rules. Ends at `to-test`.

Read: voice (User style, Tics, Learning), components (Warning, Question, Report, Branch line, Status line, Next), tasks (Config and paths, States, Ids, Plan), pr-flow (When), store, round-end (Sequence, Script), build (Runs)

## Steps

1. **Resolve the task** per **tasks → Ids**.
   - Test branch holding several tasks → **Test branch round**, nothing below.
   - No id → the `coding` task, else the most recent `to-test`. Ambiguous → ask.
   - Read config + task per **store**: criteria, `## Implementation`, `## Review`, `## Verification`.
   - `to-close` → review goes stale, round ends `to-test`.
2. **Get on the right branch** — `branch.per_task: false` → stay.
   - Code on `<branch.prefix><key>`, you're elsewhere → say which, switch only on yes.
   - On a test branch holding one task → switch, no ask. Dirty → `carry`: tweaked values are feedback.
   - `board`, not stacked → `round take <repo root> <n> --base <base>` (**round-end → Script**): lock + branch, step 3 done. `skipped` → say it, stop.
   - `files` or stacked → one `wa-git`, job `branch`: repo root, `<n>` or key, backend, `branch.*`, sprint, task file, `${CLAUDE_PLUGIN_ROOT}/reference/`. Note its `agentId`: later jobs → `SendMessage`. `restacked @ <sha>` → update the `stacked on:` line.
   - Echo the line. `stop … dirty` → **Warning**: carry over, stash or stay? Pick → same call again (`take`: `--dirty`). `stop … conflict` → **Question**, files named.
   - Blocker with stacked dependents → say they go stale until their next round.
3. **Lock** — `board`, stacked → `claim <n> coding` (**store → Locks**).
   - PR ready → `gh pr ready --undo` before touching code.
4. **Triage** each note, one line each, bucket said out loud:
   - **defect** — misses criteria → fix, criteria unchanged.
   - **adjustment** — works, not what user wants → fix + update `## Acceptance criteria`.
   - **new scope** — never covered → don't code. Say it's a new task, propose `/wa-task <desc>`.
   - **rule** — durable preference ("always X", "never Y") → step 5, then adjustment.
   - Unclear → ask. Never widen scope.
   - Note's code unknown → one Grep, output < 30 lines. More → one `wa-scout` question (repo root, `{conventions}`, `{wiki}`, task file), then `SendMessage`.
   - Then `plan set`, one step per note to fix (**tasks → Plan**). No note to fix → no plan.
5. **Capture the rule** into `{conventions}/project.md`, under its topic section (`## UI`, `## Style`…), section added if missing. Base modules read-only.
   - Word choice, rewritten string, tone fix → **voice → Learning**.
   - Draft the line, show it, write only on yes.
   - Never touch unrelated parts.
   - Resumed agents → tell them the new rule, or respawn.
6. **Fix** — route each item (**Micro-fix**), say `inline` or `implementer` per item.
   - Mixed batch → inline ones yourself, dispatch the rest. One item never split across both.
   - **Inline** → **Micro-fix** steps.
   - **Implementer** → `wa-implementer` fix mode, one dispatch per coherent batch, sequential (builds collide).
     - Resume by `agentId` when you have one (**wa-validate → Autofix** resume rules): notes verbatim + triage, nothing else.
     - Else fresh, note the id: task ref, conventions dir, notes + triage, changed files from `## Implementation`, `build.command` / `build.test_command` / `lint.fix_command` if set, `autopilot: false`.
     - Criteria moved → tell it, so the runtime check uses the new ones.
   - `RESULT: blocked` → ask its `BLOCKED:` question.
   - Each note done → `plan step`.
7. **Note round hunks** in `## Implementation`.
8. **Runtime check** per `verify.mode`:
   - `always` → re-driven in step 6 against updated criteria, prior proof void.
     - Fails → back to step 6. Can't run → ask.
     - Append to `## Verification`, keep earlier rounds.
   - `autopilot` / `off` → append `round <n>: manual validation — not run by agent`, `run: yours`.
9. **Log** — append to `## Feedback`: asked (user's words), triage, changes, verify verdict, rule captured, `inline` hunk tags.
   - Refresh `{reports}/<key>.md`, `voice-check --ai` (**voice → Readers**).
   - PR flow → `status: to-test`, then **round-end → Sequence**.
   - Else → `plan clear`.
   - Sprint task → `wa-git` job `test-branch`: sprint branch, branches of the sprint's `to-test` / `to-close` tasks, board order. Its line → **Branch line**.
10. **Report** → **components → Report**, feedback variant: `· round <n>` + **Asked**.

## Test branch round

Fast: fixes stay on the test branch, `/wa-close` moves them.

1. **Owner** per note: the task whose branch holds the code. Spans several → one fix per task when separable, else the lowest task it needs. Unclear → ask.
2. **Each owner**:
   - `board` → `claim <n> coding`.
   - Triage, rule, fix: steps 4–6, on the test branch. Implementer: task ref, notes + triage, `autopilot: false`.
   - Build + tests green.
   - `round commit` (**round-end → Script**): owner's `<n>`, title, `--message "fix(#<n>): <what changed>"`, the fix's paths.
     - Adjustment → `--body "criteria: <new criterion>"`, one each, no criteria edit.
     - Rule captured → its own commit, `fix(#<n>): rule <module>`, conventions file only.
   - `board` → `release <n> coding --reset-to to-test`.
   - `plan clear`.
3. **Rebuild** the binary or app (`build.command`).
4. **Report** → **components → Report**, test branch round.

Nothing else: no push, no task file edit, no PR edit, no report file, no review, no runtime check.

## Micro-fix

Inline only when **all** hold:
- ≤ 2 files, ≤ ~20 changed lines.
- No new file, type or folder.
- No layer/boundary call, public API, concurrency/async change, new dependency.
- Local edits: wording, color, spacing, constant, in-file rename, condition, param default, variant.
- Triage = defect or adjustment.

Else, in doubt, or `review.inline_micro_fixes: false` → implementer.

Inline steps:
1. Read the governing module first: `style.md`, + `swiftui.md` for views, `elegance.md` for logic. Once per session.
2. Minimal diff, no explanatory comments.
3. Re-run build + tests → `scripts/wa-build` (**build → Runs**). Red → fix or escalate.
4. `verify.mode: always` + a surface (UI) touched → drive the app. Can't from here → escalate.
5. Tag hunks `inline` in `## Feedback`.

Bounds broken mid-fix → stop, whole item to the implementer.

## Never

- Never patch past micro-fix bounds. "Only one line" is a claim, bounds are the test.
- Never skip review or runtime check because the change is small. Deferred ≠ skipped.
- Never leave an inline fix unbuilt, untested or untagged.
- Never code new scope disguised as feedback.
- Never apply feedback on a branch without the code, never on a test branch outside **Test branch round**.
- Never claim a check nobody ran.
- Never set `done`, never close. Never commit or push yourself: `round` or `wa-git`, PR flow round end and **Test branch round** only. Never mark the PR ready, never merge.
- Never push mid-round.

## Ask

- Triage doubt, ambiguous note, `BLOCKED:` → **components → Question**.

## Next

- More notes → `/wa-feedback <id> <notes>`.
- Matches spec → `→ next: retest, then /wa-close 42`.
- Test branch round → `→ next: retest, then /wa-close <sprint or ids>`.
