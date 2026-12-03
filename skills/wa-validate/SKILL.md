---
name: wa-validate
description: Reviews one task for /wa-close: one verifier pass over the whole diff, ends at to-close or back at to-test.
user-invocable: false
---

# /wa-validate

Internal: `/wa-close` runs it per task to review, never the user. One verifier pass over the whole diff, ends at `to-close` or back at `to-test`.

Read: voice, components, tasks, git, store

## Steps

1. **Take the task** from `/wa-close`: resolved, on its branch, lock held (`board`). Its `/wa-close` = the user's yes on the spec.
2. **Verify** — one `wa-verifier`, per **wa-code → Verify** (hunks, lenses, resume by agentId, fix loop).
   - Scope = cumulative diff: task branch → `branch.base..HEAD` + working tree. Else every file in `## Implementation` and each `## Feedback` round. Delta → only what moved since `## Review`.
   - Stacked task → diff from the stack point (**git → Stacking**).
   - `inline`-tagged hunks → flag as written without convention pass, harder look.
   - `review.when: each_round` → still run, over the cumulative diff. This pass counts.
3. **Check the sweep.**
   - `LENSES:` short of four ✓ → send back for the missing lens first. A lens skipped here is skipped for good.
   - Order by severity, keep lens tags.
   - `review.autofix: true` → fix loop per **wa-code → Verify**, cap 3 rounds. Not converging → stop, keep what's left open.
   - Record all in `## Review`, round `validation`.
4. **Runtime.**
   - `verify.mode: always` + autofix touched code → implementer re-drives the app.
   - Keep every `BEHAVIOR:` line of the implementer receipts, hand them back.
5. **Set state** per **store**.
   - Clean → `to-close`. Commit left to `/wa-close`.
   - Findings open → `to-test`: not closable. `board` → round end per **store → Rounds**: file `status:` + `## Review`, commit (**git → Commits**), push, lock released.
   - Findings open + autofix changed code + sprint task → rebuild the sprint test branch (**git → Sprint test branch**).
   - `board`, aborted before any push → `release <n> coding` alone.
6. **Hand back** to `/wa-close`, no report of its own. One of:
   - clean
   - clean + `BEHAVIOR:` lines
   - findings open, as **components → Findings**

## Never

- Never set `done`. That's `/wa-close`.
- Never land: no merge into sprint or base, no PR opened or marked ready, no branch deleted.
- Never commit or push, except the `board` round end on open findings.
- Never write code. Findings go to the implementer.
- Never hand back clean with findings open.
- Never ask about a finding: open findings go back, `/wa-feedback` next.
- Never shown in the `/` menu, never named to the user as a command.

## Next

- Back to `/wa-close`, the step after its review.
