---
name: wa-task
description: Clarifies an idea or issue with you until it's a clear task, then reorders the backlog. No argument: reorders only.
---

# /wa-task

Fuzzy idea → grilled `todo` task, backlog reordered. Always grills: notes are `/wa-draft`.

Read: tasks, voice (User style, Tics, Titles, Learning), components (Task ref, Question, Warning, Glossary rows, Next), store, round-end (Script)

## Steps

1. **Read the arg.**
   - Free text → new task.
   - Task id → resolve and echo (**tasks → Ids**). `draft` → grill it, no new task.
     - `grilling` → step 4 lock rules.
     - `todo` or later → already grilled; scope change once coded = `/wa-feedback`. Stop.
   - `board` item with no state / off board → **adopt**:
     - `get <n>` → on board as `draft`. Grill seeded with title + body.
     - Rewrite title (**voice → Titles**): `edit <n> --title`.
     - Original body → `>` quote at top of `## Context / Decisions`.
     - Rename → **Warning**: old → new.
   - `release <id>` → **Release**, nothing else.
   - Matches a live sprint, no task id → **Question**: new task inside it (recommended), alt `/wa-board <sprint>`.
   - None, or user asks to reorder → **Backlog pass** only, explicit run.
2. **Read context** — config (**tasks → Config and paths**). Wiki index, architecture module → **Scout** only.
3. **Title first** — verb + thing (**voice → Titles**), clear to an outsider. Slug from it.
4. **Lock.**
   - `board`: free text → `create` first, `--note` = raw idea. Then `claim <n> grilling` before the first question (**store → Locks**).
     - Exit 3, own lock (`agent` = `whoami`) → resume grill.
   - `files`: task file from template + backlog line now, `status: grilling`.
5. **Grill** — invoke **grill-me**, one **Question** at a time, down the design tree.
   - YAGNI on scope: push back on speculative.
   - Answer in the code → one targeted Grep, output < 30 lines → read it. More → **Scout**.
   - Settle where it lives (feature/folder, new files/folders, layer boundaries touched) → **Scout**.
   - Builds on an unlanded task → ask or confirm from code, record (**tasks → Blockers**).
   - Quick win too: 1–2 questions.
   - Concept, screen, part or flow named → write rows, one **Glossary rows** at grill end (**voice → Learning**).
   - UI project → settle meaning-carrying copy (destructive confirms, errors, empty states) against `{conventions}/wording.md`. Never the full string list.
   - **Park** — user says "note it, grill later" or stop:
     - `board` → `release <n> grilling --reset-to draft`. `files` → `status: draft`.
     - Echo `/wa-task <id>` to grill later.
   - Left silently → lock stays. `/wa-task <id>` resumes, `/wa-task release <id>` frees.
6. **Write the task** from `${CLAUDE_PLUGIN_ROOT}/templates/task.md`, then `voice-check --human`:
   - `files` → `{tasks}/<slug>.md`: `title`, `status: todo`, `created` today, `blocked_by:` slugs.
   - `board` → a temp file (`mktemp`), landed by **Board landing**. Frontmatter `issue`, `status: todo`, `wiki`, `note`, `created` only.
   - `summary` → **voice → Titles**.
   - `size` from the grill: `quickwin` ≤ 1h · `medium` · `large` multi-session, likely split.
   - `type` → **tasks → Types**, required. In the recap; ambiguous → **Question**.
   - `sprint` → **Sprints**. Default empty.
   - `wiki:` → `[[page]]` links from the scout's `WIKI:` lines; none yet → one scout call, `WIKI:` only. Note missing ones.
   - `## Context / Decisions` → decisions from the grill.
   - `## Acceptance criteria` → observable checks (on screen, input → output), concrete, YAGNI: they drive `wa-verifier`. None only with no runnable surface.
7. **Place + prioritize** → **Backlog pass**. Always, never ask. Several tasks → one pass at the end.

## Scout

One `wa-scout` per grill, continued with SendMessage: repo root, `{conventions}`, `{wiki}`, title + idea, one question each. Never re-search its answers.

## Board landing

`board` only. Ends the grill. `round land <repo root> <n>` (**round-end → Script**): slug, title, summary, size, type, sprint + `<branch.sprint_prefix><kebab(sprint)>`, blockers, temp file, `{tasks}`, `branch.prefix`, `branch.base`.

- Pushed → step 7. `fields failed: <field>` → retry that field (**store → Helper**).
- Not pushed (push failure included) → lock still held: say so, stop.

## Release

`/wa-task release <id>`, human only, `board` only. `files` → no lock: fix `status:` by hand.

1. `claims` → owner, since, last activity, `stale`. Not stale → recommend waiting or asking the owner, go on only on yes.
2. `grilling` → `release <n> grilling --reset-to draft --reason "<why>"`.
3. `coding` → recommend the task file's `status:` on its branch (`todo` / `to-test` / `to-close`), one line. Say the owner's unpushed work stays, just off the board. `--unassign all`.

## Sprints

When to set `sprint:` (rules → **tasks → Sprints**):

- User names one → assign per **tasks → Sprints**.
- Fits an in-flight sprint (same feature/screen) → propose as a **Question**, joining it recommended.
- Else empty. Sprint of one = noise; `quickwin` almost never.
- New name = body of work, not first task.
- `board` → handed to `round land` (`set-field` creates it).

## Backlog pass

One `wa-backlog`, continued with SendMessage: mode `prioritize`, focus = new task ids (none on explicit run), `explicit` flag, repo root, `tasks.backend`, `{backlog}`, `{tasks}`, `${CLAUDE_PLUGIN_ROOT}/reference/`. It places, orders, tightens; proposes the rest.

- `PROPOSE:` → one **Warning** + `ok?` each (explicit: with its why). `ASK:` → **Question**. All answers in one SendMessage.
- `WRITE:` (approved split, `todo` child) → write it like the parent (step 6, landing), then send `placed <ids>`.
- Print `BEFORE:` (explicit) and the last `LIST:` as returned. Nothing else: no diff, no narration.

## Never

- Never ask what the project already tells.
- Never ask before editing the issue, creating its branch or pushing the task file.
- Never switch the user's checkout or touch a dirty tree: the grill works in a worktree.
- Never `release` over an unpushed spec.
- Never a sprint file, backlog section or state.
- Never paper over contradicting answers: surface them.

## Ask

- `ASK:` back from **Backlog pass** → ask. Else best fit, user moves it.

## Next

- Top unblocked `todo` → `/wa-code <id>` (quick wins → `/wa-autopilot <id,id>`).
- `draft` worth grilling now → `/wa-task <id>`.
