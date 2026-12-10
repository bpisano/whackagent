---
issue: 148
status: to-close
wiki: [[tui]], [[glossary]]
note: The agents panel is not useful. I want an inbox where I send requests and follow what happens.
created: 2026-12-09
---

## Context / Decisions

> je pense qu'il faut fondamentallement revoir la colonne "agents". En fait je me rend compte que voir les agents c'est pas super utile pour moi. Je verrais plus une vue inbox où je pourrais envoyer des demandes.

- Proto: [[protos/148-add-tui-inbox]] · https://claude.ai/artifact/GkTwtLKjbhPvQBYnFNTbaS (v14).
- The inbox replaces the agents panel (`SessionsPanel`, `tui/src/screens/sessions_panel.rs`), same place: right third of the board.
- TUI only. The web board stays a proto: #88, #89 and #92 follow later.
- One thread = one session you launched: `/wa-autopilot`, `/wa-code`, `/wa-task`, a request. A task coded twice shows in two threads.
- Thread row: type icon, short description (session title), project name right. Under it, indented, what is happening:
  - a question → the question, in the question color;
  - an autopilot → each of its tasks with its state icon; a coding task shows its plan tree like the board (`├─ ▸` current step, then upcoming steps), no progress bar;
  - otherwise → the last message, dim when idle or done.
- Type icons (Nerd Font): request = bubble `nf-fa-comment`, code (`/wa-code`, `/wa-autopilot`) = laptop `nf-fa-laptop`, grill = checklist `nf-oct-checklist`.
- Selection highlights the title line only.
- Sort: waiting on you (question, blocked), then running, then the rest by last activity. Reuses the ranking of `entries()`.
- Inbox zero: only today's threads. Finished threads move to `Récents` at midnight; a thread still waiting or running stays. `x` archives a thread early. `Récents` keeps 7 days, grouped by day, folded by default.
- `n` starts a new request in the open project.
- A request that creates a task: `create` writes a link too (`scripts/session_links.py`), so the session joins that task.
- Thread view, history: #149, #150.

## Acceptance criteria

- The right third of the board shows `Inbox`, no agents panel.
- A `/wa-autopilot` run started today shows one thread with a laptop icon, its project name, and each of its tasks under it with its state icon.
- A task the autopilot is coding shows its current step `▸` and its upcoming steps in a `├─` / `└─` tree, no `▰▱` bar.
- A session ending on a question shows that question under its title, in the question color, and the thread sorts first.
- A finished thread from yesterday is under `Récents`, not in the inbox. A thread from yesterday still asking a question is in the inbox.
- `x` on a thread moves it under `Récents`.
- `n` opens a new conversation in the open project; it shows as a request thread with a bubble icon.
- A request that runs `/wa-draft` shows that task under the thread.
- No thread today: the inbox says it is empty and shows `n`.

## Implementation

- Session data: `SessionKind` (Request / Code / Grill) from first slash command; `Session.last_message`, `question`, `ended`. Ended sessions listed from transcripts, 7 days (`sources/sessions.rs` `KEPT`), cached per mtime. Ended thread → ↵ resumes it.
- `create` link: `github-board` / `plane-board` `create` records phase `grilling`, event `create`. Rust `LinkEvent::Create`, non-lock. `Project::session_tasks` = tasks a session's links name.
- Inbox panel: `screens/inbox.rs` + `inbox/thread_row.rs`, `inbox/thread_task_row.rs` replace `screens/sessions_panel*`. Kind icon, title, project right; question in question color; autopilot batch tasks, else linked tasks; coding task → `├─ ▸` / `└─` steps, no bar; else last message, dim when idle. Selection on title line. Ranking kept.
- Shared `domain_components/plan_step.rs` (steps tree) used by `task_row.rs` and inbox.
- Today / Récents: `domain/thread_place.rs` (local clock, `chrono`). Inbox = waiting, running, or active today, not archived. Récents grouped by day, folded. `x` archives.
- `n` → new request; empty inbox `Inbox vide.` + `n nouvelle demande`. Help + footer labels, README.
- Notes:
  - Agent rows no longer listed; finished autopilot falls back to linked tasks.
  - First scan reads every transcript changed in 7 days once (~127 files, 209 MB here), sync thread.
  - Opening a draft task resumes the session that created it.
  - Glossary gaps: Inbox, Thread, Récents, Archiver.
  - `files` `/wa-draft` writes no link: #150.

## Review

### Round validation · 2026-12-10

Scope: `95bea95..HEAD` (sprint/inbox). LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

- 🟡 [correctness] `sessions.rs` one unreadable ended transcript failed the whole list → autofix: skipped, rest kept, test added. Fixed.
- 🟡 [style] `n` labelled `conversation` in footer + help, `nouvelle demande` in empty inbox → autofix: `nouvelle demande` everywhere. Fixed.
- 🟡 [style] stale docs on `PanelRow::Session`, `PanelRow::Recents`, `Msg::ToggleRecents` → autofix: reworded. Fixed.
- 🟡 [style] test doc said "sessions panel" → autofix: "inbox". Fixed.
- 🟡 [elegance] `today` / `noon` test helpers duplicated → autofix: shared `domain::testing`. Fixed.
- 🟠 [correctness] `tests/render` snapshots stale (Agents → Inbox), 16 red → updated at close. Fixed.

Verdict: clean.

## Verification

- lint-skills ✅ · clippy `-D warnings` ✅ · build ✅
- `cargo test`: 820 ✅, 1 ❌ `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`: fails on base too (hardcoded `mergedAt 2026-12-01` vs 168 h `DONE_KEPT`), not this task.
- `scripts/test-github-board` ✅ · `scripts/test-board-hook` ✅
- Runtime check: off.
