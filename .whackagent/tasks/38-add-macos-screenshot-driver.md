---
issue: 38
status: to-close
wiki: [[agents]]
note: Split from #34, grilled 2026-12-03 with it.
created: 2026-12-03
---

## Context / Decisions

- Driver for surfaces of kind `macos` in `wa-screenshot`, reached through the `surfaces:` list and the shot request from #34 / #31.
- Capture: app built and launched from the surface `run`, `screencapture -l <window id>` of its main window.
- Before = same driver on a base worktree, same size and data. Crop and sequences from the shot request (#31) apply.
- Driver unavailable (tool missing, app won't start) → no shot, `⚠️` shot line, PR still published.

## Acceptance criteria

- A task changing a macOS window: its PR shows it before/after, window only, no desktop.
- Screen Recording permission missing → `⚠️` line saying which permission, PR published.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/34-add-ui-surfaces-for-screenshots @ 2b4449e

- `reference/shots-macos.md` (new, 511 words): driver per **shots → Driver contract**.
- Needs: `xcodebuild`, `screencapture`; a compiled Swift check (`swiftc`, `swift -e` can't link these symbols) prints Screen Recording + Accessibility. Screen Recording missing → every shot skipped, reason names the permission and its System Settings path. Accessibility missing → only default uncropped shots, others skipped naming Accessibility.
- Launch: each side built in parallel, own `-derivedDataPath`, `-skipPackagePluginValidation`, base build retried once; `run` = scheme name. App launched one side at a time with `-ApplePersistenceIgnoreState YES -NSRequiresAquaSystemAppearance YES` (one launch only, nothing saved), window set to 1280×800 at {40, 60} via System Events.
- Shoot: main window id from a compiled CGWindowList lookup, `screencapture -l <id> -o -x` (window only, no shadow). Proven here on System Information.
- Open: `-NSRequiresAquaSystemAppearance` is deprecated, untested for light mode. A `run` given as a shell command isn't handled.
- Build: lint-skills ✅, clippy ✅, release build ✅, cargo test ✅.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: quit by bundle id could quit the user's own app → quit by PID, `kill -9` after 10 s
- fixed 🟡 correctness: PID read once right after `open -n` → read inside the wait loop
- fixed 🟡 correctness: Launch built both sides always, unclear trees → sides wanted, `new`/`after` from task tree, `before` from base, `after` first
- fixed 🟡 elegance: force casts in `win.swift` → `as?`, `?? 0`
- fixed 🟡 style: `swift` → `swiftc` in Needs, step **Shoot** → **Capture**

## Verification

manual validation — not run by agent (verify.mode: off).

## Feedback
