# Archtest

Architecture rules as unit tests wired into the build: a violation = a build error, for agents, devs and CI alike. Config `archtest.tool`, `archtest.command`. Templates = `${CLAUDE_PLUGIN_ROOT}/templates/archtest/`.

## Tools

| `archtest.tool` | lives in | run (`command` empty) | baseline |
|---|---|---|---|
| `harmonize` | `Architecture/` SwiftPM package + `.harmonize.yaml` at root | `swift test --package-path Architecture` | `Support/ArchBaseline.swift` |

Detect: `Architecture/Package.swift` depends on Harmonize → `harmonize`. Swift → `harmonize`. Other language → `none`.

## Layout

```
.harmonize.yaml                      ← root marker, excludes
Architecture/
├── Package.swift                    ← Harmonize 1.3.0, macOS host
├── build-phase.sh                   ← Xcode app only: clean macOS env, issues → errors on the offending line
└── Tests/ArchitectureTests/
    ├── Support/{ArchBaseline,ProjectTree}.swift
    ├── Principles/InheritanceTests.swift   ← one file = one subject
    └── Layers/ViewModelTests.swift         ← one @Test = one rule id
```

- `@Test` name = rule id = `Rule(id:)` = the module's `arch:` tag.
- Each `Rule` carries why + how to fix, citing its module section: the failure explains itself.
- Every `@Suite` is `@MainActor`: Harmonize deadlocks on the cooperative pool.
- Cost: first run ~20 s (swift-syntax), then ~3 s. `Architecture/.build/` stays local, git-ignored.

## Setup

One **Plan** (package, rules, baseline, draft). Existing `Architecture/` → keep it, diff vs template, offer missing rules. Never overwrite.

1. **Copy** from `swift/`:
   - `.harmonize.yaml` → repo root. `Package.swift` → `Architecture/`, plus `build-phase.sh` for an Xcode app. `Architecture/.build/` → `.gitignore`.
   - `Support/` + `global/*` + `<kind>/*` → `Architecture/Tests/ArchitectureTests/` (`app` → `app/`, else `package/`). Subject folders merge.
2. **Run** `archtest.command`. Build error → fix it, run again. Red twice → **Question**, first error shown.
3. **Baseline** each failing rule: the violation's type name (file name for `FileTree/` rules) → `ArchBaseline.entries["<id>"]`. Edit that dictionary only. Re-run: green.
   - Anything frozen → draft `Clear architecture baseline` (**store → create**), summary = count per rule.
4. **Wire** into the build, as **lint → Setup** 2:
   - Xcode app: edit `project.pbxproj`. One `PBXShellScriptBuildPhase`: `name = Architecture; shellPath = /bin/sh; alwaysOutOfDate = 1; showEnvVarsInLog = 0;`, `shellScript = "/bin/sh \"${SRCROOT}/<repo root from SRCROOT>/Architecture/build-phase.sh\"\n";`: runs `swift test` on the package, `archtest.command` unused. In the app target's `buildPhases`, before Sources. Every configuration of that target: `ENABLE_USER_SCRIPT_SANDBOXING = NO` (the sandbox denies reading the package). New 24-hex ids. Check `xcodebuild -list` parses.
   - No native hook (SwiftPM, other): `build.command` = `<archtest> && <build>`, `<build>` = the current command, empty → the stack default (`swift build`).
   - Say: add the command to CI next to the tests. Xcode: drag `Architecture/` into the workspace to see it in the Test navigator.
5. **Prove** — one build, green: Xcode → app scheme, iOS simulator destination.

## Rules

- `Architecture/` + `.harmonize.yaml` = the project's. `/wa-update` offers new template rules, never rewrites.
- Except `Architecture/build-phase.sh`: plugin-owned, `/wa-update` recopies it when it differs.
- Template rule new to a project → its violations join the baseline, as setup.
- Baseline shrinks only: an entry that passes or matches nothing fails the run → the fix deletes it, same change.
- Any architecture tool wired into a project fails its build: native build block (Xcode phase, `build.rs`, `prebuild`…), else `build.command` prefix. A tool for a new stack wires its own the same way.
- Review runs it too: `wa-verifier`, once per round. Failures = findings, fixed like any other.
- Agents never touch `Architecture/`, `.harmonize.yaml` or the wiring — no edit, no new baseline entry, no `.disabled`, no phase or prefix removed — except deleting a stale entry. Rule unmeetable → `BLOCKED:`.
- A rule changes through a task: module section + test, same commit.
- Each archtest-backed module section carries `arch: <rule ids>`. The tests prove it; the verifier runs them, never judges it by eye.
