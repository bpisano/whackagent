# whackagent

A Claude Code plugin for your development flow: tasks, code, review, wiki.

## Installation

```bash
/plugin marketplace add bpisano/whackagent
/plugin install whackagent@whackagent
```

## Quick start

```bash
/wa-setup
```

Answer a few questions.

Starting from scratch? Pitch the project:

```bash
/wa-pitch A habit tracker for iPhone, one tap a day, streaks, no account
```

`/wa-pitch` asks questions until the scope is clear, shows an HTML preview of the screens (UI projects), then fills the backlog with sprints and draft tasks. The pitch is kept in the wiki.

Or describe a single task:

```bash
/wa-task Add the Sign in with Apple button on the login screen
```

`/wa-task` reads your code and asks questions (grill-me) until the task is clear. Then code it:

```bash
/wa-code 1
```

Test the app. Send notes with `/wa-feedback`, or close the task:

```bash
/wa-close
```

`/wa-close` reviews the code, updates the wiki, commits, and lands the branch. No question asked: it only stops on open findings or a conflict, and only reports what needs you.

Each command ends with the next one to run.

## Commands

| Command | What it does |
| --- | --- |
| `/wa-setup` | Configures the project. Run again to change settings. |
| `/wa-update` | After a plugin update: opens a task on its own branch that migrates old formats, syncs config, conventions and board, and stamps the version in the config. Ends on a PR. The TUI offers it when a project is behind. |
| `/wa-board [sprint\|type]` | Shows the backlog and the next step. |
| `/wa-pitch <pitch>` | Starts a project: grills the pitch, previews the UI, creates sprints and tasks. |
| `/wa-draft <idea>` | Notes an idea as a task, without questions. |
| `/wa-task <idea\|task>` | Clarifies a task with you, then reorders the backlog. |
| `/wa-task` | Reorders the backlog. |
| `/wa-code <task>` | Plans, codes, tests and reports on a task. |
| `/wa-feedback [task] <notes>` | Applies your notes on what was built. |
| `/wa-close [tasks\|sprint]` | Reviews if needed, updates the wiki, commits, lands each branch, blocker first. |
| `/wa-autopilot [tasks\|sprint]` | Codes several tasks unattended, in parallel when possible. |
| `/wa-review [scope] [--fix]` | Reviews any code, outside a task. |
| `/wa-proto [idea\|task]` | Prototypes a UI idea as a Claude artifact: free design, light/dark, controls to vary it. No argument: what you're talking about. |
| `/wa-wiki [question]` | Answers from the wiki. No argument: syncs it. |

A task is its backlog number (`/wa-code 3`) or its issue number with GitHub (`/wa-code 42`). Lists and ranges work: `2,4,5`, `2-5`.

## Task lifecycle

| State | Next |
| --- | --- |
| `draft` — idea | `/wa-task` |
| `grilling` — being clarified | wait, or resume with `/wa-task` |
| `todo` — ready to code | `/wa-code` |
| `coding` — agent at work | — |
| `to-test` — your turn to test | `/wa-feedback` or `/wa-close` |
| `to-close` — reviewed, retest | `/wa-close` |
| `done` / `canceled` | — |

`/wa-close` on a `to-test` task runs the review first. Review findings left open → the task goes back to `to-test`, the tasks stacked on it wait. Stacked tasks never wait for a merge: each is rebased on the one below, every PR is ready, you merge them bottom-up. You're asked to retest only when an autofix changed something the app user sees.

## Where tasks live

Asked at `/wa-setup` (`tasks.backend`).

### `files` (default)

One `.md` per task in `.whackagent/tasks/`, ordered in `BACKLOG.md`. Nothing to set up.

### `github`

The task file stays the source of truth. A GitHub Project shows it to the team.

- **One issue per task.** The issue holds the title, summary, size, type (label), sprint (milestone) and blockers.
- **The spec lives on the task branch.** `/wa-task 42` creates `wa/42-add-apple-login` and commits `.whackagent/tasks/42-add-apple-login.md` there.
- **The board follows the files.** After each push or merge from Claude, the plugin reads the task file and moves the card; each session start catches up on the rest (merges on the web, pushes from a terminal). A merged PR moves it to Done and closes the issue. No GitHub Action: no Actions minutes, no secret. Turn on the Project's built-in *Pull request merged* workflow and web merges show Done right away.
- **One person per task.** Grilling and coding take a lock. Someone else trying gets `🔒 #42 grilling — alice@mbp since 2h`. A review locks the task too, but the card stays in To test.
- **You're assigned.** Coding a task assigns you on its issue, every PR whackagent opens too. You stay until merge. Abandoned before any push, or released with `/wa-task release`, the issue is unassigned.
- **One draft PR per task.** Every round pushes to it and rewrites its body. `/wa-close` marks it ready. You merge.
- **Same PR shape every time**: one sentence, `Changes` (`Add …`, `Change …`, `Fix …`, `Remove …`, `Improve …`), each non-trivial line folding open on its `How it works`, sized by what the diff shows, not a guess (`pr-check` reads the diff against the freshest base, local or `origin`, generated files skipped: a new type adds its overview, a changed signature its callers, branches or states a diagram of steps (never a graph of types, pr-check refuses one), async or failure paths their own part, five files or more titled parts; every new type must be named or the PR isn't published; three new types or more across lines get a PR-level overview: one real scenario, trigger → numbered steps → visible result; UI: the component alone before / after, its variants and how to call it; code folds marked 🧩 with what they show, vertical diagrams, a read path linked to the PR diff), `Screenshots` (UI only), `To test` (each group of checks starts with the path from the first screen after launch, `Inbox → a mail`, no label before it: pr-check refuses a UI PR without it; each check is an action and what the screen shows), optional `Notes`, `Vocabulary` (folded list numbering the technical words a newcomer may not know: "borrow : call that …", then where it lives or why it exists), `Closes #n` last. A hook reruns `pr-check` on the exact body file at every `gh pr create` / `gh pr edit` and blocks the call while it's red, so no body is published unchecked; a rule that doesn't fit is asked about, never skipped. Template in `conventions/pr.md`, yours to edit; the repo's `.github/pull_request_template.md` wins if present. Language: `pr_language`, headings included. Never signed by Claude.
- **Commits read like a build manual.** At `/wa-close` the task history is rewritten once, code frozen: one commit per build step (generated files, then moves and renames alone, then behavior bottom up, wiki and task file last), each building alone, final tree identical to the reviewed one or the old history stays. `Changes` then lists the steps in build order, each line = one commit, its fold linked to that commit's diff. A sprint PR folds once more: task → its steps → each step's detail. Done by the `wa-commit-split` agent; `commit.steps: off` keeps round commits.

Setup needs `gh` with the `project` scope. `/wa-setup` walks you through it.

### `plane`

Same flow as `github`, with the board on a [Plane](https://plane.so) project (cloud or self-hosted). Code, branches, PRs and locks stay on GitHub.

- **One work item per task**, shown `APP-42`. `/wa-code 42` or `/wa-code APP-42`.
- **Same eight states**, created in the project (Draft is the default). Size is a Plane estimate, type a label, sprint a module, blockers native *blocked by* relations, priority the manual order.
- **The same sync** moves items on push and merge, and completes a module once all its items are done. Plane must be reachable from your machine.
- **You're assigned** on the work item when you code it; the PR links back to it instead of `Closes #n`.

Setup asks the project URL. Each dev exports their Plane API key as `WA_PLANE_TOKEN`. No import from `files` or `github`: recreate open tasks with `/wa-draft`.

## Dependencies

A task can be blocked by others. The board shows `⛔ #12`, `/wa-code` warns before starting. `/wa-autopilot` runs independent tasks in parallel and stacks a blocked task on its blocker's branch, without asking. Close the blocker first. With GitHub or Plane, they're native *blocked by* links.

## Types

Every task has one type, set from its title and confirmed by the grill:

| type | when | title |
|---|---|---|
| `feature` | didn't exist | `Add Apple login` |
| `improvement` | works, made better | `Speed up Inbox scroll` |
| `bug` | should work, doesn't | `Fix crash on map zoom` |
| `refactor` | nothing changes for the user | `Split AuthStore` |

With GitHub it's a label on the issue and its PR. Commits take the matching prefix (`feat:`, `fix:`, `refactor:`). `/wa-board bug` shows only bugs.

## Sprints

A sprint groups the tasks of one bigger piece of work:

```yaml
sprint: Login refacto
```

No sprint file, no create command. A sprint exists as soon as a task names it (a milestone with GitHub).

- `/wa-board login-refacto` shows only that sprint, with its progress: `🏁 Login refacto — 2/5`.
- Tasks branch off `sprint/login-refacto` and merge back into it. Task 3 starts from tasks 1 and 2.
- After each delivery, and at the end of `/wa-autopilot`, you land on `sprint/login-refacto-test`: the sprint plus every task waiting for your test. Run the project there to test them all. It's local and rebuilt each time, nothing changes on GitHub.

Outside a sprint, `/wa-code` leaves you on the task branch. `/wa-autopilot` always ends on one branch holding every feature of the run (`wa/autopilot-2026-10-15-test` when they span several sprints or none).
- When the last task closes, `/wa-close` offers to ship the sprint branch.

## Settings worth knowing

In `.whackagent/config.md`:

- **`surfaces`** — each UI of the repo (`app` iOS, `web`, `tui`…): kind, root folder, how to run it. `/wa-setup` detects them (Xcode, Gradle, web dev script, ratatui / bubbletea / ink) and asks you to confirm. A changed file belongs to the surface whose root holds it; runtime checks and screenshots follow it.
- **`verify.mode`** — who tests the running app. `autopilot` (default): the agent, only in `/wa-autopilot`. `always`, `off`.
- **`branch.per_task`** — one branch per task (always on with GitHub).
- **`commit.steps`** — `on` (default): `/wa-close` rewrites the task history as build steps (force push on the task branch only). `off` keeps round commits.
- **`close.strategy`** (`files` only) — what `/wa-close` does with the branch: `nothing` (default), `pr`, `merge`.
- **`pr_screenshots`** (a surface and a PR) — `/wa-close` puts screenshots in the PR, grouped by surface when there are several: touched screens under Screenshots (a new screen as is, a changed one as before/after, the base built aside), and inside the Changes fold a cropped shot of a changed component or 2–3 shots of a changed behavior. The PR writer asks for them, a Sonnet agent takes them. `mode: auto` (default) or `off`. Width per surface, default 250 for iOS / Android, 600 otherwise. Each surface goes through the driver of its kind (`reference/shots-<kind>.md`); a kind without one is skipped with a warning, `other` runs the surface's `shot` command. Taken once, on the same device, uploaded with `gh pr edit --attach` (gh ≥ 2.102). A failed shot never blocks the PR. On iOS, `replay: on` (default): `/wa-setup` adds a `<App>Screenshots` UI test target with its own scheme, run by nothing else; per task the agent writes one XCUITest (kept in reports, copied into the git-ignored `Generated/` only during the run) and `xcodebuild` replays it on the base and the branch: fewer tokens, identical before/after paths. No target → the agent drives the simulator.
- **`lint.tool`** — strict linter on the build (`none` to turn off). `lint.fix_command` overrides the autofix.
- **`archtest.tool`** — architecture rules as unit tests (`none` to turn off). `archtest.command` overrides the run.
- **`paths`** — move the wiki, tasks or backlog, e.g. tasks to `docs/` so the team can read them. The wiki is written for the agent, not for people.

## Files

```
.whackagent/
  config.md          # settings
  conventions/       # your code rules, editable
  BACKLOG.md         # task order (files backend)
  tasks/<slug>.md    # one file per task
  wiki/              # project knowledge, [[wikilinks]] — pitch.md + its UI preview live here
  reports/           # one report per delivered task, git-ignored
```

## Conventions

One file per rule set, copied into your project and yours to edit. `/wa-setup` copies only what fits: Swift (style, elegance, architecture, SwiftUI, testing), TypeScript, or generic. The reviewer reads exactly those.

**Voice**: three readers, three styles. In the terminal, whackagent talks to you: very short, only what changes your next step, `tu` in French. What teammates read later (PRs, commits, tasks) is short, plain sentences, bullets, `→` only for action → result, no recap. A list of AI tics is banned (a thing with intent like "the field refuses", explaining the format, saying the obvious, text translated word for word from English, "désormais", "robust"…). PR sentences follow `reference/phrasing.md`, each rule with a ❌ and a ✅ from real PRs: real names only (code, Room, a glossary screen, never a coined one), `Lorsque l'utilisateur …` when the user acts, no overview title for a single scenario, code as the subject of a step and never a chain of calls, cases as `Si …, …`, glossary terms defined in Vocabulary since the glossary isn't in the repo. Titles keep their verb, even behind a repo prefix like `[iOS]`: the text is reread once before publishing, and `pr-check` refuses banned words in a PR body or commit. What the agent reads (skills, wiki, reports) stays telegraphic to save tokens. Your corrections become new examples.

**Wording** (UI projects): `/wa-setup` asks how your app talks (tone, tu/vous, audience) and copies the UI copy rules into `conventions/wording.md`. Every string the agent writes follows them: remove it, show it, shorten it, then tune it. Strings you rewrite become examples the agent copies. The reviewer checks them too. The same rules load by themselves when you write UI with Claude outside a task. No command.

**Glossary** (every project): `conventions/glossary.md` holds one word per thing, so you and Claude mean the same: **Concepts** (Inbox, Account, Sync, with their states), and for apps **Screens** (Login screen), **Parts** (Composer) and **Flows** (Login flow = Welcome → Login screen → 2FA). Each term has its code name, the words to avoid, and a one-line definition linked to the wiki. The same word is used in the UI, the code, tasks, PRs, the wiki and what Claude tells you. `/wa-setup` and `/wa-pitch` seed it, `/wa-task`, `/wa-feedback` and `/wa-wiki` propose new rows. Use another word twice and Claude offers to rename the term.

**Lint**: your conventions become build errors, so an agent can't forget them. `/wa-setup` wires a strict linter into the build: SwiftLint as an SPM build plugin (Package.swift or the Xcode project), ESLint `strictTypeChecked` for TypeScript, the standard strict linter for other languages (ruff, golangci-lint, clippy, detekt). Every rule is an error: types, `.init()`, member order, header, `Logger` not `print`, no Combine, no force unwrap (tests included: use `#require`), Swift Testing, previews, style accessors. Old code is autofixed, the rest frozen in a baseline with a task to clear it. The config is yours to edit; agents never disable a rule. Xcode asks once to trust the plugin; CLI builds pass `-skipPackagePluginValidation`.

**Architecture tests** (Swift): what a linter can't see, unit tests can. `/wa-setup` adds an `Architecture/` package of [Harmonize](https://github.com/perrystreetsoftware/Harmonize) tests, one file per subject, one test per rule: view models behind a protocol with a UI and a mock implementation, views generic over their view model and never holding a store, stores `@MainActor @Observable`, coordinators as views, no class inheritance, errors as enums, no global `Models/` folder, extensions in `Extensions/` (packages: no flat target, tests mirror sources). Each failure says why and how to fix, citing its convention. A violation fails the build: an Xcode build phase puts the error on the offending line, other projects run the tests before `build.command`. The reviewer still runs them every round, and agents never edit them; old code is frozen in a baseline that only shrinks, with a task to clear it. Runs on macOS in seconds: `swift test --package-path Architecture`.

With Xcode 27+, `/wa-setup` can also export Apple's own SwiftUI guidance from your Xcode into `conventions/apple/`. Agents open only the page for the API they touch. Run `/wa-update` after an Xcode update to refresh it.

## Requires

- **grill-me** — used by `/wa-task` and `/wa-pitch`
- **caveman** — compresses the config and wiki to save tokens (`compress_wiki`)

## Credits

GitHub board, locks and dependencies adapted from [@rlatapy-luna's fork](https://github.com/rlatapy-luna/whackagent).
