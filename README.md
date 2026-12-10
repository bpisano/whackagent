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

`/wa-task` starts from your idea and asks you questions until you both agree on what to build. It writes the task down with what "done" means. Small agents keep the conversation light: one searches the code and the wiki, one orders the backlog. A script pushes the task to the board. That last one shortens titles that run long and puts each task below what it waits on. When a task looks unneeded or too big, it asks you before canceling or splitting it. `/wa-board` and `/wa-pitch` use it too.

`/wa-code` builds it on its own branch. You test the app.

`/wa-feedback` fixes what you didn't like. Repeat until it's right.

Both hand the busy work to the same small agents: one searches the code, one writes the draft PR. Scripts run the builds and tests, the commit and the push, so no agent starts just for git. The PR text is written while the commit runs. The main conversation keeps only their answers: a green build is one line, a red one is just the errors, and the full log stays on disk.

`/wa-close` has a second agent review the code against the task, updates the project wiki and commits. If your project uses pull requests, it opens one you can read in a minute. Scripts do the git work: the branch, the commit, the rebase, the push and the merge. Splitting the history into build steps is the only part an agent still does. The reviewer reads the diff itself, so the main conversation never holds it.

## Several tasks at once

If you run several tasks at once, `whackagent` in a terminal shows all your projects on one screen: which task is being coded, which one waits for you, which PR is ready. A task being coded shows its plan: how many steps, and the one running. Press `↵` on a task to jump into its Claude session.

```
cargo install --git https://github.com/bpisano/whackagent whackagent
```

<img src="docs/tui.png" alt="The terminal app with three projects">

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
- `/wa-review`: reviews any code
- `/wa-update`: brings the project to the new plugin version

## More

<details><summary>Where tasks live</summary>

By default, each task is a Markdown file in your repo. You can switch to a GitHub project board or a Plane project during setup, and then a task is its card on the board. That's the way to go if you're several on the same project.

If your repo is on GitHub, tasks always go through a pull request, even when they're Markdown files. Each coding round pushes the branch and keeps one draft PR up to date. `/wa-close` marks it ready and the task waits in "to close". It moves to done when you merge the PR, or back to todo if you close it without merging. If you merge on github.com, it moves when your next session starts. Outside GitHub, `close.strategy` in the config says how `/wa-close` lands a task.

</details>

<details><summary>Sprints and stacked tasks</summary>

Put related tasks in a sprint and `/wa-autopilot` codes them while you do something else. It explores every task at once, then a script takes each one: the lock, the worktree, and at the end the commit and the draft PR. When a task needs another one, it's built on top of it. `/wa-close` then opens their PRs in the right order and you merge them from the bottom up.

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

Xcode builds the plugin runs itself also share Xcode's compilation cache, so a second worktree reuses what the first one compiled. One build script applies both, so every build gets them. It also keeps each worktree's Xcode build folder, so the next build there only recompiles what changed. If you set your own `build.command`, only `worktree.share` applies.

</details>

<details><summary>Settings</summary>

They all live in `.whackagent/config.md`, with a comment on each line. Or just run `/wa-setup` again and answer its questions.

</details>

<details><summary>Updating</summary>

After you update the plugin, `/wa-update` brings each project to the new version in its own PR. The terminal app tells you when a project is behind.

</details>
