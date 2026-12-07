---
issue: 75
status: to-close
wiki: [[tui]]
note: "appuyer sur 0 doit focus la colonne des agents avec l'agent tout en haut"
created: 2026-12-07
---

## Context / Decisions

> appuyer sur 0 doit focus la colonne des agents avec l'agent tout en haut

- `0` → focus the agents panel (`Focus::Sessions`), cursor on its first session (`Msg::SelectSession` of the top entry).
- Works from every focus: board, project tabs, agents panel. Board and tabs: next to the `1`–`9` arm (`screens/board.rs` `on_key` / `on_tabs_key`). Panel: `SessionsPanel::on_key` passes unknown keys to the board, so one board arm may cover it.
- Panel already focused → cursor back to the top.
- Panel hidden (`!shows_sessions_panel()`) or no session → nothing, like `→`.
- Footer: add slot `0 agents` after `1-9 [ ] projets` (`screens/board/footer.rs`).
- Out: any other digit change, help screen (holds no key list today).

## Acceptance criteria

- Board focused, `0` → agents panel focused, cursor on its top session.
- Project tabs focused, `0` → same.
- Panel focused, cursor on 3rd session, `0` → cursor on the top session.
- Narrow terminal (panel hidden), `0` → nothing changes.
- No session at all, `0` → nothing changes.
- Footer shows `0 agents`.
- Unit / snapshot tests cover each case above.

## Implementation

- `app.rs` — `Msg::FocusSession(SessionId)`: focus `Focus::Sessions` + panel cursor in one message, through `move_focus` (hidden panel → falls back to board).
- `screens/sessions_panel.rs` — `top_session()`: first session in draw order.
- `screens/board.rs` — `0` arm in `on_key` and `on_tabs_key`, via `top_session()` helper: nothing when panel hidden or empty. Panel needs no arm: `SessionsPanel::on_key` passes `0` to the board.
- Decision (autopilot, to confirm): main dropped `1-9 [ ] projets` from the toolbar (#65) and the help now lists every key → `0 agent du haut` in help `NAVIGATE` after `→ agents`, no toolbar slot. Criterion "Footer shows `0 agents`" replaced by the help line.
- main merged in after #65.
- Tests: `screens.rs` end-to-end `0` from board, tabs, panel (3rd → top), hidden panel, no session; `app.rs` unit; help snapshots (one more Naviguer row, layout reflows).
- Proof: lint-skills + clippy `-D warnings` + release build green; `cargo test` 585 lib + 12 render + 1 green.
- Close: main merged in after #72 / #74 (agent hiding): `PanelRow` cursor, `top_session` = first shown session (`find_map(root)`, hidden ones under `Récents` skipped), `App::focus_session` helper (`update()` under clippy's 100 lines), help test `closes_up…` at height 32. 660 lib + 15 render tests green.

## Review

### validation

- 🟡 board.rs `top_session` built panel entries before checking the panel shows → fixed: `shows_sessions_panel().then(…)`.
- 🟡 sessions_panel.rs `top_session` repeated `root`'s match → fixed: `find_map(root)`.
- Round 2: clean. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
