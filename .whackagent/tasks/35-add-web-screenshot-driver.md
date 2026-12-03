---
issue: 35
status: to-close
wiki: [[agents]]
note: Split from #34, grilled 2026-12-03 with it.
created: 2026-12-03
---

## Context / Decisions

- Driver for surfaces of kind `web` in `wa-screenshot`, reached through the `surfaces:` list and the shot request from #34 / #31.
- Capture: Playwright headless, viewport fixed 1280×800, dev server from the surface `run`, waits for network idle.
- Before = same driver on a base worktree, same size and data. Crop and sequences from the shot request (#31) apply.
- Driver unavailable (tool missing, app won't start) → no shot, `⚠️` shot line, PR still published.

## Acceptance criteria

- A task changing a web page: its PR shows the page before/after at a fixed 1280×800 viewport.
- A shot request for one component: the PR shows that element alone, cropped by its locator.
- No Playwright installed → `⚠️` line naming the install command, PR published.
- `scripts/lint-skills` green, budgets kept.

## Implementation

stacked on: wa/34-add-ui-surfaces-for-screenshots @ 2b4449e

- `reference/shots-web.md` (new, 510 words): driver per **shots → Driver contract**.
- Needs: `node -e` resolve of `playwright` from the task root (fallback `@playwright/test`). Missing → SKIPPED `playwright missing: npm i -D playwright && npx playwright install chromium`. Chromium checked at launch, own `try`: fail → `chromium missing: npx playwright install chromium`.
- Launch: surface `run` (else `npm run dev`) in background, URL read from its output (first `http://localhost:<port>` / `127.0.0.1`), 60 s timeout → `server did not start`. Sides run one after the other, server killed between. Base worktree installs from lockfile first.
- Shoot: node script in the out dir, Playwright resolved from the task root (fallback `@playwright/test`), headless chromium, 1280×800, light, reduced motion, network idle + fonts. Steps → `goto` / `click` / `fill` / `keyboard.press`. Locators: role, test id, text, CSS last. Component → `locator.screenshot` on `crop:`. One `try` per state.
- Rules: never edit the app, no mocks; kills server groups, deletes `shoot-*.cjs`, `server-*.log`.
- Viewport fixed 1280×800: no viewport key in `surfaces:` (follow-up if mobile viewport needed).
- Build: lint-skills ✅, clippy ✅, release build ✅, cargo test ✅. Playwright not installed here: script never run on a page.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 3 autofix rounds
- fixed 🟠 correctness: Playwright resolved by NODE_PATH, Needs checked `npx` only → `require.resolve` from task root, fallback `@playwright/test`, same check in Needs
- fixed 🟡 correctness: Chromium launch outside its own `try` → own `try`, skip with install command
- fixed 🟡 correctness: process group kill unspecified → `set -m`, `kill -- -<pid>`, port free before next side
- fixed 🟡 correctness: lockfile → install command implied → mapped, Yarn Berry `--immutable`
- fixed 🟡 correctness: `networkidle` never settles on polling pages → `load`, 5 s networkidle ignored on timeout, fonts
- fixed 🟡 correctness: criterion said viewport from the surface → fixed 1280×800
- fixed 🟡 structure: runner name missing → `Runner: playwright`
- fixed 🟡 style: Implementation notes stale

## Verification

manual validation — not run by agent (verify.mode: off).

## Feedback
