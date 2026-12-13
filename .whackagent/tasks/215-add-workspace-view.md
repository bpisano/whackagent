---
issue: 215
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- `↵` on a workspace (or a task in it) → Claude conversation left (existing PTY view), panel right: workspace tasks with their plan, 2 blank lines, then the timeline.
- Breadcrumb top: logo, `Inbox › <workspace title>` (title in project hue).
- Tasks block: state badge, `#n` title, plan steps `▸` in normal tone (never blue), upcoming titles dim, done steps hidden.
- Timeline, newest first, one entry per command run: kind icon + command (`/wa-code`), task tree `├─#n title` at `TASK_INDENT` with state path right (`○ → ◐ → ●`, history badges of #205: running `◐`, done green `✓`, created `+` green band, canceled `−` red band).
  - States reached during one command chain on one line, never a second entry.
  - PR merged outside Claude → own entry `PR #210 mergée`.
  - Absorbed workspace reopened → `reprise` entry.
- Questions and answers under their entry: detection and layout rules of #203 (`AskUserQuestion`, else last line ending `?` outside code; answer = picked option or next user message; `▎` question faint/secondary, `› ` answer bold ink, 3 lines max each).
- No times, no labels, no summaries.
- `shift+tab` toggles conversation ↔ panel (only here). `ctrl+z` closes.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `↵` on W15 → breadcrumb `Inbox › wa-autopilot #199-205`, conversation left, tasks then timeline right.
- `/wa-code #199` moving #199 todo → coding → to-test → one entry, `○ → ◐ → ●` on #199's line.
- An answered question → `▎` question then `› ` answer under its entry; unanswered → question alone.
- Plan arrows not blue, done steps hidden (render snapshot).
- No time, label or summary anywhere in the timeline (render snapshot).
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
