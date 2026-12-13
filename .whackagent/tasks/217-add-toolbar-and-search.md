---
issue: 217
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Bottom = **hint bar** (keys of what has the cursor). Above it, a **toolbar** line, shown only while something waits on the user. No bottom margin under either.
- Confirm in the toolbar, no modal. Only for costly actions with no undo (merge):
  - blinking `?` (question pulse), `Merger` dim, `PR #210` strong, branch in running tone, ` → ` faint, target (`main` or sprint branch) green. Several picks → `Merger 3 PR #210 #211 #212 → main`.
  - While shown: everything dim except the tasks concerned.
  - `↵` merges, `esc` cancels.
- Search `/`: toolbar `Search : <query>█` + `N résultats` (nothing while the query is empty).
  - Matches: yellow text, underlined. Everything else secondary.
  - Scope: board then inbox (reading order, top left first); in a workspace view, its panel. Archive included.
  - `↵` → focus on the first result; then `n` next, `b` previous, across lists, focus follows.
  - `esc` while browsing → back to typing; `esc` again → clears and closes.
  - `↑` `↓` while typing → previous searches (session only, no duplicates).
  - Changing screen (open, back, switch project) closes the search.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `⇥` on a task with a PR to merge → toolbar `? Merger PR #210 wa/42-… → main`, rest of the screen dim; `esc` → nothing merged.
- `/` → `Search :` with no count; type `tim` → `2 résultats`, matches yellow underlined (render snapshot).
- `↵` → cursor on the first match on the board; `n` `n` → moves into the inbox.
- `esc` while browsing → typing again, query kept.
- `/` `↑` → last query back.
- `↵` on a workspace while searching → search closed.
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
