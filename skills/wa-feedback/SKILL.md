---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-code or /wa-autopilot.
---

# /wa-feedback

Applies the user's notes on a coded task, without losing rules. Ends at `to-test`.

Read: voice, pr, phrasing, how-it-works, components, tasks, git, store

## Steps

1. **Resolve the task** per **tasks → Ids**.
   - On a test branch holding several tasks → **Test branch round** instead, nothing below.
   - No id → the `coding` task, else the most recent `to-test`. Ambiguous → ask.
   - Read config + task per **store**: criteria, `## Implementation`, `## Review`, `## Verification`.
   - `to-close` → review is stale. Apply notes, round ends `to-test`: needs a fresh review at `/wa-close`.
2. **Get on the right branch** (**git → Task branch**).
   - Code on `<branch.prefix><key>`, you're elsewhere → say which, switch only on yes.
   - On a test branch holding one task, clean tree → switch, no ask (**git → Sprint test branch → Leaving it**). Values tweaked there → carry over, they're feedback.
   - `board` → `git fetch` + pull first.
   - `stacked on:` line, blocker moved → rebase own commits onto its new tip, update the line (**git → Stacking**).
   - Task is a blocker with stacked dependents → say they go stale until their next round.
3. **Lock** — `board` → `claim <n> coding` (**store → Locks**).
   - PR ready → `gh pr ready --undo` before touching code.
4. **Triage** each note, one line each, bucket said out loud:
   - **defect** — misses criteria → fix, criteria unchanged.
   - **adjustment** — works, not what user wants → fix + update `## Acceptance criteria`.
   - **new scope** — never covered → don't code. Say it's a new task, propose `/wa-task <desc>`.
   - **rule** — durable preference ("always X", "never Y") → step 5, then adjustment.
   - Unclear → ask. Never widen scope.
   - Then `plan set`, one step per note to fix (**tasks → Plan**). No note to fix → no plan.
5. **Capture the rule** into `{conventions}/<module>.md`, module by what it governs (style, elegance, architecture-\*, testing, wording).
   - Word choice, rewritten string, tone fix → **voice → Learning**.
   - Draft the line in the module's voice, show it, write only on yes.
   - Never touch unrelated parts. Fits nowhere → free-form notes in `.whackagent/config.md`.
   - Resumed agents hold the old module → tell them which module and the new rule, or respawn fresh.
6. **Fix** — route each item (**Micro-fix**), say `inline` or `implementer` per item.
   - Mixed batch → inline ones yourself, dispatch the rest. One item never split across both.
   - **Inline** → **Micro-fix** steps.
   - **Implementer** → `wa-implementer` fix mode, one dispatch per coherent batch, sequential (builds collide).
     - Resume by `agentId` when you have one (**wa-validate → Autofix** resume rules): notes verbatim + triage, nothing else.
     - Else fresh, note the id: task ref, conventions dir, notes + triage, changed files from `## Implementation`, `build.command` / `build.test_command` / `lint.fix_command` if set, `autopilot: false`.
     - No id is normal (new session, `/wa-autopilot` run).
     - Tell it: fix only what's named, minimal diff, no explanatory comments, re-run build + tests.
     - Criteria moved → tell it, so the runtime check uses the new ones.
   - `RESULT: blocked` → ask its `BLOCKED:` question.
   - Each note done → `plan step`.
7. **Note round hunks** in `## Implementation`: `/wa-close` reviews the cumulative diff.
8. **Runtime check** per `verify.mode`:
   - `always` → re-driven in step 6 (you inline, implementer else), against updated criteria. Prior proof is void.
     - Fails → back to step 6. Can't run → ask.
     - Append to `## Verification`, keep earlier rounds.
   - `autopilot` / `off` → append `round <n>: manual validation — not run by agent`, `run: yours`.
9. **Log** — append to `## Feedback`: asked (user's words), triage, changes, verify verdict, rule captured, `inline` hunk tags.
   - Refresh `{reports}/<key>.md`.
   - `board` → `status: to-test`, commit (**git → Commits**), push, mergeable check (**store → Rounds**).
   - Aborted before any push → `release <n> coding --reset-to <state claimed from>` (+ `--unassign me` from `todo`).
   - Then `plan clear`.
   - Sprint task → rebuild + check out **git → Sprint test branch**.
10. **Report** → **components → Report**, feedback variant: `· round <n>` + **Asked**.

## Test branch round

Fast: fixes stay on the test branch, `/wa-close` moves them (**git → Sprint test branch → Moving fixes**).

1. **Owner** per note: the task whose branch holds the code. Spans several → one fix per task when separable, else the lowest task it needs. Unclear → ask.
2. **Each owner**:
   - `board` → `claim <n> coding`.
   - Triage, rule, fix: steps 4–6, on the test branch. Implementer: task ref, notes + triage, `autopilot: false`.
   - Build + tests green.
   - Commit `fix(#<n>): <what changed>` (**git → Sprint test branch → Fix commits**, author → **git → Commits**).
     - Adjustment → body `criteria: <new criterion>`, one line each, no criteria edit.
     - Rule captured → its own `fix(#<n>): rule <module>` commit, conventions file only.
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
- Local edits: wording, string, color, spacing, constant, in-file rename, condition tweak, param default, component variant.
- Triage = defect or adjustment.

Else, in doubt, or `review.inline_micro_fixes: false` → implementer.

Inline steps:
1. Read the governing module first: `style.md`, + `swiftui.md` for views, `elegance.md` for logic. Once per session.
2. Minimal diff, no explanatory comments.
3. Re-run build + tests (`build.command` / `build.test_command`, else language default). Red → fix or escalate.
4. `verify.mode: always` + a surface (UI) touched → drive the app. Can't from here → escalate.
5. Tag hunks `inline` in `## Feedback`.

Mid-fix needs a third file, a new type, or a layer call → stop, hand the whole item to the implementer.

## Never

- Never patch past micro-fix bounds. "Basically one line" is a claim, bounds are the test.
- Never skip review or runtime check because the change is small. Deferred ≠ skipped.
- Never leave an inline fix unbuilt, untested or untagged.
- Never code new scope disguised as feedback.
- Never apply feedback on a branch without the code, never on a test branch outside **Test branch round**.
- Never claim a check nobody ran.
- Never set `done`, never close. Never commit, except `board` round end and **Test branch round**. Never mark the PR ready, never merge.
- Never push mid-round.

## Ask

- Triage doubt, ambiguous note, `BLOCKED:` → **components → Question**.

## Next

- More notes → `/wa-feedback <id> <notes>`.
- Matches spec → `→ next: retest, then /wa-close 42`.
- Test branch round → `→ next: retest, then /wa-close <sprint or ids>`.
