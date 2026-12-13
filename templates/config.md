---
# whackagent config — written by /wa-setup, edit freely.
whackagent_version: ""         # plugin version this project is on. Written by /wa-setup and /wa-update,
                               # never by hand. Differs from installed → TUI offers the update.
discussion_language: fr        # language Claude talk to you in
code_language: en              # identifiers, comments, log messages, commits
ui_strings_language: en        # user-facing strings
pr_language: ""                # PR titles + bodies. Empty → discussion_language
pr_title_prefix: false         # true → PR title starts with the commit prefix (`fix: …`): squash
                               # merges then keep conventional commits on main. Not asked at setup.
pr_screenshots:                # screenshots of changed screens, components, behaviors in PR, at /wa-close.
                               # Ignore verify.mode: taken even under autopilot / off.
                               # Width set per surface (surfaces:).
  mode: auto                   # auto — UI changed → new screen shots, changed screen before/after · off
  replay: on                   # iOS: on — one XCUITest per task in <App>Screenshots, replayed before/after
                               # (needs the target, wa-setup) · off — agent drives the app tap by tap
primary_language: swift        # swift | typescript | generic | ...
project_kind: app              # app | package | cli | server  (pick architecture module)

paths:                         # WHERE whackagent keep each kind of file. Skills refer as
                               # {backlog} {tasks} {wiki} {reports} {conventions} — never literal path.
                               # Relative path resolve from repo root; absolute allowed
                               # (wiki in sibling repo, say).
                               # Point at committed, human-browsable folder when team share them —
                               # `docs/wiki` read on GitHub, `.whackagent/wiki` no.
                               # Missing key → default below, so old config still work.
  backlog: .whackagent/BACKLOG.md
  tasks: .whackagent/tasks
  wiki: .whackagent/wiki
  reports: .whackagent/reports          # run reports — usually local, gitignore-able
  conventions: .whackagent/conventions  # convention modules copied here by /wa-setup
                               # `.whackagent/config.md` itself NOT configurable: it carry these
                               # paths, so must sit at known spot.
                               # Move path after setup → move files too; nothing back-fill.

tasks:                         # WHERE tasks live. See wa-board → Task store.
  backend: files               # files  — one .md per task in {tasks}, order in {backlog}. Default.
                               # github — one issue per task on a GitHub Project board. Task file
                               #   {tasks}/<n>-<slug>.md lives on the task branch (truth); the issue
                               #   holds title, summary, size, sprint, blockers. The plugin moves
                               #   cards from pushes and merges, no GitHub Actions. Locks stop two
                               #   people grilling or coding one task. Every round commits + pushes;
                               #   one draft PR per task. {backlog} unused. Needs `gh` with `project`
                               #   scope. See wa-board → Task store.
                               # plane  — same flow, one work item per task on a Plane project (cloud
                               #   or self-hosted). Code, branches, PRs stay on GitHub. Needs env
                               #   WA_PLANE_TOKEN (Plane API key).
  project: ""                  # github: <owner>/<number> of the board · plane: project URL. Set by /wa-setup.
                               #   One board per repo, owned by whackagent.

review:                        # one wa-verifier pass, at /wa-close, over whole diff. /wa-close
                               # refuse task the verifier never saw.
  inline_micro_fixes: true     # /wa-feedback may apply MICRO-fix itself instead of spawn
                               # implementer (~50k tokens context for one-liner). Bounded: ≤2 files,
                               # ≤~20 lines, no new file/type/folder, no layer or public-API change.
                               # Bigger, or any doubt → wa-implementer.
                               # false → every change go through implementer, whatever size.
  autofix: true                # /wa-close review re-dispatch implementer until clean
  public_doc: true             # require doc on public API — flip false per company
  modules: [style.md, elegance.md, swiftui.md, testing.md, architecture-global.md, architecture-app.md]
                               # what single wa-verifier load before judging. Setup drop
                               # swiftui.md if no SwiftUI, and swap architecture-app.md for
                               # architecture-package.md. Paths relative to {conventions}.
                               # Setup add apple.md when it exported Xcode's own SwiftUI
                               # guidance into {conventions}/apple/ (Xcode 27+) — index only,
                               # agents open one reference per topic they touch.
                               # Setup add glossary.md (every project: one word per product
                               # concept, used in UI, tasks, reports and what Claude say) and,
                               # for UI project, wording.md + {conventions}/wording/ (UI copy
                               # rules, project voice set at setup).
                               # Setup add project.md too (every project: your own rules, win
                               # over base modules; /wa-update never rewrite it).
                               # ONE verifier, not one per lens: isolated agent cost ~50k tokens
                               # context before reading a line, and every lens judge same diff
                               # against same rulebook — splitting pay twice, leave duplicate
                               # findings to dedupe. It sweep style, elegance, structure and
                               # correctness in one pass and report which ran.

build:                         # how THIS project build — project win over plugin default
  command: ""                  # e.g. "ign app", "make build", "./scripts/build.sh". Empty → XcodeBuildMCP
                               # for Apple targets, `swift build` for SwiftPM, project runner otherwise.
  test_command: ""             # e.g. "make test". Empty → language default (`swift test`, …).

lint:                          # strict linter wired into the build: violation = build error
  tool: none                   # swiftlint | eslint | ruff | golangci-lint | clippy | detekt | none
                               # set by /wa-setup. Rules: project's linter config (from the
                               # plugin templates, yours to edit). Agents never disable a rule.
  fix_command: ""              # autofix before build, e.g. "make lint-fix". Empty → tool default.

archtest:                      # architecture rules as unit tests: violation = build error
  tool: none                   # harmonize | none. Set by /wa-setup. Rules: Architecture/ package
                               # (from the plugin templates, yours to edit). Agents never touch it.
  command: ""                  # e.g. "make archtest". Empty → swift test --package-path Architecture
                               # (review, build.command prefix; the Xcode phase always runs the package)

verify:                        # runtime check — implementer drive app it just built
  mode: autopilot              # WHO exercise app after green build:
                               #   autopilot — agent drive it in /wa-autopilot only (nobody there
                               #     to test); attended /wa-code + /wa-feedback stop at build + tests and
                               #     YOU validate by testing app yourself. Default for app targets.
                               #   always — agent drive it every run, attended or not.
                               #   off — agent never drive it; build + tests whole proof.
                               # Under `autopilot` and `off` implementer may STILL launch app when
                               # it can't write feature without seeing it run (reproduce bug, judge
                               # layout, follow nav flow). That implementation, not proof: it drive
                               # minimum it need and say so in NOTES.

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
  steps: on                    # on — /wa-close rewrites the task history as build steps, one commit
                               # per Changes line, each building alone (force push own branch) · off
                               # — round commits kept. Not asked at setup.
                               # (name kept for old configs: it gate the commit /wa-close make)
                               # PR flow (github / plane backend, or files with a GitHub origin,
                               #   no key to turn it off): ignored — every round commit + push
                               # no author here, ever: each commit reads git config user.name/email
                               # of the machine running it. Never "Claude", never Co-Authored-By.

branch:
  per_task: false              # /wa-code work on own branch per task instead of current one
                               # PR flow: always true
  prefix: "wa/"                # branch name: <prefix><key> → wa/add-apple-login (github: wa/42-add-apple-login)
  base: current                # fork point: current | main | <branch name>
  sprint_prefix: "sprint/"     # task carrying `sprint:` branch off SPRINT branch, not base:
                               #   sprint/login-refacto   ← kebab of sprint "Login refacto",
                               #                            created from base: on first task
                               #   wa/add-apple-login     ← forked from it, merged back by /wa-close
                               #   (github backend: wa/42-add-apple-login)
                               # So task 3 of sprint see task 1 work — same screen, no blind conflict.
                               # Created by whoever need it first: /wa-code step 0 or /wa-autopilot
                               # wave setup. Empty string → sprint get no branch, tasks use base:.
                               #   sprint/login-refacto-test ← LOCAL test branch: sprint + every
                               #                            delivered task, rebuilt and checked out after
                               #                            each delivery and at end of /wa-autopilot.
                               #                            Launch project there, test whole sprint.
                               #                            Never pushed, never landed.
  checkout_next: true          # after /wa-close commit, hop onto next task branch
                               # (only when per_task AND commit.auto_commit_after_validation)

close:                         # WHERE work land when /wa-close finish a task. Task in a sprint
                               # always merge into its sprint branch first — this block say what
                               # happen to branch that has nowhere left to go (standalone task,
                               # or sprint branch itself once its last task close).
  strategy: nothing            # nothing — /wa-close stop after commit, branch left alone.
                               #   YOU open the PR. Safest, and default.
                               # pr     — push branch + open PR onto target: (`gh pr create`).
                               #   No confirmation: /wa-close say branch → target + PR title, then do it.
                               # merge  — merge branch into target: locally, no push.
                               # PR flow: ignored — task already has its draft PR;
                               #   /wa-close rebase, push, mark it ready. YOU merge.
  target: main                 # where pr/merge land. Ignored by `nothing`.
  delete_branch: auto          # auto   — delete only once code live elsewhere (merged into sprint
                               #   branch, or merged into target). `pr` and `nothing` keep it:
                               #   PR need its branch, and so do you.
                               # always — delete after close whatever happen. Ask first when
                               #   branch unmerged — that throw work away.
                               # never  — /wa-close never delete a branch.
                               # Worktree for the slug (autopilot leftover) removed with it.

autopilot:
  on_blocker: skip-and-log     # never invent; freeze task, move on
                               # autopilot ALWAYS branch per task, whatever branch.per_task say

worktree:                      # worktrees the plugin builds in: /wa-autopilot, /wa-update, base of
                               # before/after screenshots, commit split at /wa-close
  share: []                    # gitignored build outputs, relative to repo root, e.g. [cli/.run/maplibre].
                               # Cloned from the main checkout after each worktree add (APFS clone:
                               # instant, no extra disk until a file changes): no rebuild from scratch.
                               # Missing in main checkout → skipped; already in worktree → kept.
                               # /wa-setup and /wa-update propose ignored folders over 100 MB.

models:                        # /wa-autopilot, /wa-feedback, /wa-close: model per role of scripts/wa-run.
                               # Empty → default in comment. sonnet | opus | haiku | full model id.
  planner: ""                  # opus   — splits a task into detailed bricks before coding
  coder: ""                    # sonnet — codes the bricks. Empty → implementer: below
  implementer: ""              # sonnet — autofix rounds at /wa-close
  verifier: ""                 # opus   — the review
  triage: ""                   # sonnet — sorts /wa-feedback notes
  wiki: ""                     # sonnet — wiki pages at /wa-close
  commit-split: ""             # sonnet — build steps at /wa-close (commit.steps: on)
  pr-writer: ""                # sonnet — PR title + body
  effort: ""                   # --effort of every role: low | medium | high | xhigh. Empty → medium
  effort_planner: ""           # one per role, wins over effort:. Empty → effort:
  effort_coder: ""
  effort_implementer: ""
  effort_verifier: ""
  effort_triage: ""
  effort_wiki: ""
  effort_commit-split: ""
  effort_pr-writer: ""
                               # env WA_RUN_MODELS="planner=sonnet,…" / WA_RUN_EFFORT win over both.

runner:                        # scripts/wa-run
  dispatch: process            # process — wa-run calls each model itself (claude -p) · session — your Claude session runs each agent (subagents you see live), wa-run keeps every state
                               # env WA_RUN_DISPATCH wins.

steps:                         # rules wa-run decides by, no model
  split_min_files: 2           # /wa-close skips the commit split: code files ≤ this (tests,
  split_min_lines: 150         #   .whackagent/ aside), or lines ≤ this, or one Changes line
  feedback_plan_files: 2       # /wa-feedback: triaged files ≤ this → coder direct, else planner first

yagni: strict
compress_wiki: true            # caveman-compress config + wiki pages to save re-read tokens
                               # (at /wa-setup and after every /wa-wiki update; .original backups removed).
                               # /wa-close: wiki pages written compressed, voice-check --ai green
---

# Project config

Free-form notes about this project every skill should keep in mind.
Edit frontmatter above to change behavior.

## Core rule — stop and ask

Outside autopilot, moment anything unclear, ambiguous, or blocked beyond what task spec cover: **stop and ask**. Never guess on scope.

**Every question come with recommended answer** — always, no exception. One line for pick, one line for why, plus alternative when real one exist. No basis to choose? Recommend most reversible option and say it guess. Bare question with no proposal never acceptable: answering must be confirm-or-correct, not homework.

Inside autopilot: never ask (nobody watching) — freeze task with open question logged, move to next one.