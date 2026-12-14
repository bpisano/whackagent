# Shots · iOS

Driver for `kind: ios` (**shots → Driver contract**). Replay: one XCUITest written once, replayed by `xcodebuild` on both sides. Else drive. Template = `${CLAUDE_PLUGIN_ROOT}/templates/shots/`.

## Needs

- Xcode, a simulator. `target: device` → simulator anyway.
- Replay: `pr_screenshots.replay: on` + scheme `<App>Screenshots` on the task branch (**Setup**). Else drive: XcodeBuildMCP.

## Setup

Only an `ios` surface + `pr_screenshots.mode: auto`. One **Plan** row. Target present → keep it, diff `ShotCase.swift` with the template, copy on yes.

```
<App>.xcodeproj
<App>Screenshots/                 ← UI Testing Bundle, synchronized folder (Xcode 16+)
├── Support/ShotCase.swift        ← committed, from template
└── Generated/                    ← git-ignored; one task's tests, only during a run
```

1. **Create**: XcodeGen / Tuist spec → add target + scheme, regenerate. Xcode MCP → `XcodeNewTarget`, UI Testing Bundle `<App>Screenshots`. Else → say: File › New › Target › UI Testing Bundle, **Warning**, `replay: off`, `→ next: /wa-setup pr`. Stop.
2. **Clean** — delete the test files Xcode generated. Copy `ShotCase.swift` → `<App>Screenshots/Support/`.
3. **Schemes** — shared scheme `<App>Screenshots`, test action = this target alone. Out of every other scheme and test plan: CI and dev tests never run it.
4. **Ignore** — `<App>Screenshots/Generated/` → `.gitignore`.
5. **Prove** — `xcodebuild build-for-testing -scheme <App>Screenshots -destination 'generic/platform=iOS Simulator'` + **build → Xcode cache** green. Red → stop, report the first error.
6. `pr_screenshots.replay: on`.

Present = `xcodebuild -list` shows scheme `<App>Screenshots`.

## Launch

None: `wa shots run` builds, boots its own simulators, runs. Never clone, boot, build or delete yourself.

## Shoot

**Replay** — you write the test, `wa` runs it:

1. **Write** `{out}/ShotsTests.swift` — `final class ShotsTests: ShotCase`, one `@MainActor func test<Id>()` per state or sequence:
   - Reach it through the wiki's navigation (`{wiki}/screenshots/ios/`, **Navigation**): `launch()`, `open<Screen>` / `run<Flow>`. Missing → add it under `screens/` (`flows/`) of the wiki, never inline.
   - Ids, else static labels, every query ending in `.firstMatch`. `waitForExistence` before each tap and the shot. No `sleep` past 1 s.
   - `snap("<id>")`. Crop → `snap("<id>", of: <element>)`. Behavior → `snap("<id>-<n>")` after each step.
2. **Run** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa shots run <key> {out}/ShotsTests.swift`, `--before` when a shot is `before/after`. Exit 3 → `wa shots wait <key>`, again until 0 or 1. Each call ≤ 3 min: never background, never poll.
3. **Read** — `📸` lines = the PNGs (`<snap>-after.png`, `<snap>-before.png`). `❌ <test>: <why> · tree: <file>` → read that tree, fix the test or the nav file, `wa shots run … --only <test>`. Two fixes max per test, then that shot skipped.
4. `❌ before` → those before shots skipped, never fixed.

**Drive**: XcodeBuildMCP, same launch, taps and data on each side. UI tree first, ids before coordinates. Crop → `sips -c <h> <w> --cropOffset <y> <x>` on the element's bounds.

## Navigation

`{wiki}/screenshots/ios/`, kept between closes. Index = `{wiki}/screenshots.md`.

- `Common.swift` — launch, log in, alerts, `tapFirst`, crops.
- `screens/<Screen>.swift` — `extension ShotCase { func open<Screen>(_ app:) -> XCUIElement }`: launched app → that screen, its root returned. Glossary name.
- `flows/<Flow>.swift` — `run<Flow>(_ app:, snap:)`: glossary flow, steps built on `open…`.
- Path changed by the task → `tapFirst(app, [new, old])`: both sides pass. Path no side uses → drop it.
- `wa shots run` copies it to each side and saves the after side's changes back when green. Another close's edit kept aside as `<file>.<key>.swift`: merge it next run. New screen or flow → index line: name, file, traps.

## Rules

- Target = the project's. `/wa-update` offers `ShotCase.swift` diffs, never rewrites.
- `Generated/` only during a run, removed after, never committed.
- Never add launch arguments, hooks, ids or fixtures to the app for a shot.
- `replay: on` + scheme missing → drive instead, **Warning** `→ next: /wa-setup pr`.
