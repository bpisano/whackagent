---
issue: 130
status: to-close
wiki: [[skills]], [[agents]], [[scripts-and-hooks]]
note: First task of the Context diet sprint. #132 extends the pattern to the other commands.
created: 2026-12-09
---

## Context / Decisions

A `/wa-task` run on #126 grew the context from 51k to 113k. The grill itself was ~11k. The rest: rule files loaded upfront (~10k + first reasoning), code and wiki reads (~13k), board landing (~8k).

Goal: the main session keeps the conversation only. Searching and landing move to two subagents that return short answers.

- **Scope**: `wa-scout` + `wa-git`, in `/wa-task` only. Prioritization stays in the session (needs product calls); `wa-backlog` is for #132.
- **Partial reads**: the `Read:` line takes sections, `Read: tasks, voice (User style, Tics, Titles), components (Question, Task list, Warning), store`. The session reads only those headings. `git` leaves wa-task's line. `reference/` files unchanged. `scripts/lint-skills` checks each named section exists.
- **wa-scout** (new agent, `model: sonnet`, read only: Read, Grep, Glob):
  - Called when an answer needs more than one targeted search. A single Grep under 30 lines of output stays in the session.
  - One scout per grill, continued with SendMessage: it reads the architecture module and `{wiki}/index.md` once.
  - Returns ≤ 5 lines, each claim with a `file:line`. Also returns the wiki pages relevant for `wiki:`.
  - Takes over step 2's `{wiki}/index.md` read and step 5's architecture module read.
- **wa-git** (new agent, `model: haiku`, Bash + Read + Write):
  - The session writes the task file to a temp path. wa-git does **Board landing**: base / sprint branch, `develop`, worktree, commit, push, worktree removed. Then the issue: `edit` title + summary, `set-field` size + type, `depend`.
  - Returns one line: `#<n> pushed <branch> · fields ok`, or the failing step.
  - Reads `git` + `store` itself. Push failed → lock still held, the session says so and stops.
  - The session keeps `create`, `claim`, `move`.
- **Budget**: wa-task is at 1 223 words (over 1 200). Board landing moves to wa-git → wa-task back under budget. Each agent ≤ 800 words.
- **Measure**: `scripts/context-report <transcript.jsonl>`, a dev script beside `test-*`, never run by skills. Prints start context, peak, biggest tool results. Reused by #132.
- README: wa-task now runs two agents.

## Acceptance criteria

- `scripts/context-report` on a transcript prints start context, peak, and the top tool results by size.
- A `/wa-task` grill on an idea comparable to #126, through push, adds ≤ 35k context over the session start (measured by `scripts/context-report`).
- In that run, the session never reads `reference/git.md` nor `{wiki}/index.md`; `wa-git` and `wa-scout` appear as Agent calls.
- Every wa-scout answer cites at least one `file:line`.
- The landed task file has `## Context / Decisions` and `## Acceptance criteria` filled; the issue has title, summary, size, type set.
- `Read:` naming a missing section (`voice (Nope)`) makes `scripts/lint-skills` fail; the real wa-task line passes.
- `scripts/lint-skills` green: wa-task ≤ 1 200 words, both agents ≤ 800.

## Implementation

- `scripts/context-report <transcript.jsonl> [n]` (python3, dev only): start, peak, end context (input + cache_read + cache_creation, grouped by `message.id`, subagent rows skipped), top tool results (chars / 4, tool name + main input).
- `Read:` takes sections: `voice (User style, Tics)`. `scripts/lint-skills` fails on a missing `## <section>`; `store (x)` passes if any `reference/store-*.md` has it. CLAUDE.md Skill template line documents the syntax.
- `agents/wa-scout.md` (sonnet, Read/Grep/Glob): ≤ 5 lines, each with `file:line`, plus `WIKI:` pages. Finds the architecture module itself.
- `agents/wa-git.md` (haiku, Bash/Read/Write): board landing (base / sprint branch, `develop`, worktree, commit `Grill #<n> <title>`, push, worktree removed) then `edit`, `set-field` size + type (+ sprint when handed), `depend`. One-line receipt.
- `skills/wa-task/SKILL.md`: Read line `tasks, voice (User style, Tics, Titles, Learning), components (Task ref, Task list, Question, Warning, Glossary rows, Next), store` (wider than the example: the skill cites those sections). Step 2 drops the wiki index read; step 5 → new `## Scout` block past one small Grep; step 6 writes the task file to `mktemp`; `## Board landing` dispatches wa-git. Session keeps `create`, `claim`, `move`. 1 193 words.
- README: wa-task runs two agents.
- build ✅ (lint-skills, clippy, release build) · tests ❌ 806/807: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on main too, no Rust touched here.
- Lint check proven: `voice (Nope)`, `store (Nada)`, `nofile` each fail; real line passes. context-report run on a real transcript: start 61.3k, peak 269.0k, 125 tool results listed.

## Review

Round validation (base `origin/sprint/context-diet` @ 8f871a8 + autofix), 3 verifier passes:
- 🟡 [correctness] wa-task Board landing ignored wa-git failures before push → fixed: "Not pushed (push failure included) → lock still held".
- 🟡 [correctness] `wiki:` empty when no scout ran → fixed: one scout call, `WIKI:` only.
- 🟡 [correctness] wa-git `{tasks}` path not repo-root relative → fixed: copy to `<worktree>/{tasks}/…`.
- 🟡 [style] wa-git two failure shapes → fixed: `failed at Inputs: <name> missing`.
- 🟡 [elegance] wa-git unused `Write` tool → fixed: `tools: [Bash, Read]`.
- Verdict: clean. wa-task at 1 200/1 200 words.

## Verification

manual validation — not run by agent. Live `/wa-task` grill needed: ≤ 35k added (`scripts/context-report`), no session read of `git.md` / wiki index, wa-scout + wa-git Agent calls, scout answers cite `file:line`, landed task file + issue fields filled.

## Feedback
