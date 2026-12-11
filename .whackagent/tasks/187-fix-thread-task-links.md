---
issue: 187
status: to-close
wiki: [[tui]]
note: "Le lien conversation ↔ tâche n'est pas stable : conv /wa-code ajouter-sheet-circuit (FitnessPark, backend files, tâche slug) affiche Aucune tâche alors qu'elle travaille sur la tâche."
created: 2026-12-10
---

## Context / Decisions

> Le lien conversation ↔ tâche n'est pas stable : conv /wa-code ajouter-sheet-circuit (FitnessPark, backend files, tâche slug) affiche Aucune tâche alors qu'elle travaille sur la tâche.

- Cause: a thread's tasks come from `links.json` rows only (`Project::session_tasks`, `tui/src/domain/project.rs:107`), written on claim, release, create, or by `scripts/board-hook` when the session moves or edits a task file. A `/wa-code` still asking before its claim has none; a `files` task has no claim at all. `links.json` holds no slug row and no FitnessPark row.
- Fix in the TUI, no hook or script: the transcript scan already keeps each command run (`CommandRun`, `tui/src/domain/session.rs:95`; `tui/src/sources/transcript.rs`). It also keeps the task references at the head of its args, the ones the request already leaves out.
- Any `/wa-*` command, plugin prefix or not. Head references only: `#42`, `42`, a slug, comma lists (`#131,#133`, `12,13`). What follows the request links nothing (`/wa-close #131 PR #140 en conflit` → #131 only).
- A reference matching no task of the project is ignored.
- A thread's tasks = the tasks its links name + the tasks its command runs name. Autopilot batches unchanged.
- Out of scope: other link misses. The `bash-hook` not found error that stopped the hook came from switching the plugin repo's branch under running sessions, not from user projects.

## Acceptance criteria

- A conversation started with `/wa-code ajouter-sheet-circuit` on a `files` project shows `ajouter-sheet-circuit` in its side panel and under its inbox thread before any claim.
- `/whackagent:wa-feedback #134 brief trop long` links #134; the history entry's request stays `brief trop long`.
- `/wa-close #131,#133 PR #140 en conflit` links #131 and #133, never #140.
- `/wa-code nope` with no task `nope` links nothing: the panel still says `Aucune tâche`.

## Implementation

- `TranscriptScan.tasks` (`tui/src/sources/transcript.rs`): head refs of every user `/wa-*` command, oldest first, deduped. `head_tasks`: leading `#?digits` words (comma lists), else first word's slug pieces → `TaskKey::from_blocker`.
- `Session.named_tasks` (`tui/src/domain/session.rs`), last field, filled from scan in `tui/src/sources/sessions.rs`; agents empty.
- `Project::session_tasks` (`tui/src/domain/project.rs`): links ∪ named tasks, unknown keys dropped, sorted.
- Built on `sprint/inbox` without `CommandRun` (only on test branch, fix(#150)); field placed away from `runs` hunks.
- Tests: `every_wa_command_keeps_the_tasks_its_head_names`, `another_command_names_no_task`, `a_task_its_command_names_is_among_its_tasks_without_link`, `named_and_linked_tasks_are_both_its_tasks_sorted`, `a_name_matching_no_task_links_nothing`.
- Proof: lint-skills + clippy + release build ✅. Tests: all green but `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, fails on base too.

## Review

Round `validation` (base `origin/sprint/inbox` @ 33160212):
- 🟡 project.rs [style] `thread_tasks` doc omits `/wa-*` commands → fixed
- 🟡 transcript.rs [elegance] `command_of` parsed twice → fixed
- 🟡 transcript.rs [elegance] `head_tasks` Vec<String> per word → fixed (borrowed `&str`)
- Round 2: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent

## Feedback
