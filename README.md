# whackagent

A Claude Code plugin that takes your tasks from idea to pull request.

## Install

```
/plugin marketplace add bpisano/whackagent
/plugin install whackagent@whackagent
```

Then run `/wa-setup` in your project.

## The flow

<p align="center"><img src="docs/flow.jpeg" alt="The flow" width="360"></p>

`/wa-task` starts from your idea and asks you questions until you both agree on what to build. It writes the task down with what "done" means.

`/wa-autopilot` builds it on its own branch, in its own worktree, while you keep working. Give it several tasks and it codes them side by side. You test the app.

`/wa-feedback` fixes what you didn't like. Repeat until it's right.

`/wa-close` reviews the code against the task and your conventions, fixes what it finds, updates the project wiki and commits. If your project uses pull requests, it opens one you can read in a minute.

When a branch ends up in a state git can't finalize (its stacked base merged and deleted, a local copy that drifted from the pushed one), whackagent fixes the simple cases itself. For the rest, it prints what it found and Claude sorts it out with git in the task's worktree.

## Several tasks at once

If you run several tasks at once, `whackagent` in a terminal shows all your projects on one screen: which task is being coded, which one waits for you, which PR is ready. A task being coded shows its plan: how many steps, and the one running. Press `↵` on a task to jump into its Claude session.

Each project has its tab, and you choose which ones. `+` opens a view to add one: it suggests the projects already set up on your machine, then shows your home folder as a tree, with `/` to find a folder by name. A project without whackagent gets a row on its board to set it up: `↵` starts `/wa-setup` there and shows you the conversation. To take a project out, go up to the tabs and press `x`: nothing is deleted, and `u` brings it back.

On the right, the inbox lists your workspaces: each conversation you start from here, with the tasks it works on, the steps left on the one being coded, and the question it asks you. The ones waiting on you come first, then the running ones, whose icon turns into moving dots. Press `n` to send a new request. A command you run on a task goes to the conversation holding it, or opens a new one when that one is busy. A workspace leaves for the archive once all its tasks are done; `x` sends one there early.

Press `↵` on a workspace to open its conversation, with its tasks on the right. Under them, the timeline shows what happened, newest first: each command that ran, the tasks it moved from one state to the next, the questions Claude asked and your answers. A PR merged on GitHub shows too. `shift+tab` moves between Claude and the tasks, `esc` goes back to where you were, `ctrl+z` takes you back to the inbox.

`/` searches the board, the inbox and the archive. `x` cancels a task, `m` moves it to another workspace, `u` undoes and `r` redoes. Only a merge asks before it runs.

```
cargo install --git https://github.com/bpisano/whackagent whackagent
```

<img src="docs/tui.png" alt="The terminal app with three projects">

## How it runs

Your session does the work, on Opus, the way plain Claude Code would: it codes the task, applies your feedback, reviews the code and writes the PR. The mechanical steps go through one tool, `scripts/wa`: it takes the task, makes the worktree, builds, runs the tests, commits the task file, opens the PR, finalizes the branch. Agents only run what can go on in the background: the screenshots and the wiki, on Sonnet, plus one coder per task when you give autopilot several tasks. `/wa-autopilot` and `/wa-close` run in a captain agent (`wa-captain`): its turns start from a fresh context instead of re-reading your whole conversation. On Courriel, run after a long grill, that would have cut piloting from about $14 to $7 for autopilot and from $16 to $4 for close. You keep talking to your session: it passes your notes to the captain and asks you its questions. At close, review fixes go to one coder per task in parallel, and tasks on separate stacks are finalized in parallel.

`wa` never refuses. A red build, open review findings or a PR text that fails `pr-check` come back as a line that says what to fix; after two tries the step goes on with a ⚠️ in the report. The final message of a command goes through `check-voice` before you see it.

`/wa-autopilot` gives each task its own worktree, all kept in `~/.whackagent/worktrees/<repo>/` out of your folders, and its own simulator, three at a time by default (`parallel.max`). The simulator stays until `/wa-close` finishes, so each feedback round builds warm. A task is committed one step at a time, then built and tested once. When a task leaves a design point open, Claude asks: the questions come at the end of the batch. Feedback fixes come as `fixup!` commits that `/wa-close` folds into their step, so the history stays one commit per step without a rewrite. Worktrees, DerivedData and simulators of finished tasks are cleaned up. Your own checkout stays clean: the screenshot navigation code goes with the task, and a local base behind origin never drags others' commits into a task's files.

### Care by size

`/wa-close` measures the real diff and picks how careful to be. A quick win of up to 3 files and 80 lines, with no new file, gets no review pass: the coder already checked each criterion, and the build, lint, architecture tests and PR checks still run. A large task, one past 15 files, or one touching a path you list under `review.sensitive` (auth, payments, migrations) gets a second Opus reviewer with fresh eyes, architecture first, and its plan is checked against your architecture rules before coding. Everything else is reviewed by the session. The thresholds live under `review:` in the config.

Anything you type after the task is a note for that run: `/wa-close 12 keep the old API name`.

It works with tasks in Markdown files or on a GitHub project board.

<details><summary>Bench</summary>

`scripts/bench` runs autopilot, feedback and close on a fixed project with two plugin versions and compares them. It checks the result with hidden tests, and a blind reviewer scores the code.

```
scripts/bench <base sha> <branch sha> --fixture bookmarks --runs 3
```

Fixtures live in `scripts/bench-fixtures/`. `todo` is small, one file. `bookmarks` has four modules in layers and a task that crosses them. `bookmarks-big` is a medium task on the same app.

On `bookmarks`, 3 runs each:

| | v1.1.0 | 1.2 runner |
|---|---|---|
| tasks done | 0/3 | 3/3 |
| tokens | 2.77M | 1.23M |
| hidden tests | 3/20 | 20/20 |
| quality | not scored | 4.7/5 |
| cost | $3.77 | $1.15 |

A real bench spends tokens on your subscription.

</details>

## Commands

- `/wa-setup`: sets up the project
- `/wa-task <idea>`: turns an idea into a clear task
- `/wa-draft <idea>`: notes an idea for later
- `/wa-proto <idea>`: mocks up a screen you can click
- `/wa-autopilot <tasks>`: codes one task or several, each in its worktree
- `/wa-feedback <notes>`: fixes what you saw while testing
- `/wa-close <tasks>`: reviews, shoots the screens, writes the PR and the wiki, finishes the tasks
- `/wa-update`: brings the project to the new plugin version

Each command ends with a check: a hook looks at what the step should have left (task delivered, PR ready, wording). Something missing goes back to Claude, twice at most, then shows as a ⚠️. It never blocks you.

## More

<details><summary>Where tasks live</summary>

By default, each task is a Markdown file in your repo. You can switch to a GitHub project board during setup, and then a task is its card on the board. That's the way to go if you're several on the same project.

If your repo is on GitHub, tasks always go through a pull request, even when they're Markdown files. Each coding round pushes the branch and keeps one draft PR up to date. `/wa-close` marks it ready and the task waits in "to close". On iOS, the PR screenshots are one UI test per task, run by `wa shots run` on both sides at once, each on its own simulator, the app kept installed: a run takes one to three minutes. It moves to done when you merge the PR, or back to todo if you close it without merging. If you merge on github.com, it moves when your next session starts. Outside GitHub, `close.strategy` in the config says how `/wa-close` merges a task.

</details>

<details><summary>Sprints and stacked tasks</summary>

Put related tasks in a sprint and `/wa-autopilot` codes them while you do something else. When a task needs another one, it's built on top of it. `/wa-close` then opens their PRs in the right order and you merge them from the bottom up.

</details>

<details><summary>Cleanup</summary>

On a GitHub board, finished tasks clean up after themselves. After you merge a PR with `gh pr merge`, and each time a session starts, a script deletes in the background the local branches and worktrees of done or canceled tasks, the autopilot test branches nobody needs anymore, and the Xcode build folders of removed worktrees. It only deletes what's already on GitHub or can be rebuilt.

It never deletes a remote branch, a branch you named yourself, the branch you're on, a worktree with uncommitted changes or commits you haven't pushed. Those stay, and the TUI lists each one with the command to run. It also shows once how much space was freed.

To delete merged branches on GitHub too, turn on "Automatically delete head branches" in the repo settings.

</details>

<details><summary>Your rules</summary>

Setup copies coding and architecture conventions into `.whackagent/conventions/`. Claude follows them when it codes, and the review checks them before the code is merged.

Put your own rules in `.whackagent/conventions/project.md`, one `##` section per topic. They win over the base modules, and `/wa-update` never rewrites this file. A section you added to a base module moves there on the next `/wa-update`, then the module is refreshed. `/wa-feedback` writes the rules it learns there too.

</details>

<details><summary>Faster builds in worktrees</summary>

`/wa-autopilot`, `/wa-update` and the PR screenshots build in separate git worktrees, which normally start from scratch. List your heavy build outputs under `worktree.share` in the config: each new worktree gets a copy from your main checkout. On a Mac it's an APFS clone, so it's instant and takes no extra disk. `/wa-setup` and `/wa-update` suggest the ignored folders over 100 MB.

Xcode builds the plugin runs itself also share Xcode's compilation cache, so a second worktree reuses what the first one compiled. If you set your own `build.command`, only `worktree.share` applies.

</details>

<details><summary>Settings</summary>

They all live in `.whackagent/config.md`, with a comment on each line. Or just run `/wa-setup` again and answer its questions.

</details>

<details><summary>Updating</summary>

After you update the plugin, `/wa-update` brings each project to the new version in its own PR. The terminal app tells you when a project is behind.

</details>
