---
name: wa-validate
description: Reviews one task for /wa-close: one verifier pass over the whole diff, ends at to-close or back at to-test.
user-invocable: false
---

# /wa-validate

Internal: `/wa-close` runs it per task to review, never the user. One verifier pass over the whole diff, ends at `to-close` or back at `to-test`.

Read: voice (User style, Tics), components (Findings, Question), tasks (Config and paths, States), pr-flow (Rounds, Files), store, round-end (Script)

## Steps

1. **Take the task** from `/wa-close`: resolved, on its branch, lock held (`board`), its `wa-git` `agentId`. Its `/wa-close` = the user's yes on the spec.
2. **Verify** — one `wa-verifier`, note `agentId`. Hand it the scope, never a hunk: `review.modules` paths, base, branch, `git diff --stat <base>...<branch>` list, task ref, toggles, `archtest.command` (`archtest.tool` ≠ `none`). It runs the diff itself.
   - Scope = cumulative diff: base = the PR base (`branch.base`, sprint branch), + working tree. No task branch → every file in `## Implementation` and each `## Feedback` round, as target files. Delta → base = the state `## Review` recorded.
   - Stacked task → base = the `stacked on:` sha in `## Implementation`.
   - `inline`-tagged work → flag as written without convention pass, harder look.
3. **Check the sweep.**
   - `LENSES:` short of four ✓ (`style`, `elegance`, `structure`, `correctness`) → send back for the missing lens first. A lens skipped here is skipped for good.
   - Order by severity, keep lens tags.
   - `review.autofix: true` → **Autofix**.
   - Record all in `## Review`, round `validation`.
4. **Runtime.**
   - `verify.mode: always` + autofix touched code → implementer re-drives the app.
   - Keep every `BEHAVIOR:` line of the implementer receipts, hand them back.
5. **Set state** per **store**.
   - Clean → `to-close`. Commit left to `/wa-close`.
   - Findings open → `to-test`: not closable. PR flow → round end per **pr-flow → Rounds**: file `status:` + `## Review`, then, in the task branch's folder, `round commit` (title, type, autofix paths; `board`: + the task file, **pr-flow → Files**), then publish, no body file: `board` → `round publish` (base, type, PR number, `build.command`, stacked → `--stacked`); `files` → `SendMessage` the `wa-git` (it reuses inputs from earlier jobs; add the rest): job `publish` (type, base, PR number, `build.command`). The push releases the lock.
   - Findings open + autofix changed code + sprint task → same `wa-git`, job `test-branch`: sprint branch, branches of its `to-test` / `to-close` tasks, board order.
   - `board`, aborted before any push → `release <n> coding` alone.
6. **Hand back** to `/wa-close`, no report of its own. One of:
   - clean
   - clean + `BEHAVIOR:` lines
   - findings open, as **components → Findings**

## Autofix

1. `SendMessage` the implementer the findings alone, re-verify.
2. Loop until clean or no progress, cap 3 rounds. Not converging → stop, keep what's left open.
3. `BLOCKED:` → **Ask**.

Resume, rounds 2+ — `SendMessage`, never respawn:
- Implementer → findings only.
- Verifier → files changed (stat) + its previous findings. Re-state each `fixed` / `still open` before new ones.
- Always add: `files changed since your last turn — re-read the ones listed; your memory of them is stale.`
- Past the 3-round cap → respawn fresh.
- `agentId` = handle (`a2f42843b98bdce70`), not a name. Note each one with its role. Lost → spawn fresh.

## Never

- Never set `done`. That's `/wa-close`.
- Never land: no merge into sprint or base, no PR opened or marked ready, no branch deleted.
- Never commit or push, except the PR flow round end on open findings.
- Never write code. Findings go to the implementer.
- Never respawn an implementer or verifier you can resume (**Autofix** → Resume).
- Never hand back clean with findings open.
- Never ask about a finding: open findings go back, `/wa-feedback` next.
- Never shown in the `/` menu, never named to the user as a command.

## Next

- Back to `/wa-close`, the step after its review.
