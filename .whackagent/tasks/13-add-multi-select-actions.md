---
issue: 13
status: to-test
wiki: [[tui]], [[skills]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- `space` toggles selection on a row; `esc` clears it. Footer shows `3 sélectionnées` and the actions.
- Actions act on the selection, else on the cursor row:
  - `s` sprint: text field (live sprint names completed) → `set-field <n> sprint`.
  - `a` autopilot: `claude --bg "/wa-autopilot #12,#13"`.
  - `g` grill: one `/wa-task` conversation per task.
  - `x` cancel: text field for the reason, then `cancel --reason`.
  - `n` new idea: text field → `/wa-draft`. `c` close: `/wa-close` on a to-close task.
- Text field sits above the toolbar; while open the toolbar reads `esc annuler · ↵ valider`.
- Everything goes through skills or the board helper, never a direct write.
- Look validated in `/wa-proto` first.
- `space` toggles the row without moving the cursor.
- While a selection exists: every other row goes secondary, selected rows keep their colors with a bold title. No selection glyph.

## Acceptance criteria

- Select 3 tasks, `s`, type "Login", ↵ → all three under sprint Login on the board.
- `x` with the field empty: ↵ does nothing; `esc` leaves without change.
- `a` on 2 selected launches one background autopilot with both ids.
- No selection: `g` grills the cursor row.
- With 2 rows selected, the other rows render secondary; `esc` restores all colors.

## Implementation

stacked on: wa/16-embed-conversations-in-the-tui @ fc1b2ae (contains #11)

- Selection per project (`domain/selection.rs`): `space` toggles (cursor stays, done rows ignored), `esc` clears. Gone or done tasks dropped on refresh.
- Look: other rows secondary, picked rows keep colors + bold title, no glyph. Toolbar `N sélectionnée(s)` (`Tone::Mark`) + `s a g x esc vider`.
- Text field wired above the toolbar (`app/field.rs`, `screens/board/footer.rs`): `s` sprint (live names completed with `⇥`), `x` reason (empty ↵ no-op), `n` idea. While open: `esc annuler · ↵ valider`.
- `actions.rs` + `actions/{action,launch_skill}.rs`: `a` → one `claude --bg "/wa-autopilot #12,#13"`, `g` → one `/wa-task #n` per task, `n` → `/wa-draft <text>`, `c` → `/wa-close #n` on to-close only; `s` / `x` → `BoardScript::set_sprint` / `cancel` per task. Run in project root, on a thread; board change → refresh; failure → `✗ <error>` in nav bar, run stops at first failure.
- `files` backend: `s` / `x` hidden (`Backend::has_board`).
- Glossary: "Selection" missing → proposed row `Selection | picked tasks | | Selection | tasks picked with space, acted on together`.
- Proof: clippy clean, build ✅, 219 + 9 + 1 tests (each criterion from keys to exact command with the fake runner, selection look snapshot).

- Round 2 (feedback): restacked at the end of the TUI chain (on #16, which holds #11) so the test branch is one line. One `claude --bg --session-id` builder (`actions/background.rs`) for g / a / c / n and #14's resume/start: sessions started by actions are attachable. `actions.rs` = #14 open + actions. Done tasks and the Terminés row never selectable. Toolbar adds `o historique`. Action errors share #14's nav bar notice. 370 tests.

## Review

## Verification

manual validation — not run by agent (`verify.mode: off`).

## Feedback

- Round 2 · "Ça globalement il faut fix absolument. C'est le bordel un peu." → restacked on #16. Review deferred. Run: yours.
