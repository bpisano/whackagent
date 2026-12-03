---
issue: 36
status: to-close
wiki: [[agents]]
note: Split from #34, grilled 2026-12-03 with it.
created: 2026-12-03
---

## Context / Decisions

- Driver for surfaces of kind `terminal` in `wa-screenshot`, reached through the `surfaces:` list and the shot request from #34 / #31.
- Capture: the surface `run` in a PTY at a fixed size (default 120×30), keys from the shot request, screen grabbed as ANSI and rendered to PNG with the terminal's colors.
- Before = same driver on a base worktree, same size and data. Crop and sequences from the shot request (#31) apply.
- Driver unavailable (tool missing, app won't start) → no shot, `⚠️` shot line, PR still published.

## Acceptance criteria

- A task changing a TUI screen: its PR shows that screen before/after as PNG, colors kept.
- A behavior request (keys pressed): 2–3 cropped frames in a row.
- Wide glyphs and box drawing render aligned.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/34-add-ui-surfaces-for-screenshots @ 2b4449e

- `reference/shots-terminal.md` (new, 487 words): driver per **shots → Driver contract**.
- Launch: tmux on its own server `-L wa-shot-<side>`, 120×30 grid, `status off`, `window-size manual`, RGB. Keys via `send-keys`, settled when two plain captures 300 ms apart match.
- Shoot: vhs attaches to the tmux session and screenshots (xterm.js keeps wide glyphs and box drawing on the grid). Crop: glossary Part → its rendered title in the plain capture → enclosing box frame → cells to pixels → `magick` crop; same region both sides, from `after`. Behavior → one session, a shot per step.
- freeze, aha, SVG renderers forbidden: freeze v0.2.2 broke box lines, SGR 44 background, color reset, emoji in a test.
- Missing tool → SKIPPED `<tool> missing — brew install tmux vhs imagemagick` (+ Linux commands). Temp files in `{out}/.term/`, removed.
- Proven here on this repo's TUI: tmux launch, send-keys, ANSI capture, kill-server. Not proven: vhs render and crop math (vhs not installed); cell size estimates to check on first run.
- Build: lint-skills ✅, clippy ✅, release build ✅, cargo test ✅.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 3 autofix rounds
- fixed 🟠 correctness: settle ran during the build → build first outside tmux, launch the binary, settle clock from launch
- fixed 🟠 correctness: crop counted characters, wide glyphs shift it → display columns (wcwidth), 0-based
- fixed 🟠 correctness: sides shared temp files, order unstated → `{out}/.term/<side>/`, `after`/`new` first then `before`, crop from `<after|new>` text
- fixed 🟡 correctness: runner name missing → `Runner: vhs`
- fixed 🟡 structure: renderer ban under Needs → Rules
- fixed 🟡 style: `{tmp}` used before defined → first in Launch
- fixed 🟡 elegance: Behavior line repeated → merged
- wa-screenshot Return example fixed in #34 (schema)

## Verification

manual validation — not run by agent (verify.mode: off).

## Feedback
