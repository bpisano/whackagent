---
issue: 11
status: todo
wiki: [[tui]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Port of the validated "crochet" design (artifact https://claude.ai/artifact/1jEFtZzztwzhprF2dZxriT, proposal F), refined by the new `/wa-proto`.
- Nav: logo line full width + progress. Project tabs: selected = project color background, dark bold text; others in their color. `[ ]` / `← →` switch, tab remembered.
- Board grouped by sprint with a bracket (`┌─ name` italic secondary, `│` rail, `└─`). Every row has its state icon; sorted by step; blank line between steps; unsprinted tasks last without header; last 3 done + `+ n fini`.
- Display states from #14: ⏸ interrupted, 🔒 held by someone else / orphan, ⚠ unpushed.
- ↵ opens the conversation (#14). PR number at right, blue underlined, cmd+click opens it (OSC 8). Task numbers not links.
- Project tab grey when the project has no live agent and no PR to merge; the selected tab keeps its project color.
- `{` / `}` move the open project one slot left / right; order saved in the cache, restored at launch.

## Acceptance criteria

- Rendering matches the proto at 150, 120 and 80 columns (`--render`).
- ↵ on any row never opens a URL.
- cmd+click on `PR #54` opens the PR in iTerm.
- Switching tab keeps the cursor per project.
- `}` then relaunch: the project stays in its new slot.
- A project with no agent and no PR to merge shows a grey tab.

## Implementation

## Review

## Verification

## Feedback
