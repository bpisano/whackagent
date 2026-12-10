---
name: wa-autopilot
description: Codes several tasks unattended, in parallel when they don't overlap.
---

# /wa-autopilot

`/wa-code` unattended, over a batch. Independent tasks run in parallel, one git worktree each. Ends on a test branch with every feature.

Read: voice (User style, Tics), components (Task line, Warning, Question, Plan, Report, Branch line, Batch report), tasks (Config and paths, States, Ids, Sprints, Blockers, Plan), pr-flow (When), store, round-end (Sequence, Script)

## Steps

1. **Resolve the batch** (**tasks → Ids**, **tasks → Sprints**).
   - Ids, ranges, lists, sprint names, mixed, any order.
   - No arg → every `todo` task. User present → confirm the list first.
   - Sprint → its `todo` tasks, backlog order. Echo what's left out and why (`Login refacto → #42 · #43 (2 todo, 2 already to test)`). No `todo` → say so, stop.
   - `draft` → drop, point to `/wa-task`. Other states → drop, say so.
2. **Place blockers** — stack: a delivered, unlanded blocker → the dependent starts from its branch.
   - Blocker in batch → it runs first; dependent in a later wave, stacked on it.
   - Blocker outside batch, `to-test` / `to-close` → stack on its branch, any wave.
   - Blocker outside batch, not coded → skipped, `⛔ #x`.
   - Blocker ends this run blocked → its dependents skipped.
   - Echo with the resolved list: `#44 ⇡ #42`, `#48 ⛔ #12`.
3. **Plan the waves.**
   - One `wa-scout` per task, ask **Brief**, **all in one message**: repo root, `{conventions}`, `{wiki}`, task file. Main thread writes each BRIEF from its facts: `FILES` (line count each, ranges past ~400 lines), `REUSE`, `BOUNDARIES`, `LAYOUT`, `GAPS`, then bricks and a test sketch.
   - Independent = all hold:
     - `FILES` + `LAYOUT` disjoint: no shared file, no shared target folder.
     - Neither's `REUSE` names what the other creates.
     - `BOUNDARIES` don't overlap.
   - Any doubt → sequential.
   - Wave = runs in parallel. Waves run in order. Max 3 per wave.
   - Dependent → first wave after its last blocker's. Same-blocker dependents share a wave when independent. Earliest wave possible otherwise.
   - Echo the waves as **Plan** batch lines, then start. No `ok?`.
4. **Set up the wave** — one call per task, **in a single message**, worktree `../.wa-worktrees/<key>`:
   - `board`, not stacked → `round take <repo root> <n> --base <base> --worktree <path>` (**round-end → Script**).
   - `files` or stacked → `wa-git` job `branch`: repo root, `<n>` or key, backend, `branch.*`, sprint, task file, `${CLAUDE_PLUGIN_ROOT}/reference/`, worktree, `board` → claim `coding`, stacked → blocker branch. Note each `agentId` **per task**: its later jobs → `SendMessage`.
   - `files`, same-wave sprint tasks, sprint branch missing → first one alone, then the others.
   - `skipped` → log it (`🔒` owner, state, where it's checked out). A lost claim never stalls the wave.
   - `stacked on <branch> @ <sha>` → first line of `## Implementation`. `stop` → **Blocked**.
5. **Spawn the wave** — one `wa-implementer` per task, **in a single message**.
   - Payload: task ref, BRIEF, bricks + target files, `{conventions}`, test plan, `build.command` / `build.test_command` / `lint.fix_command` when set, `verify` block with `mode` stated plainly, `autopilot: true`, worktree path.
   - Plus: _work only under `<worktree>`, absolute paths, never the main checkout or another worktree._
   - Stacked → say the blocker's code is there to reuse.
   - Plus: its `<key>` and the **tasks → Plan** commands, helper path absolute. It runs `set` once bricks are split, `step` per brick, never `clear`.
6. **Check.**
   - No verifier: `/wa-close` reviews.
   - Keep each implementer's `agentId` **per task**. Resume, never respawn.
   - Runtime check: `verify.mode: autopilot` (default) or `always` → implementer drives the app. `off` → skipped.
   - One device: builds run in parallel, runtime checks one at a time. Tell implementers to hold theirs until you say go.
   - Non-runnable project → build + tests are the proof. Say so.
7. **Deliver each task.**
   - State `to-test`, notes in `## Implementation` / `## Verification` (**store**).
   - PR flow → **round-end → Sequence**, with: folder = worktree, writer repo root = worktree, stacked → base = blocker branch + `--stacked`, `publish --remove` (`files`: worktree + remove on the `wa-git` job). `stop` → **Blocked**.
   - Local flow → `round commit <worktree> <key> --remove`: title, type, paths from `## Implementation` + the task file.
   - `plan clear`. Save the task's **Report** to `{reports}/<key>.md`, in the main checkout. `voice-check --ai` (**voice → Readers**).
   - No report-and-iterate phase.
8. **Blocked** — `BLOCKED:`, failed runtime check, any ambiguity:
   - Task back to `todo`, `blocked` note, open question in `## Implementation`.
   - `board` → `round commit`, then `round publish --blocked "<question>"`. The push frees the lock, card → `Todo`; nothing to push → it releases.
   - `plan clear`. Keep its worktree. Move on: the wave keeps going.
9. **Build the test branch** → **Test branch**.
10. **Report** — **Batch report**, printed and saved to `{reports}/autopilot-<date>.md`, `voice-check --ai`.
    - `git branch --show-current` first: the **Branch line** says where the user is.
    - Stacked → `⇡ #x`: land `#x` first.
    - Report per delivered task: its **Branch line** is the batch-report variant.
    - Blocked: kept worktree → say so.

## Test branch

Mandatory. User launches once, every feature coded this run is there. After the last wave, the last delivered task's `wa-git` (none → spawn one: repo root, backend, `branch.*`, reference dir), `dirty: worktree` always:

- Nothing delivered → no branch, stay put, say so.
- One task, no sprint → job `branch`, no claim: its branch. `stop … dirty` → stay, say so.
- All delivered tasks in one sprint → job `test-branch`: sprint branch + their branches.
- Else → job `test-branch`, **run test branch**: name `<branch.prefix>autopilot-<YYYY-MM-DD>-test`, base `branch.base`, every task delivered this run, board order, blocker before stacked.
  - Sprint task branch brings its sprint branch along: expected.
  - `not built: foreign commits` → name `-2`, `-3`… again.
  - Older `autopilot-*-test` with all tasks `done` → `delete`, say so.
- `not checked out` → **Warning** `⚠️ built <branch>, not checked out — dirty tree (<files>) · git checkout <branch>`.

## Never

- Never ask, never wait for a yes. Skip and log.
- Never grill. `draft` stays out.
- Never guess scope, invent a feature, or deliver unverified work as done.
- Never stack on code that didn't build.
- Never retry or steal a lock. Never leave one held.
- Never set `done` or `to-close`.
- Never merge into base or the sprint branch: `/wa-close` does.
- Never touch another task's branch.
- Never commit, push or touch git state yourself: `round` or the task's `wa-git`.
- Never sync wiki or graph.
- Never save a report inside a worktree.
- Test branch: never reviewed, never landed. One branch per task stays the unit.

## Next

- Test everything on the test branch.
- Notes → `/wa-feedback <notes>` on the test branch.
- Matches spec → `/wa-close <id>`, or the sprint name: blocker first, one PR each.
