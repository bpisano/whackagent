---
# whackagent config — written by /wa-setup, edit freely.
whackagent_version: "1.1.0"    # plugin version this project is on. Written by /wa-setup and /wa-update,
                               # never by hand. Differs from installed → TUI offers the update.
discussion_language: fr        # language Claude talk to you in
code_language: en              # identifiers, comments, logs, commits
ui_strings_language: en        # user-facing strings
pr_language: en                # PR titles + bodies. Empty → discussion_language
pr_title_prefix: false         # true → PR title start with commit prefix (`fix: …`): squash
                               # merges keep conventional commits on main. Not asked at setup.
pr_screenshots:                # changed-screen shots in PR, at /wa-close.
                               # Ignore verify.mode: taken even under autopilot / off.
  mode: off                    # auto — UI changed → new screens shot, changed screens before/after · off
  replay: on                   # iOS: on — one XCUITest per task in <App>Screenshots, replayed before/after
                               # (need target, wa-setup) · off — agent drive app tap by tap
primary_language: generic      # swift | typescript | generic | ...
project_kind: cli              # app | package | cli | server  (pick architecture module)

paths:                         # WHERE whackagent keep each file kind. Skills refer as
                               # {backlog} {tasks} {wiki} {reports} {conventions} — never literal path.
                               # Relative → from repo root; absolute allowed (e.g. wiki in sibling repo).
                               # Team share → point at committed, browsable folder —
                               # `docs/wiki` read on GitHub, `.whackagent/wiki` no.
                               # Missing key → default below, old config still work.
  backlog: .whackagent/BACKLOG.md
  tasks: .whackagent/tasks
  wiki: .whackagent/wiki
  reports: .whackagent/reports          # run reports — usually local, gitignore-able
  conventions: .whackagent/conventions  # convention modules copied here by /wa-setup
                               # `.whackagent/config.md` itself NOT configurable: carry these
                               # paths, must sit at known spot.
                               # Move path after setup → move files too; nothing back-fill.

tasks:                         # WHERE tasks live. See wa-board → Task store.
  backend: github              # files  — one .md per task in {tasks}, order in {backlog}. Default.
                               # github — one issue per task on GitHub Project board. Task file
                               #   {tasks}/<n>-<slug>.md live on task branch (truth); issue hold
                               #   title, summary, size, sprint, blockers. Plugin move cards from
                               #   pushes + merges, no GitHub Actions. Locks stop two people
                               #   grilling or coding one task. Every round commit + push; one
                               #   draft PR per task. {backlog} unused. Need `gh` with `project`
                               #   scope. See wa-board → Task store.
                               # plane  — same flow, one work item per task on Plane project (cloud
                               #   or self-hosted). Code, branches, PRs stay on GitHub. Need env
                               #   WA_PLANE_TOKEN (Plane API key).
  project: bpisano/11                # github: <owner>/<number> of board · plane: project URL. Set by /wa-setup.
                               #   One board per repo, owned by whackagent.

review:
  inline_micro_fixes: true     # /wa-feedback may apply MICRO-fix itself instead of spawn
                               # implementer (~50k tokens context for one-liner). Bounded: ≤2 files,
                               # ≤~20 lines, no new file/type/folder, no layer or public-API change.
                               # Bigger, or doubt → wa-implementer.
                               # false → every change via implementer, any size.
  autofix: true                # wa-code verify phase re-dispatch implementer until clean
  public_doc: true             # require doc on public API — flip false per company
  modules: [generic.md, glossary.md, custom.md]
                               # what single wa-verifier load before judging. Setup drop
                               # swiftui.md if no SwiftUI, swap architecture-app.md for
                               # architecture-package.md. Paths relative to {conventions}.
                               # Setup add apple.md when it exported Xcode's SwiftUI
                               # guidance into {conventions}/apple/ (Xcode 27+) — index only,
                               # agents open one reference per topic touched.
                               # Setup add glossary.md (every project: one word per product
                               # concept, used in UI, tasks, reports, Claude speech) and,
                               # for UI project, wording.md + {conventions}/wording/ (UI copy
                               # rules, project voice set at setup).
                               # ONE verifier, not one per lens: isolated agent cost ~50k tokens
                               # context before reading a line, every lens judge same diff
                               # against same rulebook — splitting pay twice, leave duplicate
                               # findings. Sweep style, elegance, structure, correctness in one
                               # pass, report which ran.

build:                         # how THIS project build — project win over plugin default
  command: "scripts/lint-skills && cargo clippy --release --all-targets --manifest-path tui/Cargo.toml -- -D warnings && cargo build --release --manifest-path tui/Cargo.toml"  # e.g. "ign app", "make build", "./scripts/build.sh". Empty → XcodeBuildMCP
                               # for Apple targets, `swift build` for SwiftPM, project runner otherwise.
  test_command: "cargo test --manifest-path tui/Cargo.toml"             # e.g. "make test". Empty → language default (`swift test`, …).

lint:                          # strict linter in build: violation = build error
  tool: clippy                 # swiftlint | eslint | ruff | golangci-lint | clippy | detekt | none
                               # set by /wa-setup. Rules: project linter config (from plugin
                               # templates, yours to edit). Agents never disable rule.
  fix_command: "cargo clippy --fix --allow-dirty --allow-staged --manifest-path tui/Cargo.toml"  # autofix before build, e.g. "make lint-fix". Empty → tool default.

archtest:                      # architecture rules as unit tests: violation = red test
  tool: none                   # harmonize | none. Set by /wa-setup. Rules: Architecture/ package
                               # (from plugin templates, yours to edit). Agents never touch it.
  command: ""                  # e.g. "make archtest". Empty → swift test --package-path Architecture

verify:                        # runtime check — implementer drive app it just built
  mode: off                    # WHO exercise app after green build:
                               #   autopilot — agent drive it in /wa-autopilot only (nobody there
                               #     to test); attended /wa-code + /wa-feedback stop at build + tests,
                               #     YOU validate by testing app. Default for app targets.
                               #   always — agent drive it every run, attended or not.
                               #   off — agent never drive it; build + tests whole proof.
                               # Under `autopilot` + `off` implementer may STILL launch app when
                               # can't write feature without seeing it run (reproduce bug, judge
                               # layout, follow nav flow). That implementation, not proof: drive
                               # minimum needed, say so in NOTES.

surfaces: []                   # each UI of the repo: runtime check + PR screenshots. Set by /wa-setup.
                               # Empty → no runtime check, no screenshot. One entry each:
                               #   - name: app          shown above its shots when several
                               #     kind: ios          ios | android | web | terminal | macos | other
                               #     root: App          folder; changed file → deepest root holding it
                               #     run: ""            how to launch it ("npm run dev", scheme). Empty →
                               #                        driver default
                               #     target: simulator  ios / android: simulator | emulator | device
                               #     shot: ""           kind other: command, gets the state, writes the PNG
                               #     width: 250         px in PR body, height auto. Default ios / android
                               #                        250, else 600

commit:
  auto_commit_after_validation: false   # may Claude commit once YOU validate feature?
  steps: on                    # on — /wa-close rewrite task history as build steps, one commit
                               # per Changes line, each build alone (force push own branch) · off
                               # — round commits kept. Not asked at setup.
                               # (name kept for old configs: gate commit /wa-close make)
                               # github backend: ignored — every round commit + push (board need it)
                               # no author here, ever: each commit read git config user.name/email
                               # of running machine. Never "Claude", never Co-Authored-By.

branch:
  per_task: true               # /wa-code work on own branch per task, not current
                               # github backend: always true — task file live on task branch
  prefix: "wa/"                # branch name: <prefix><key> → wa/add-apple-login (github: wa/42-add-apple-login)
  base: current                # fork point: current | main | <branch name>
  sprint_prefix: "sprint/"     # task with `sprint:` branch off SPRINT branch, not base:
                               #   sprint/login-refacto   ← kebab of sprint "Login refacto",
                               #                            created from base: on first task
                               #   wa/add-apple-login     ← forked from it, merged back by /wa-close
                               #   (github backend: wa/42-add-apple-login)
                               # So sprint task 3 see task 1 work — same screen, no blind conflict.
                               # Created by first who need it: /wa-code step 0 or /wa-autopilot
                               # wave setup. Empty string → sprint no branch, tasks use base:.
                               #   sprint/login-refacto-test ← LOCAL test branch: sprint + every
                               #                            delivered task, rebuilt + checked out after
                               #                            each delivery and at /wa-autopilot end.
                               #                            Launch project there, test whole sprint.
                               #                            Never pushed, never landed.
  checkout_next: true          # after /wa-close commit, hop to next task branch
                               # (only when per_task AND commit.auto_commit_after_validation)

close:                         # WHERE work land when /wa-close finish task. Sprint task
                               # always merge into sprint branch first — this block say what
                               # happen to branch with nowhere left to go (standalone task,
                               # or sprint branch once last task close).
  strategy: nothing            # nothing — /wa-close stop after commit, branch untouched.
                               #   YOU open PR. Safest, default.
                               # pr     — push branch + open PR onto target: (`gh pr create`).
                               #   No confirmation: /wa-close say branch → target + PR title, then do it.
                               # merge  — merge branch into target: locally, no push.
                               # github backend: ignored — task already has draft PR;
                               #   /wa-close rebase, push, mark ready. YOU merge.
  target: main                 # where pr/merge land. Ignored by `nothing`.
  delete_branch: auto          # auto   — delete only once code live elsewhere (merged into sprint
                               #   branch or target). `pr` + `nothing` keep it:
                               #   PR need branch, so do you.
                               # always — delete after close regardless. Ask first when
                               #   branch unmerged — throw work away.
                               # never  — /wa-close never delete branch.
                               # Slug worktree (autopilot leftover) removed with it.

autopilot:
  on_blocker: skip-and-log     # never invent; freeze task, move on
                               # autopilot ALWAYS branch per task, whatever branch.per_task say

yagni: strict
compress_wiki: true            # caveman-compress config + wiki pages, save re-read tokens
                               # (at /wa-setup + after every wiki update at /wa-close; .original backups removed)
---

# Project config

Free-form project notes every skill keep in mind.
Edit frontmatter above to change behavior.

## Core rule — stop and ask

Outside autopilot, anything unclear, ambiguous, or blocked beyond task spec: **stop and ask**. Never guess scope.

**Every question come with recommended answer** — always, no exception. One line pick, one line why, plus alternative if real one exist. No basis? Recommend most reversible option, say it guess. Bare question without proposal never OK: answer must be confirm-or-correct, not homework.

Inside autopilot: never ask (nobody watching) — freeze task, log open question, move to next.