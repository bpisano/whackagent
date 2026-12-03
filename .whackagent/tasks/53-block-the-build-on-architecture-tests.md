---
issue: 53
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03. Architecture tests run only at review today; they must fail the build.
created: 2026-12-03
---

## Context / Decisions

> les test harmonize (et d'archi en general) doivent empecher le build. POur les projets iOS, il faut probablement mettre les tests dans un build phase. POur els autres, je sais pas mais il faut que ce soit strict

- Rule, once in the reference that owns archtest: any architecture tool wired into a project fails its build. Review keeps running it too.
- Xcode app (`archtest.tool: harmonize`): `/wa-setup` adds a Run Script build phase "Architecture" to the app target, before Compile Sources, every configuration. Runs `swift test --package-path Architecture` (or `archtest.command`) in a cleaned macOS env (xcodebuild's iOS vars such as `SDKROOT`, `PLATFORM_NAME` break `swift test`). Red → build fails, failures shown as Xcode errors on the offending line. Baseline violations still pass.
- No native hook (SwiftPM only, other stacks): `/wa-setup` chains the archtest before `build.command` (`<archtest> && <build>`). That is what agents and the TUI run.
- Other languages: no archtest tool yet. A later task adding one must wire its stack's native build block (build.rs, prebuild…). Not here.
- Existing projects: migration `0.44 · Archtest build phase` via `/wa-update`: detects `harmonize` without the phase, adds it, chains `build.command`. Runs the tests once first; red → says so, proposes regenerating the baseline instead of leaving a red build.
- No git hook.

## Acceptance criteria

- `/wa-setup` with harmonize on an Xcode app: the app target has an "Architecture" build phase before Compile Sources.
- Break a rule (a class inheriting another), build in Xcode → build fails, error on that file and line, message cites the convention.
- Same with the violation in the baseline → build green.
- `xcodebuild` for an iOS simulator destination runs the phase without env errors.
- Project without a native hook: config `build.command` starts with the archtest; a broken rule makes it exit non-zero.
- `/wa-update` on a project with harmonize and no phase → plan row `0.44 archtest-build-phase`, phase added, `build.command` chained; tests red beforehand → told, baseline regeneration proposed.
- `scripts/lint-skills` green, `scripts/test-archtest` green.

## Implementation

- `reference/archtest.md` Rules: wired architecture tool fails its build (native step, else `build.command` prefix); review still runs it. "implementer never pays the build" gone. Setup step 4 **Wire** mirrors lint Wire.
- Xcode app: `PBXShellScriptBuildPhase` "Architecture" before Sources, `/bin/sh "${SRCROOT}/<rel>/Architecture/build-phase.sh" <archtest.command>`, `alwaysOutOfDate = 1`, `ENABLE_USER_SCRIPT_SANDBOXING = NO` on that target (sandbox denies reading the script otherwise), `xcodebuild -list` check.
- New `templates/archtest/swift/build-phase.sh`: `env -i` clean env, `swift test --event-stream-output-path`, `/usr/bin/jq` → `<path>:<line>:<col>: error: RULE … HOW TO FIX … See <module> → <section>`; no events (compile error) → log errors + log path.
- No native hook → `build.command` = `<archtest> && <build>`.
- Migration `0.44-archtest-build-phase.md`: Detect harmonize without phase / prefix; red run first → count per rule, propose baseline regen.
- wa-update Sync: `build-phase.sh` differs → recopied. wa-setup Q14 wording. config.md comment.
- `scripts/test-archtest` runs the phase under fake iOS env: bad → one error per rule, bad + baseline → green.
- Proof: lint-skills, clippy, cargo build, cargo test, test-archtest green (swiftly off PATH: its swift 6.2.3 crashes on Xcode 27 SDK, pre-existing). Scratch xcodegen iOS app from app-bad fixture, `xcodebuild` iOS Simulator: 13 errors on offending file:line, BUILD FAILED before compile; baseline → phase passes.
- Gaps: Xcode IDE inline display, hand-edited pbxproj on a real project, SwiftPM prefix, migration end to end untested. Swift 6.0 (Xcode 16.0–16.2) may lack `--event-stream-output-path` → build still fails, log lines only.
- main merged into the branch first (grill base lacked `tui/`).

## Review

- validation 2026-12-03, round 1: 🟠 phase with `archtest.command` lost per-line errors (no event stream) · 🟡 wa-update recopy contradicted archtest Rules · 🟡 build-phase.sh copied to non-Xcode projects · 🟡 jq missing on macOS 14 · 🟡 test-archtest didn't check the convention citation · 🟡 migration `No →` ambiguous · 🟡 README not updated.
- Autofix: phase always runs `swift test` on the package with the event stream, `archtest.command` unused there (said in archtest.md + config comment); build-phase.sh plugin-owned, recopied by `/wa-update`, copied for Xcode apps only; jq looked up in /usr/bin, /opt/homebrew/bin, /usr/local/bin, warning if none; test regex requires `See … →`; `Declined →`; README says a violation fails the build.
- Round 3: clean, 4 lenses. lint-skills + test-archtest green (swiftly off PATH: its swift 6.2.3 crashes on this SDK, pre-existing).

## Verification

manual validation — not run by agent (verify.mode off). Build, test-archtest, scratch xcodebuild = proof.

## Feedback
