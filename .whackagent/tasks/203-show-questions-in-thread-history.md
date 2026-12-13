---
issue: 203
status: to-test
wiki:
note: "Proto validated 2026-12-11: https://claude.ai/artifact/XP24BB1bP3VqsLh27EoFrL, file .whackagent/wiki/protos/inbox-question-display.html. Blocked by #201 (one history entry per command run)."
created: 2026-12-12
---

## Context / Decisions

> Idem je vois pas les questions dans la timeline. Alors qu'il me semble qu'il y avait à minima une tache et que on l'avait codé

- Proto approved, never turned into a task. This task = part 1 of it: questions and answers in a thread's history. Inbox question style and task-line changes are separate tasks.
- Today the TUI reads only the last turn's question (`tui/src/sources/transcript.rs`, `Transcript::question`), never the answer. History (`tui/src/domain/thread_history.rs`) lists only sessions and PRs that touched tasks.
- Builds on #201: one history entry per command run. Each question belongs to the entry of the command running when it was asked.
- Detection: same rule as today (`AskUserQuestion`, else a last line ending in `?`, not in code fences), applied to every turn of the transcript.
  - `AskUserQuestion` with several questions → each one shows.
  - Answer = the option picked in the tool result, else the user's next message.
  - Not answered yet → question alone.
- A command that touched no task but asked questions → its entry shows, with the questions only.
- Layout (proto v11):
  - Block after the entry's task tree, one step more indent, a blank line before it.
  - Question: secondary colour, faint `▎ ` on each line, wrapped, 3 lines max, last line ends in `…` when cut.
  - Answer: right under it, `› ` then text in ink, wrapped, 3 lines max.
  - Blank line between two questions.

## Acceptance criteria

- A `/wa-autopilot` run that asked one question, answered → its history entry shows the task tree, then a blank line, the question with `▎`, then `› ` and the answer.
- The question still waiting → shown with no answer line.
- One `AskUserQuestion` with 2 questions → 2 question blocks, a blank line between.
- A question asked as a last line ending in `?`, answered by a typed message → shows with that message as answer.
- A question over 3 lines → 3 lines, the last ending in `…`. Same for the answer.
- A `?` inside a code block is not a question.
- A `/wa-task` session that only asked questions, no task moved → its entry shows with its questions.
- Questions from two `/wa-feedback` runs in one session → each under its own entry.
- `cargo test` green in `tui/`, a render snapshot of an entry with answered and waiting questions.

## Implementation

stacked on: wa/201-land-lost-inbox-fixes @ e6ba18c8
- Files: `tui/examples/demo.rs`, `tui/src/app.rs`, `tui/src/components.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/session.rs`, `tui/src/domain/thread_action.rs`, `tui/src/domain/thread_history.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/thread_history.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: build ✅ · tests ✅
- Base #201 : son commit `e6ba18c8` ne touche aucun `.snap`. Des rendus étaient périmés ou absents (inbox, barre de navigation, `tui/tests/snapshots`). Je les ai régénérés : à vérifier dans le diff.
- Rendu orphelin laissé en place : `..._tab_runs_the_boards_next_step_on_them.snap`.
- Choix : une commande `/…` tapée après une question ne compte pas comme réponse.
- Choix : une dernière action sans tâche ne masque plus l'action attendue dans l'inbox.
- Limite : dans un long historique, les questions de la dernière entrée peuvent rester hors écran. Le curseur s'arrête sur l'en-tête.
- Glossaire : terme absent pour `AskedQuestion` (question posée).

## Review

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
