---
issue: 12
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Right panel from 102 columns, title "Agents" on the tabs row, starts under the nav bar.
- One line per agent: icon, title (white for question/blocked, secondary for running), project name in its color at right. Sorted questions → blocked → running, blank line between groups, no labels.
- An autopilot shows once with its progress (`2/3`).
- `⇥` moves focus board ↔ panel; ↵ opens that conversation.
- The panel has its own background, from the `Agents` title row to the bottom; the cursor row stands out on it.

## Acceptance criteria

- A finished agent never shows in the panel.

- Agents of all projects listed, sorted as above.
- Autopilot with 3 workers = one line `2/3` when one is done.
- Below 102 columns the panel is hidden, board full width.

## Implementation

stacked on: wa/11-add-project-board-view @ 17c5049

- Agents panel (`screens/sessions_panel.rs` + `sessions_panel/session_row.rs`, `components/panel.rs`): 38 columns from 102, own background (`colors::PANEL`) from the `Agents` title on the tabs row down. Below 102 → hidden, board unchanged.
- Rows reuse `Row` (+ `with_title_tone`, `with_project`): icon, title (white for question/blocked, secondary running), project in its color at right. Sorted questions → blocked → running, then project, title; blank line between groups, no labels. Idle sessions left out.
- `⇥` moves focus board ↔ panel, panel cursor `↑↓ j k`, ↵ → `Flow::OpenSession` stub (#14).
- Autopilot: one line with progress (`domain/autopilot_progress.rs`). `sources/sessions.rs` reads subagent `agentType` + `finished`; implementers since the oldest running one = the batch; ≥ 2 → autopilot, workers hidden. Progress shows the task in flight: `step = done + 1` (3 tasks, 1 done → `2/3`). Per wave only.
- Names: glossary `Session` (`SessionsPanel`, `Focus::Sessions`); only the UI string says "Agents".
- States: loading `Chargement des agents…`, empty `Aucun agent en cours.`; no error state (#10 keeps last sessions).
- Open: ⇥ still moves focus while the panel is hidden (no width in App).
- Proof: clippy clean, build ✅, 179 + 8 tests, render at 120 (panel) and narrow (hidden).

- Round 2 (feedback): rebased onto #11 (was #10) so the test branch carries both. Conflicts resolved keeping #11 (cursor, Terminés, tick, margin, tab bar). Panel inside the screen margin: board `Max(100)` + 4 gap + 38 panel. `Msg::Resize(width)` from main: ⇥ inert and focus back to board when the panel is hidden. Running agents spin with `App::frame()`. 243 tests.

- Round 3 (feedback): an agent whose meta says `finished: true` is never running, however recent; recency (10 min) only when the field is missing (a resumed agent's meta drops it while running). Same rule counts autopilot implementers. Autopilot only when the session's last user command is `/wa-autopilot` (`CommandScan`, incremental from the last offset); else every running agent gets its own line. 251 tests.

## Review

### validation · 2026-12-03

Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓.
11 findings, 1 major. Already fixed later: panel scrolls with the cursor (major), group gaps rewrite. Fixed at top of stack (#13 branch): transcript scans pruned each list, exhaustive status match, `agent_type: Option`, transcript offset via `?`, panel no longer imports Board (keys routed in `ActiveScreen`), imports merged. Kept as decided: no error state on the panel (#10 keeps last sessions); label "Agents" (glossary lists "agent" under Session → Also) kept by user choice, glossary row to add.

## Verification

manual validation — not run by agent (`verify.mode: off`).

## Feedback

- Round 3 · "Dans agent j'ai un truc in progress alors que j'ai aucune conversation en cours qui run" → defect: `finished` ignored for listing. · "Là un implementer travaille sur un truc mais je le vois pas" → defect: one-by-one implementers taken for an autopilot. Review deferred. Run: yours.

- Round 2 · "je vois aucun agent en cours alors que c'est bien le cas dans cette conv" → #12 was not in the test branch (conflict with #11): restacked on #11. Live detection of this session not checked by agent. Review deferred. Run: yours.

### sprint test · 2026-12-03

The sprint was tested on one branch (`sprint/tui-test`). Every feedback fix from that testing, and every review fix, sits at the top of the stack on `wa/13-add-multi-select-actions` (PR #26): they build on #13 code, so they couldn't go back to their own branch (user call).
