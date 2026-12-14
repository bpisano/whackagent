---
name: wa-setup
description: Configures whackagent in a project, or re-asks its questions to change settings.
---

# /wa-setup

Sets up whackagent. Re-run = same questions. Plugin updates → `/wa-update`.

Read: voice, components, tasks, git, build, lint, archtest, shots, shots-ios, pr-flow, store-files, store-github, store-plane

## Steps

1. **Pick the run.** No `.whackagent/config.md` → **First setup**. Else **Re-run**.
   - Arg (`tasks`, `paths`, `review`, `build`, `branch`, `commit`, `verify`, `pr`, `languages`, `lint`, `archtest`) → that section's **Questions** only. First setup + arg → say it's ignored.
2. **Run the block.**

## First setup

1. **Detect**, no questions yet:
   - Language: `Package.swift` / `*.xcodeproj` → swift · `tsconfig.json` / `package.json` → typescript · else generic.
   - Swift kind: app target or `@main App` / UIKit lifecycle → `app` · `Package.swift` lib/exe → `package` · else `cli` / `server`.
   - SwiftUI: any `import SwiftUI`.
   - GitHub: `origin` on github.com + `gh` installed. Team = org owner, or several authors in `git shortlog -sn | head`.
   - Apple refs (Swift + SwiftUI): `xcrun agent skills export --output-dir <temp>` yields `swiftui-*` folders (Xcode 27+).
   - UI project: kind `app`, or SwiftUI/UIKit, React/Vue/Svelte, Compose. Then scan silently:
     - catalogs (`.xcstrings`, `*.lproj`, `locales/`, `values-*/strings.xml`); source = dev region
     - 20–40 UI strings → person (tu/vous), tone; poor copy (verbose, literal) → not the reference, say so
     - context: README, `fastlane/metadata`, landing copy
   - Glossary candidates (**voice → Learning**):
     - recurring domain nouns in code, strings, README → **Concepts**
     - UI: screen types (`*View`, `*Screen`, routes) → **Screens**; views on 2+ screens → **Parts**; navigation (`NavigationStack`, coordinators, router) → **Flows**
   - Surfaces (**shots → Surfaces**), `root` = folder, `name` = its name: iOS / macOS app target → `ios` / `macos`, Gradle `com.android.application` → `android`, `package.json` `dev` script + web framework → `web`, ratatui / bubbletea / ink → `terminal`.
   - Linter → **lint → Tools**. Archtest → **archtest → Tools**.
   - Build wrapper: `cli/`, `bin/`, `scripts/`, `Makefile` target. Project `CLAUDE.md` / README "ALWAYS use X to build" → binds the implementer.
2. **Ask** **Questions**.
3. **Scaffold** → **Scaffold**; `github` → **GitHub scaffold**, `plane` → **Plane scaffold** too.
4. **Offer wiki seeding**: `architecture` + one page per subsystem, from source. Yes only.
5. **Compress** if `compress_wiki: true`: `caveman-compress` config + wiki pages written now, delete `*.original.md`. Never backlog, tasks, reports. Wiki outside `.whackagent/` → ask first, recommend `compress_wiki: false`.

## Questions

One **Question** each, detected value as default. 7–14 total, rest = template default. Ask 7 before 6.

1. **Languages** — discussion: detected from the user. `pr_language` (PR flow or `close.strategy: pr`): language of the last 10 merged PRs (`gh pr list --state merged`), else discussion.
2. **Language + kind** — confirm (`app` / `package` / `cli` / `server`); kind picks the architecture module.
3. **Review toggles** — ask `review.public_doc` (`///` on public API). Offer the others.
4. **Build** — wrapper detected only: `<X>`, or XcodeBuildMCP / default? → `build.command` (+ `build.test_command` if tests). Project path wins.
   - Always: `worktree.share` → **build → Detect**.
5. **Commit** → `auto_commit_after_validation`.
   - Say: author = machine git config, never Claude (**git → Commits**). Never ask for or store an author.
   - `user.email` empty → say so now.
   - Outside autopilot, nothing committed before validation.
6. **Branch** — PR flow → skip (`branch.per_task: true`, no close question).
   - Branch per task (`wa/add-apple-login`) or current? → `branch.per_task`. Yes → confirm `branch.prefix`, `branch.base` (`current` or `main`).
   - Say: + auto-commit → closing checks out the next task branch (`branch.checkout_next`, offer off). `/wa-autopilot` always branches.
   - `per_task` → **on close**: `close.strategy` (`nothing` | `pr` | `merge`) + `close.target`, recommend `nothing`.
     - Sprint task merges into its sprint branch first; this sets the sprint's end.
     - `pr` needs `gh`, asks before each PR. `close.delete_branch` stays `auto`.
7. **Task store** — GitHub remote only, else `files` → `tasks.backend`. Recommend `github` for a team, `plane` if the team runs Plane, `files` alone.
   - Explain `github`: issue per task on a Project (column = state, order = priority, sprint = milestone); task file on `wa/<n>-<slug>`, cards follow your pushes and merges (no GitHub Actions); locks; one draft PR per task.
   - `plane`: same flow, work item per task on a Plane project (state, estimate, label, module). Asks the project URL. Plane reachable from each machine.
8. **Paths** → `paths.*`, recommend `.whackagent/`. One question, per path only on "some of them". `board` → no backlog.
   - Shared wiki/backlog → committed folder (`docs/`). `paths.reports` stays local.
   - Absolute OK. `.whackagent/config.md` never moves.
9. **Apple references** — detected only. Copy into `{conventions}/apple/`? Recommend yes. Say: Apple text goes into your repo (public: your call); `/wa-update` refreshes.
10. **Wording** — UI only → **Project voice** in `{conventions}/wording.md`. Up to 3, `AskUserQuestion`, user's language:
    - **Base tone** — 4 likeliest of `neutral`, `sober`, `complice`, `premium`, `energetic` (`${CLAUDE_PLUGIN_ROOT}/conventions/wording/tones.md`). Other → `base: custom`, text in **Voice**.
    - **Person** — languages with it only (tu/vous/impersonal, du/Sie, tú/usted).
    - **Audience** — `general`, `tech`, `young`, `pro`.
    - Detected first, recommended. Clear from scan → skip, confirm in summary.
    - Each option previews one button, empty state, error, destructive confirm; real strings if any.
11. **Verify** — surfaces detected, or kind `app` → confirm → `surfaces:`, `target` per `ios` / `android`. Then `verify.mode`. Autopilot always drives. Attended: agent drives, or you test? Recommend you test (`autopilot`).
    - `always` = agent drives too. Name `off` only on pushback.
    - iOS → XcodeBuildMCP. Android / device → needs `mobile-next/mobile-mcp`, say so.
12. **PR screenshots** — a surface + a PR (PR flow or `close.strategy: pr`) → `pr_screenshots.mode`, recommend `auto`. `width` not asked.
    - Say: shot once at validation, a changed screen before/after (**pr → Screenshots**).
    - `gh` < 2.102 → say to upgrade.
    - `auto` + `ios` surface → screenshot UI test target? → `replay`, recommend yes. Say: one test per task, replayed before/after, never committed.
13. **Lint** — strict linter on the build? → `lint.tool`, recommend yes (`none` on no).
    - Say: violation = build error, for agents and CI; old code baselined, a task drafted to clear it. Rules yours to edit.
14. **Archtest** — detected tool only. Architecture rules as unit tests? → `archtest.tool`, recommend yes.
    - Say: layers, naming, file tree checked by tests (`Architecture/`); a violation fails the build; agents never edit them; old code baselined, a task drafted.

## Scaffold

- Never overwrite a file without asking. Paths = `paths.*` values, parents created; only `.whackagent/config.md` fixed.
- **Config**: `${CLAUDE_PLUGIN_ROOT}/templates/config.md`, answers + `paths:` filled, `whackagent_version` = installed (**wa-update** step 2).
- **Modules** `${CLAUDE_PLUGIN_ROOT}/conventions/` → `{conventions}/`, relevant only:
  - Swift: `style`, `elegance`, `testing`, `architecture-global`; `architecture-app` (`app`) else `architecture-package`; `swiftui` if used.
  - TypeScript / generic: `<lang>.md` alone.
  - Apple (Q10 yes): export's `swiftui-*` folders only → `{conventions}/apple/`, `apple.md` beside modules. Delete the export. Never export into `{conventions}/`. Commit `apple/`: worktrees see committed files only.
  - Wording (UI): `wording.md` + whole `wording/`. Fill **Project voice** (`languages` source first = `ui_strings_language`, `person`, `base`, `audience`). **Voice**: 2–3 sentences from scan, keep `<!-- to review -->`. **Validated examples** empty.
  - Glossary (all): `${CLAUDE_PLUGIN_ROOT}/templates/glossary.md` → `{conventions}/glossary.md`. **Concepts**: one column per UI language, source first; no UI → `en`. No UI → drop **Screens**, **Parts**, **Flows**. Scan rows written (**voice → Learning**). Nothing found → tables empty.
  - Project rules (all): `${CLAUDE_PLUGIN_ROOT}/templates/project.md` → `{conventions}/project.md`.
  - PR: `${CLAUDE_PLUGIN_ROOT}/templates/pr.md` → `{conventions}/pr.md`, unless `.github/pull_request_template.md` exists. Not in `review.modules`.
  - `review.modules` = exactly what was copied, `wording.md`, `glossary.md`, `project.md` included.
- **Lint** (`tool` ≠ `none`) → **lint → Setup**, after modules: `public_doc` is set.
- **Archtest** (`tool` ≠ `none`) → **archtest → Setup**, after modules.
- **Shots** (`replay: on`) → **shots-ios → Setup**.
- **Xcode** → `.xcodebuildmcp/config.yaml` at repo root, unless present: `schemaVersion: 1`, `incrementalBuildsEnabled: true`.
- Templates below = `${CLAUDE_PLUGIN_ROOT}/templates/`. `files` → `{backlog}` from `BACKLOG.md`, empty `{tasks}/`.
- `{wiki}/index.md` from `wiki-index.md`, glossary link relative to `{wiki}`; empty `{reports}/`.
- `{reports}` inside the repo → add it to `.gitignore`. Never committed.

## GitHub scaffold

Team-visible. One **Plan** (auth, project, status, size, variables, merge workflow, config, import). Helper → **store-github → Helper**.

1. **Auth** — needs `project` scope. Missing → user runs `! gh auth refresh -h github.com -s project`, re-check.
2. **Provision** — always `--tasks-path {tasks} --branch-prefix <prefix>`. Adds `Size`, type labels (**tasks → Types**), links repo, sets `WA_*` variables.
   - Repo has `enhancement` → offer `--type improvement=enhancement`, recommend yes.
   - New → `provision --title "<repo>"`, repo owner's. Columns = eight states in order (`In Progress` dropped).
   - Adopt → `--project <n>` (+ `--owner` if not repo owner). Columns kept, missing states added; `--state todo="Ready"` maps a team name.
   - `status_options_extra` → name, ask; recommend dropping GitHub defaults, keeping team ones. Yes → `--prune-status`. Cards on them → user moves them.
   - One board per repo. Never repurpose a team board unasked.
3. **Merge workflow** — no API: user opens `<project_url>/workflows`, turns on **Pull request merged** → Done. Recommend yes: a web merge shows Done before anyone's next session.
   - Say: cards follow pushes from Claude sessions (**store-github → Reconcile**), no GitHub Actions, no secret.
4. **Config**: `tasks.backend: github`, `tasks.project: <owner>/<number>`, `branch.per_task: true`.
5. `.md` tasks exist → **Import to GitHub**, same **Plan**.
6. **Offer smoke test** (recommend yes): `create` → `claim <n> grilling` → `release <n> grilling --reset-to draft` → `cancel <n> --reason "smoke test"`.

## Plane scaffold

Team-visible. One **Plan** (token, project, states, estimate, labels, variables, config). Helper → **store-plane → Helper**.

1. **Token** — env `WA_PLANE_TOKEN` set? Missing → user creates a key (Plane → Profile settings → Personal access tokens), adds `export WA_PLANE_TOKEN=…` to the shell profile, restarts Claude. Re-check.
2. **Provision** — ask the project URL (`https://<host>/<workspace>/projects/<id>/…`). `provision --url <url> --tasks-path {tasks} --branch-prefix <prefix>`. Creates the eight states (Draft default), estimate `quickwin` / `medium` / `large`, type labels; sets `WA_*` variables.
   - `--state todo="Ready"` maps a team state, `--type improvement=enhancement` a label.
   - `states_extra` → name, ask; recommend dropping Plane defaults (Backlog, In Progress…). Yes → `--prune-states`. Items on them → user moves them.
   - Unreachable, API error → retry, then **Question** with the fix.
3. **Config**: `tasks.backend: plane`, `tasks.project: <url>`, `branch.per_task: true`.
4. `.md` tasks exist → no import: say open tasks are recreated with `/wa-draft`.
5. **Smoke test** — as **GitHub scaffold** 6.

## Re-run

1. **Detect** (**First setup** 1).
2. **Ask** **Questions**: current value = default. Detected differs → `Alt:` line.
3. **Apply** what changed, each effect behind its **Plan**:
   - Config key by key, never re-copy the template. Rest byte-for-byte.
   - Path changed → move files: list, `git mv` (or move); dirty tree → say so first. Target not empty → stop: merge, other path, abort. Fix links (backlog → tasks relative to its folder, `[[page]]`, `wiki:`). Wiki left `.whackagent/` → recommend `compress_wiki: false`.
   - `files` → `github` → **GitHub scaffold** + **Import to GitHub**. → `plane` → **Plane scaffold** (4).
   - Module newly picked (Apple, wording, architecture swap) → copy per **Scaffold**. Lint / archtest / replay turned on → its **Setup**. Never overwrite one present.
   - Folder deleted (key unchanged) → recreate empty, mention.
   - No wiki seeding, no compression.
4. **Report**: keys before → after, files moved, modules added. Nothing changed → say so.

## Import to GitHub

`files` → `github`. Legacy tasks (**store-files → Legacy**) → `/wa-update` first, then on. **Plan** rows: milestones, issues, branches, drafts, archive, removed.

1. Open tasks only (`draft`…`to-close`); `done` / `canceled` stay as archive.
2. Backlog order: `create --title --summary --size [--type] [--sprint]` (drafts `--note`), `move <n> --bottom`. Then `blocked_by:` → `depend`.
3. Grilled (`todo` and later): `develop`. Old local `wa/<slug>` → rebase commits onto it, delete locally (pushed: remote stays, say so). File → `{tasks}/<n>-<slug>.md`, add `issue:`, drop `title`, `summary`, `size`, `sprint`, `blocked_by`. Commit, push.
4. Remove imported files + `{backlog}` from base **after** all exist. Failure → remove nothing, fix, retry, then **Question**.

## Never

- Never overwrite a user-edited value, module, or file.
- Never continue `github` without `project` scope.
- Never ask for or paste the token in chat.
- Never migrate `github` / `plane` → `files`, or between them: unsupported, recommend staying.
- Never continue `plane` without `WA_PLANE_TOKEN`.

## Next

- Repo near-empty → `/wa-pitch <pitch>`.
- First setup → `/wa-board`, or `/wa-task <idea>`.
- Re-run → `/wa-board`, above all after a path move.
