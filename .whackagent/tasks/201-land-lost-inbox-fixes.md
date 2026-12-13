---
issue: 201
status: to-test
wiki:
note: "Fixes from #148, #150, #155 made on the local test branch sprint/inbox-test (copies on sprint/context-diet-test), never merged to main. Absorbs #200."
created: 2026-12-12
---

## Context / Decisions

> si je fais x sur le dernier thread de l'inbox, ça doit pas remonter tout en haut, ça doit me mettre sur le nouveau dernier. Comme ça je peux enchainer x sur les dernier pour tout archiver

- Six fix commits from the 2026-12-09 test round only live on local branches `sprint/inbox-test` and `sprint/context-diet-test`. The sprint merged without them (#198).
- Already on main, reworked: #159, #160, #161 feats, `{` `}` thread jumps (`ecb0a41c`). Not in scope.
- Main moved a lot since: 5 of 6 commits conflict. Redo each behavior on today's code, using the old commit as reference (diff + tests), not a blind cherry-pick.
- Source commits (read them with `git show <sha>`):
  - `35b041ab` #148: `x` keeps the cursor on the next thread. Applies clean.
  - `74d16e02` #155: tasks selectable in the inbox.
  - `94bd12dc` + `a881d9e1` #155: ⇥ sends the step into the thread's own conversation, once Claude is ready.
  - `720bdd01` #150: one history entry per command run.
  - `3c2fa69d` #148: render snapshots. Regenerate, don't port.
- ⇥ in a thread: the #155 behavior wins over main's `59bbd479` (today it launches a new conversation via `board::run_next`). Decided in grill: `59bbd479` was coded without seeing the lost fixes.
- Cursor after `x`: next thread below still listed; none → nearest row above; never the `Récents` header when a thread is left below. Same rule with several picked threads, from the row under the cursor.
- Process gap (test-branch fixes not reaching task branches) is a separate concern, not this task.

## Acceptance criteria

- Threads A, B, C in the inbox, cursor on B, `x` → cursor on C.
- Cursor on C (last), `x` → cursor on B; `x` again → A. Archiving from the bottom never jumps to the top.
- A and C picked, cursor on C, `x` → both archived, cursor on B.
- In the inbox, ↑↓ stop on each thread's tasks; space picks them; ⇥ runs the board's next step on them; ↵ opens the task's conversation.
- In a thread, ⇥ sends the next step's command into this thread's conversation; no new conversation opens.
- In a thread, ⇥ shows only once Claude's turn ended with nothing asked, and only for a step that runs as one command.
- ⇥ on an inbox task (or picked tasks) opens that task's thread and types the command there once Claude is ready.
- Command can't be sent → the nav bar says why, tasks don't show as launched.
- Picking or moving over tasks in the inbox or a thread's panel never changes the board's project.
- A session that ran `/wa-feedback` three times shows three history entries, each with its request and the tasks it moved.
- `cargo test` green in `tui/`, render snapshots regenerated.

## Implementation

- Files: `tui/examples/demo.rs`, `tui/src/app.rs`, `tui/src/domain.rs`, `tui/src/domain/next_step.rs`, `tui/src/domain/session.rs`, `tui/src/domain/thread_history.rs`, `tui/src/main.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/thread_history.rs`, `tui/src/screens/thread_tasks.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sync/worker.rs`, `tui/src/terminal.rs`, `tui/src/terminal/pty_session.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: build ✅ · tests ✅
- L'envoi à un vrai `claude attach` n'est pas essayé : seuls des programmes simulés le testent. Commande envoyée après 300 ms de silence, abandon après 20 s.
- Écart avec la référence `a881d9e1` : les 20 s comptent depuis la demande d'envoi, pas depuis l'ouverture du terminal. Sinon une vieille conversation qui venait de se redessiner échouait aussitôt.
- Hors périmètre, corrigé pour avoir `cargo test` vert : `sync/worker.rs` avait une date de merge fixe (1er déc.), périmée après 7 jours. La date est maintenant relative.
- Les 4 snapshots de `tests/render.rs` étaient déjà périmés sur main : diffs identiques à ceux de `3c2fa69d`.
- Déjà là avant, pas touché : dans un fil à 102 colonnes, les raccourcis recouvrent le titre de la barre du haut (`wespace sélectionner`). Visible dans les snapshots, car le test attache maintenant la session.
- Wiki `.whackagent/wiki/tui.md`, section « Task selection in threads » : périmée (`shift+tab` n'ouvre plus le projet du fil, `⇥` ne lance plus de session). Non modifiée.
- Inbox : `⇥` sur la ligne d'un fil, pas d'une tâche, agit toujours sur le curseur du board, comme avant.

## Review

## Verification

- Build and tests are the proof, no runtime check.
- Screenshots: none (verify.mode off, no surface)

## Feedback
