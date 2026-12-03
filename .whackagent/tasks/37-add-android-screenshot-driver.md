---
issue: 37
status: to-close
wiki: [[agents]]
note: Split from #34, grilled 2026-12-03 with it.
created: 2026-12-03
---

## Context / Decisions

- Driver for surfaces of kind `android` in `wa-screenshot`, reached through the `surfaces:` list and the shot request from #34 / #31.
- Capture: mobile-mcp on the surface target (emulator or device), app built from the surface `run`.
- Before = same driver on a base worktree, same size and data. Crop and sequences from the shot request (#31) apply.
- Driver unavailable (tool missing, app won't start) → no shot, `⚠️` shot line, PR still published.

## Acceptance criteria

- A task changing an Android screen: its PR shows it before/after.
- No emulator or device → `⚠️` line, PR published.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/34-add-ui-surfaces-for-screenshots @ 2b4449e

- `reference/shots-android.md` (new, 387 words): driver per **shots → Driver contract**, drive only (no replay).
- Needs: `adb` + mobile-mcp tools. Device from `adb devices` by surface `target` (`emulator` → `emulator-*`, `device` → other serial, first match). None → SKIPPED `no emulator or device`.
- Launch: build each side from `root` (`run`, else `./gradlew assembleDebug`), uninstall package (`aapt2 dump packagename`), install APK, portrait, light mode, status bar demo mode (09:41, full battery). Base build failed → `before` skipped.
- Shoot: UI tree first, files via `adb exec-out screencap -p` (`mobile_take_screenshot` writes no file), crop with `sips` on UI-tree bounds.
- Rules: demo mode, night mode, rotation restored; only the surface package uninstalled.
- Note: config template allows `target: simulator`; on an android surface it matches no device → every shot skipped.
- Build: lint-skills ✅, clippy ✅, release build ✅, cargo test ✅. No Android project here: no runtime proof.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 correctness: `simulator` target matched no serial → maps to `emulator-*`, no target → first listed
- fixed 🟠 correctness: device commands without `-s <serial>` → every adb command `-s <serial>`
- fixed 🟡 correctness: `aapt2` missing from Needs, `<module>` undefined, demo / rotation settings not restored → added
- fixed 🟡 correctness: side order unstated → device state once, per side `after`/`new` then `before`
- fixed 🟡 structure: shared rules restated → removed
- fixed 🟡 style: separators, `none` / `None`, mixed adb forms
- accepted 🟡 elegance: sips crop duplicated with shots-ios → move into shots.md later (would edit #34's file)

## Verification

manual validation — not run by agent (verify.mode: off).

## Feedback
