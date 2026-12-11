---
issue: 161
status: to-close
wiki: [[tui]]
note: "Inbox: threads running stuff end up in secondary, idle threads highlighted. Prefer the rule of the old agents interface."
created: 2026-12-09
---

## Context / Decisions

> Inbox: threads running stuff end up in secondary, idle threads highlighted. Prefer the rule of the old agents interface.

- Today (`tui/src/domain/thread_place.rs:21`, sprint/inbox-test): a thread is up front if not archived and (not idle or moved today). Idle threads of the day look as loud as running ones; an archived running thread drops to Récents.
- New rule: the top of the inbox means "something new, your action is needed to go on". Inspired by the legacy agents view (`tui-legacy/src/main.rs:506`, `attention(kind)`): only what waits on the user is bright.
- Groups, in order, separated by **2 empty lines** (also before Récents):
  1. **Action needed**, bright title:
     - thread status Question or Blocked;
     - idle thread whose own session moved a task to `todo`, `to-test` or `to-close`, and the task is still in that state. Any day: stays until the task changes state. Source: the thread history links (`HistoryEntry::history`, `tui/src/domain/thread_history.rs:42`), a link's `state_change()` with this session.
     - Another thread that only shows the task (didn't move it) does not light up. No "seen" state.
  2. **Running**: title and task text dim, task state icons keep their color (spinner moving is enough).
  3. **Idle today**: all dim, icons included. Newest first.
  4. **Récents**: idle from earlier days + archived threads. All dim, as today.
- Thread icon (action group only) = the existing state badge of the most urgent action, glyph + tone from `domain_components/state_badge.rs`: Question `?` (pulse) > Blocked `✗` > to-close `TO_CLOSE` > to-test `●` > todo `○`. No new glyph, no text label.
- Only the question pulses.
- Merged PR → task done → thread falls back to idle by itself.
- Out of scope: archive closing the conversation (and clearing the question pulse) → separate task.
- Held PR (#159, landed meanwhile): a thread told a PR it closed wasn't merged → Action needed, icon `✗` like blocked, until opened, even running. Ranked after blocked. Reuses `✗`: no new glyph. Settled at close, after the rebase onto sprint/inbox.
- proto: [[protos/161-change-which-threads-the-inbox-highlights-held-pr]] · https://claude.ai/artifact/TEQ6K2TawG8w9hK5V57oL7 (v1)
- proto: [[protos/fix-which-threads-the-inbox-highlights-emphasis]] · https://claude.ai/artifact/Sukis4RU1F6NATtLF51kTw (v5)

### Glossary

| term | meaning |
|---|---|
| Inbox | list of today's threads with their tasks |
| Thread | one Claude conversation and the tasks it touched |
| Récents | folded block at the bottom: earlier days' threads and archived ones |
| Action needed | thread waiting on the user (`ThreadAction`): question, blocked, held PR not opened, or a task its session put in todo, to-test or to-close |

## Acceptance criteria

- A thread asking a question sits in the top group, bright title, pulsing `?` icon.
- A running thread sits in the 2nd group: title and task text dim, task state icons in color.
- An autopilot thread that ends with its tasks in `to-test` moves to the top group, bright, icon `●` green.
- A `/wa-task` thread that ends a grill (task `todo`) sits in the top group with icon `○`; it drops out once the task goes `coding`.
- A thread showing a `to-test` task it did not move (e.g. a test-branch thread) stays dim.
- A thread with tasks in several action states shows the most urgent badge (`to-close` over `to-test` over `todo`).
- A thread whose task merged (done) is idle, all dim, icons included.
- A `to-test` thread from yesterday stays in the top group; an idle thread from yesterday is in Récents, all dim.
- Groups are separated by 2 empty lines.
- A thread told `PR #140 non mergée : …` sits in the top group with icon `✗` until opened.

## Implementation

- Merged origin/sprint/inbox (33160212) into the task branch first: it was cut from an old sprint/inbox.
- New `ThreadAction {Question, Blocked, ToClose, ToTest, Todo}`, ordered by urgency. `ThreadAction::of` reads the thread's own `HistorySource::Session` entry, keeps tasks with `change.to == task.state`.
- Old rule dropped: batch Delivered/Blocked and marks Blocked/Interrupted no longer light a thread.
- `ThreadLevel` keeps 3 variants; `ThreadLevel::waiting_on(action, status)` is its only constructor, used by the inbox.
- `ThreadPlace::of` takes a `ThreadLevel`: a waiting thread from yesterday stays on top. Archived → Récents.
- `ThreadRow::waiting_on` draws `state_badge::of_action` (existing badges). Sort: level, action, status, newest idle.
- 2 empty lines between groups and before Récents.
- `ThreadAction::Held`: `of()` takes `ThreadEvents`, unseen event → `Held` after Question/Blocked, any status. Badge = `BLOCKED`.
- Glossary: "Action needed" → `ThreadAction`, row left for the sprint landing.

## Review

Round `validation` (base `origin/sprint/inbox` @ 33160212):
- 🟡 thread_level.rs [structure] `ThreadLevel::of` no callers left → fixed (deleted)
- 🟡 inbox.rs [elegance] anonymous 5-tuple → fixed (`RankedThread` struct)
- Round 2: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

- Build: lint-skills, clippy -D warnings, release build green.
- Tests: all green but `sibling_branch_copies_and_a_merged_task_file_change_no_task`, which fails on base too.
- One inbox test per acceptance criterion, domain tests in `thread_action.rs` and `thread_level.rs`.
- 4 snapshots updated: `?` and `●` thread icons, the delivered autopilot moved to Running (2-line gap).
- No runtime check: verify off.

## Feedback
