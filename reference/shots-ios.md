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

- Simulators per task (parallel closes): `${CLAUDE_PLUGIN_ROOT}/scripts/wa shots sims <key>` → `after:`, `before:` udids. Never clone or delete one yourself.
- `xcrun simctl status_bar <udid> override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3`. Light, dark only if a criterion says so.
- App scheme = `run`, else the app scheme of the project in `root`.
- No scheme in the base → skip every `before`, **Warning** `base without screenshot target`.

## Shoot

**Replay**:

0. **Nav** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa shots nav pull <key> ios <after Generated> <before Generated>`: the wiki's shared navigation → `Generated/Nav/` of each side (**Navigation**).
1. **Write** `{out}/ShotsTests.swift` — `final class ShotsTests: ShotCase`, one `@MainActor func test<Id><State>()` per state or sequence:
   - Reach it through `Nav/`: `launch`, `open<Screen>` / `run<Flow>`. Missing → write it in `Nav/screens/` (`Nav/flows/`), never in the test. Launch arguments only if the app reads them.
   - Ids, else static labels. `waitForExistence` before each tap and the shot.
   - System alert → `addUIInterruptionMonitor`, allow.
   - Debug menu behind a shake → `shake()`.
   - `snap("<id>-<state>")`. Crop → `snap("<id>-<state>", of: <element>)`: accessibility id, else label or hierarchy. Not found → skipped.
   - Behavior → one method, `snap("<id>-<n>", of: …)` after each step.
   - Re-shoot → file present: reuse it.
2. **Copy** it into `<App>Screenshots/Generated/` of each side. A `Nav/` file changed → copy it to the before side too.
3. **Build** both sides in parallel, warm: **build → Xcode cache**, `-derivedDataPath <git-dir>/whackagent/DerivedData` (the folder's, seeded, never fresh). `${CLAUDE_PLUGIN_ROOT}/scripts/wa-build lock <side folder> -- xcodebuild build-for-testing -scheme <App>Screenshots -destination 'platform=iOS Simulator,id=<udid>' -skipPackagePluginValidation`. Base build failed → retry once, else `before` failed. The lock waits out a land's rebuild: never around it. Base side = one locked block (checkout, build, run): `wa-build lock <base> -- bash <script>`.
4. **Run** both sides in parallel, after on `wa-shot-<key>`, before on `wa-shot-base-<key>`. Each: uninstall the app (bundle id from its `Info.plist`), status bar override, then `${CLAUDE_PLUGIN_ROOT}/scripts/wa-build lock <side folder> -- ${CLAUDE_PLUGIN_ROOT}/scripts/wa-shake -- xcodebuild test-without-building` same flags, `-resultBundlePath <tmp>/<side>.xcresult -parallel-testing-enabled NO`. Re-shoot → `-only-testing:<App>Screenshots/ShotsTests/<method>` per **Only** id.
5. **Fix** — after-side failure: its error (`xcrun xcresulttool get test-results tests`) and `tree` attachment → fix, rebuild after, re-run that method alone (`-only-testing`), until green. File changed → rebuild before. Before-side failure → that side skipped, never fixed.
6. **Extract** — `xcrun xcresulttool export attachments --path <xcresult> --output-path <tmp>/<side>/`, `manifest.json` → `{out}/<snap>-<side>.png`.

**Drive**: XcodeBuildMCP, same launch, taps and data on each side. UI tree first, ids before coordinates. Crop → `sips -c <h> <w> --cropOffset <y> <x>` on the element's bounds.

## Navigation

`{wiki}/screenshots/ios/`, kept between closes. Index = `{wiki}/screenshots.md`.

- `Common.swift` — launch, log in, alerts, `tapFirst`, crops.
- `screens/<Screen>.swift` — `extension ShotCase { func open<Screen>(_ app:) -> XCUIElement }`: launched app → that screen, its root returned. Glossary name.
- `flows/<Flow>.swift` — `run<Flow>(_ app:, snap:)`: glossary flow, steps built on `open…`.
- Path changed by the task → `tapFirst(app, [new, old])`: both sides pass. Path no side uses → drop it.
- After green → `wa shots nav push <key>`. Another close's edit kept aside as `<file>.<key>.swift`: merge it next run. New screen or flow → index line: name, file, traps.

## Rules

- Target = the project's. `/wa-update` offers `ShotCase.swift` diffs, never rewrites.
- `Generated/` only during a run, removed after, never committed.
- Never add launch arguments, hooks, ids or fixtures to the app for a shot.
- `replay: on` + scheme missing → drive instead, **Warning** `→ next: /wa-setup pr`.
