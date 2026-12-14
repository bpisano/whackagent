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

`/wa-code` builds it on its own branch. You test the app.

`/wa-feedback` fixes what you didn't like. Repeat until it's right.

`/wa-close` has a second agent review the code against the task, updates the project wiki and commits. If your project uses pull requests, it opens one you can read in a minute.

## Several tasks at once

If you run several tasks at once, `whackagent` in a terminal shows all your projects on one screen: which task is being coded, which one waits for you, which PR is ready. A task being coded shows its plan: how many steps, and the one running. Press `↵` on a task to jump into its Claude session.

On the right, the inbox lists the sessions you started today, one thread each: the question it asks you, the tasks it works on with the steps left, or Claude's last message. Threads waiting on you come first. Press `n` to send a new request. At midnight, finished threads move to Récents, kept 7 days; `x` moves one there early.

Press `↵` on a thread to open its conversation, with its tasks on the right. Write to it and Claude answers with what it already knows. `shift+tab` moves between Claude and the tasks. `ctrl+z` takes you back to the inbox, or `esc` from the tasks.

Under the tasks, Historique shows what happened to them, newest first: each session that touched them (grill, coding, feedback, close, request) with the tasks it moved, from one state to the next. A PR merged from the board shows too. From the tasks, `↑↓` walks the history and `↵` opens that session's conversation.

```
cargo install --git https://github.com/bpisano/whackagent whackagent
```

<img src="docs/tui.png" alt="The terminal app with three projects">

## The runner

`/wa-autopilot` and `/wa-feedback` run on `scripts/wa-drive`. The script drives every step itself: it takes the task, builds, runs the tests, commits and pushes. When a step needs judgment, like planning, coding or reviewing, it names an agent and your session starts it: you see it work in Claude Code. Each agent gets only what its step needs and sends back a JSON answer the script checks. The session itself runs on haiku and never reads the code, so a task costs far fewer tokens.

It works with tasks in Markdown files or on a GitHub project board. Plane support comes later (#191).

`/wa-close` works the other way: your session runs it on Sonnet and calls each step of `scripts/wa-flow` itself (take, review, wiki, land, PR). Agents still do the review, the fixes, the wiki and the PR text. Anything you type after the task goes to them as notes: `/wa-close 12 keep the old API name`. When a step stops on something unexpected, the session reads why and goes around it or asks you.

A Stop hook keeps the session going while a run is half-done, and while a task of `/wa-close` is neither landed nor stopped with a reason. Before coding, `/wa-autopilot` runs the tests once on the base branch. A test already red there never blocks a task: the report names it instead. A batch of one task skips the planner: the coder explores the code itself.

`scripts/wa-run` still runs the same steps with hidden `claude -p` calls, for comparison in the bench.

Each role has its own model. Change one with `models.<role>` in the config, for example `models.coder: opus`.

| Role | Does | Default |
|---|---|---|
| planner | splits a task into detailed bricks | opus |
| coder | codes the bricks | sonnet |
| implementer | fixes review findings | sonnet |
| verifier | reviews the code | opus |
| triage | sorts your feedback notes | sonnet |
| wiki | writes the wiki pages | sonnet |
| commit-split | splits the history into build steps | sonnet |
| pr-writer | writes the PR | sonnet |

<details><summary>Bench</summary>

`scripts/bench` runs autopilot, feedback and close on a fixed project with two plugin versions and compares them. It checks the result with hidden tests, and a blind reviewer scores the code.

```
scripts/bench <base sha> <branch sha> --fixture bookmarks --runs 3
```

Fixtures live in `scripts/bench-fixtures/`. `todo` is small, one file. `bookmarks` has four modules in layers and a task that crosses them. `bookmarks-big` is a medium task on the same app.

On `bookmarks`, 3 runs each:

| | v1.1.0 | runner |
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
- `/wa-pitch <idea>`: turns a project idea into sprints and tasks
- `/wa-task <idea>`: turns an idea into a clear task
- `/wa-draft <idea>`: notes an idea for later
- `/wa-code <task>`: codes a task
- `/wa-autopilot <tasks>`: codes several tasks while you're away
- `/wa-feedback <notes>`: fixes what you saw while testing
- `/wa-close <tasks>`: reviews and finishes the tasks
- `/wa-board`: shows the backlog and what to do next
- `/wa-proto <idea>`: mocks up a screen you can click
- `/wa-wiki <question>`: answers from the project wiki
- `/wa-review`: reviews any code
- `/wa-update`: brings the project to the new plugin version

## More

<details><summary>Where tasks live</summary>

By default, each task is a Markdown file in your repo. You can switch to a GitHub project board or a Plane project during setup, and then a task is its card on the board. That's the way to go if you're several on the same project.

If your repo is on GitHub, tasks always go through a pull request, even when they're Markdown files. Each coding round pushes the branch and keeps one draft PR up to date. `/wa-close` marks it ready and the task waits in "to close". It moves to done when you merge the PR, or back to todo if you close it without merging. If you merge on github.com, it moves when your next session starts. Outside GitHub, `close.strategy` in the config says how `/wa-close` lands a task.

</details>

<details><summary>Sprints and stacked tasks</summary>

Put related tasks in a sprint and `/wa-autopilot` codes them while you do something else. When a task needs another one, it's built on top of it. `/wa-close` then opens their PRs in the right order and you merge them from the bottom up.

</details>

<details><summary>Cleanup</summary>

On a GitHub or Plane board, finished tasks clean up after themselves. After you merge a PR with `gh pr merge`, and each time a session starts, a script deletes in the background the local branches and `.wa-worktrees` of done or canceled tasks, the autopilot test branches nobody needs anymore, and the Xcode build folders of removed worktrees. It only deletes what's already on GitHub or can be rebuilt.

It never deletes a remote branch, a branch you named yourself, the branch you're on, a worktree with uncommitted changes or commits you haven't pushed. Those stay, and `/wa-board` lists each one with the command to run. It also shows once how much space was freed.

To delete merged branches on GitHub too, turn on "Automatically delete head branches" in the repo settings.

</details>

<details><summary>Your rules</summary>

Setup copies coding and architecture conventions into `.whackagent/conventions/`. Claude follows them when it codes, and the review checks them before the code lands.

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
