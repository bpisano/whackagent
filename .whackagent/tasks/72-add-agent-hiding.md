---
issue: 72
status: to-close
wiki: [[tui]]
note: j'aimerai bien pouvoir clear des agents à droite. Si je fais x, ça clear un agent. je veux pouvoir multi-select les agents aussi pour pouvoir en clear plusieurs d'un coup. Pas besoin de demander la raison. Juste ça les masque et c'est tout. Mais du coup il faut une section collapsable "Récents" pour pouvoir récupérer les récents
created: 2026-12-07
---

## Context / Decisions

> j'aimerai bien pouvoir clear des agents à droite. Si je fais x, ça clear un agent. je veux pouvoir multi-select les agents aussi pour pouvoir en clear plusieurs d'un coup. Pas besoin de demander la raison. Juste ça les masque et c'est tout. Mais du coup il faut une section collapsable "Récents" pour pouvoir récupérer les récents

- `x` in the agents panel hides the session under the cursor. No field, no reason, no confirm.
- Hiding a session hides its whole tree: sub-agents and autopilot batch rows. `x` on a sub-agent row hides its parent session.
- Multi-select, same gestures as the board: `space` toggles a session, `esc` clears, `x` hides the picked ones (else the cursor's). Panel selection is its own, cleared when focus leaves the panel.
- Hidden sessions go to a `Récents` section at the bottom of the panel, folded by default (`▸ Récents <n>`), `↵` on the header unfolds, like `Terminés` on the board.
- `Récents` is read-only for hiding: `↵` on a session there opens its conversation, `x` does nothing. No manual restore.
- A hidden session comes back on its own once it has new activity after the hide (question, blocked, running): last activity newer than hide time.
- Hidden ids + hide time persist in `~/.cache/whackagent/hidden.json`, beside `tabs.json` (`preferences.rs` pattern). Entries for sessions no longer listed are dropped.
- Retention unchanged: idle sessions still leave after 48 h, hidden or not.
- Toolbar, panel focused: `x masquer`. Help: `x` under Actions, `espace` / `esc` under Sélection already cover the panel.
- Lives in `screens/sessions_panel.rs` (entries, keys, fold) + a hidden-sessions store next to `preferences.rs`; `App` holds the set and the fold state.

## Acceptance criteria

- Panel focused, cursor on a running session, `x` → the session and its sub-agents leave the main list at once, no field opens.
- `x` on a sub-agent row → its parent session and every row under it are hidden.
- `space` on two sessions, then `x` → both hidden; `esc` before `x` → selection cleared, nothing hidden.
- After hiding, panel bottom shows `▸ Récents 1`; `↵` on it → unfolds and lists the hidden session; `↵` again → folds.
- `↵` on a session in `Récents` → opens its conversation; `x` there → nothing changes.
- A hidden session that then asks a question or starts running → back in the main list, gone from `Récents`.
- Quit and relaunch the TUI → hidden sessions still in `Récents`.
- No hidden session → no `Récents` header.
- Toolbar with panel focused shows `x masquer`; `cargo test` green.
