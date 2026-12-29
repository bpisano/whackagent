# Glossary

> whackagent convention module. One word per thing, same word everywhere: UI strings, conversation, tasks, reports, PRs, wiki, code. Yours to edit — every skill and both agents read it. Rules below are plugin text, refreshed by `/wa-update`.

## Rules

- **One thing, one term.** Listed → use it. Never a word from `Never`.
- **Also** = words people say for it. Understand them, never write them.
- **Code** = its name in source. New type, file, variable for it → that name. Existing code named otherwise → never rename unasked.
- **Means** = one line, ≤ 12 words. Detail → `→ [[wiki page]]`.
- **Missing term** → propose the row, add on yes. Never coin a second word for a listed thing.
- Short: what users see or the team argues about. Not a dictionary.
- Review: UI string with a `Never` word → `correctness`. New type or variable off `Code`, or a `Never` word in code → `style`.

## Concepts

Product objects and notions, their states, roles, plans. 

| en | Also | Never | Code | Means |
|---|---|---|---|---|
<!-- | Inbox | mailbox | Messages | `Inbox` | received mail, not archived, all accounts | -->
<!-- | Message | mail | Email | `Message` | one mail. States: Draft, Sent, Pending | -->
| Task | ticket, card | issue (in skills) | `Task` (TUI) | one unit of work, one state, one branch |
| Sprint | milestone | iteration | `sprint` | tasks sharing a branch, closed together |
| Board | kanban, project | backlog (github) | `github-board` | where task states live: files or GitHub Project |
| Skill | command | prompt | `skills/wa-*` | a `/wa-*` command the user runs |
| Agent | subagent | worker | `agents/wa-*` | isolated Claude run by a skill: implementer, verifier… |
| Session | conversation, agent (TUI) | chat | `session` | one running Claude process, shown in the TUI |
| Convention module | module, rules | guidelines | `conventions/*.md` | rule file copied into a user project |
| Grill | clarify | interview | `grilling` | questions until a task is clear |
| Trait | project kind | type | `traits` | a facet of a project (ui, cli…) picking its rule modules |
| Project rule | custom rule | | `conventions/project.md` | rule owned by one project, wins over modules |
| Plan | todo, checklist | tasks | `Plan` | steps of a coding round, written by the skill coding it |
| Project color | hue | | `ProjectHue` | a project's hue, picked or derived from its name |
| PR flow | GitHub flow | | `pr flow` | rounds pushed, draft PR, done only on merge |
| Local flow | | | | no PR: `close.strategy` lands, `/wa-close` sets done |
| Inbox | | agents panel | `inbox` | right third of the TUI: root workspaces, action needed first → [[tui]] |
| Workspace | | thread | `Workspace` | one session the TUI launched + the tasks it works on, id `W15` → [[tui]] |
| Workspace journal | registry | links | `workspaces.jsonl` | append-only events that are the truth for workspaces → [[scripts-and-hooks]] |
| Timeline | history | | `timeline` | a workspace's entries, one per command run, newest first |
| Archive | | delete | `archived` | workspaces out of the inbox: all tasks done, or `x`; found by search → [[tui]] |
| Runner | | | `wa-run` | the script that drives autopilot, feedback and close |
| Planner | | | `agents/wa-planner.md` | agent splitting a task into detailed bricks before coding |
| Route | | | `route` | path a feedback round takes: direct or planned |

## Screens

One precise screen. Team names, in the discussion language. UI projects only.

| Name | Also | Code | Means |
|---|---|---|---|
| Web board | web UI | `whackagent web` | board + agents panel in the browser → [[protos/web-board]] |
| Import view | | `Mode::Import` | `+`: add a project, from suggestions or home tree → [[tui]] |
| Workspace view | thread view | `workspace` | `↵` on a workspace: conversation left, tasks + timeline right |

## Parts

A named piece of UI, reused or talked about on its own. UI projects only.

| Name | Also | Code | On | Means |
|---|---|---|---|---|
| Project tab | | `Tabs` | TUI board | one added project in the top bar → [[tui]] |
| Selection box | action bar | | Web board | floating box of actions on picked tasks |
| Modale projet | project dialog | `project_details` | TUI board | `p`: open project's details + color picker → [[protos/141-add-project-color-picker]] |
| Brick | | | | one build step of the planner's plan, coded in order |
| Hint bar | footer, toolbar | `Toolbar` | TUI | bottom line: keys of what has the cursor |
| Prompt | toolbar | `Prompt` | TUI | line above the hint bar, while a merge confirm or search waits → [[tui]] |
