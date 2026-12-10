# Shots · iOS

Driver for `kind: ios` (**shots → Driver contract**). Replay: one XCUITest written once, replayed by `xcodebuild` on both sides. Else drive. Template = `${CLAUDE_PLUGIN_ROOT}/templates/shots/`.

## Needs

- Xcode, a simulator. `target: device` → simulator anyway.
- Replay: `pr_screenshots.replay: on` + scheme `<App>Screenshots` on the task branch (**Setup**). Else drive: XcodeBuildMCP, `ToolSearch` `select:build_sim,boot_sim,install_app_sim,launch_app_sim,snapshot_ui,tap,type_text,screenshot,stop_app_sim`.

## Setup

Only an `ios` surface + `pr_screenshots.mode: auto`. One **Plan** row. Target present → keep it, diff `ShotCase.swift` with the template, copy on yes.

```
<App>.xcodeproj
<App>Screenshots/                 ← UI Testing Bundle, synchronized folder (Xcode 16+)
├── Support/ShotCase.swift        ← committed, from template
└── Generated/                    ← git-ignored; one task's tests, only during a run
```

1. **Create**, first that applies:
   - `project.yml` (XcodeGen) / `Project.swift` (Tuist) → add target + scheme to the spec, regenerate.
   - Xcode MCP → `XcodeNewTarget`, UI Testing Bundle `<App>Screenshots`, target the app.
   - Else → say: File › New › Target › UI Testing Bundle `<App>Screenshots`. Then **Warning**, `pr_screenshots.replay: off`, `→ next: /wa-setup pr` once done. Stop.
2. **Clean** — delete the test files Xcode generated. Copy `ShotCase.swift` → `<App>Screenshots/Support/`.
3. **Schemes** — shared scheme `<App>Screenshots`, test action = this target alone. Out of every other scheme and test plan: CI and dev tests never run it.
4. **Ignore** — `<App>Screenshots/Generated/` → `.gitignore`.
5. **Prove** — `xcodebuild build-for-testing -scheme <App>Screenshots -destination 'generic/platform=iOS Simulator'` + **build → Xcode cache** green. Red → stop, report the first error.
6. `pr_screenshots.replay: on`.

Present = `xcodebuild -list` shows scheme `<App>Screenshots`.

## Launch

- One simulator for every shot: session default, else latest standard iPhone (not Pro Max, not mini).
- `xcrun simctl status_bar <udid> override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3`. Light, dark only if a criterion says so.
- App scheme = `run`, else the app scheme of the project in `root`.
- Replay + no scheme in the base → skip every `before`, **Warning** `base without screenshot target`.

## Shoot

**Replay**:

1. **Write** `{out}/ShotsTests.swift` — `final class ShotsTests: ShotCase`, one `@MainActor func test<Id><State>()` per state or sequence:
   - `XCUIApplication()`, `launch()`. Launch arguments / environment only if the app already reads them.
   - Navigate from code: accessibility ids, else static labels. `waitForExistence` before each tap and before the shot.
   - System alert → `addUIInterruptionMonitor`, allow.
   - `snap("<id>-<state>")`. Crop → `snap("<id>-<state>", of: <element>)`: accessibility id, else label or hierarchy. Not found → skipped.
   - Behavior → one method, `snap("<id>-<n>", of: …)` after each step.
   - Re-shoot → file present: reuse, change nothing.
2. **Copy** it into `<App>Screenshots/Generated/` of each side.
3. **Build** both sides in parallel (`&`, `wait`): `xcodebuild build-for-testing -scheme <App>Screenshots -destination 'platform=iOS Simulator,id=<udid>' -derivedDataPath <tmp>/dd-<side> -skipPackagePluginValidation` + **build → Xcode cache**. Base build failed → retry once, else `before` failed.
4. **Run** after, then before, never together. Each: `xcrun simctl uninstall <udid> <bundle id>` (from the built app's `Info.plist`), then `xcodebuild test-without-building` same flags, `-resultBundlePath <tmp>/<side>.xcresult -parallel-testing-enabled NO`. Re-shoot → `-only-testing:<App>Screenshots/ShotsTests/<method>` per **Only** id.
5. **Fix** — after-side method failed: read its failure (`xcrun xcresulttool get test-results tests --path …`) and its `tree` attachment, fix that method, rebuild after, re-run it alone. ≤ 2 rounds, then skipped. File changed → rebuild before. Before-side failure = state absent before: no fix.
6. **Extract** — `xcrun xcresulttool export attachments --path <xcresult> --output-path <tmp>/<side>/`. `manifest.json` maps each snap to its file → move to `{out}/<snap>-<side>.png`.

**Drive**: build per **wa-implementer** step 3 (`-skipPackagePluginValidation`), XcodeBuildMCP, same launch, taps and data on each side. UI tree first, accessibility ids before coordinates. Crop → full shot cut to the element's UI-tree bounds: `sips -c <h> <w> --cropOffset <y> <x>`.

## Rules

- Target = the project's. `/wa-update` offers `ShotCase.swift` diffs, never rewrites.
- `Generated/` holds files only during a run: removed after, whatever happened. Never committed.
- Never add launch arguments, hooks, ids or fixtures to the app for a shot.
- `replay: on` + scheme missing → drive instead, **Warning** `→ next: /wa-setup pr`.
