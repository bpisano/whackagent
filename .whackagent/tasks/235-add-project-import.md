---
issue: 235
status: todo
wiki: "[[tui]]"
note:
created: 2026-12-29
---

## Context / Decisions

> La barre des projets devient vite désorganisée lorsque j'ai plein de projets et prototypes. Je veux :
> - appuyer sur + pour ajouter un nouveau projet : une nouvelle vue d'import, où je navigue dans mon arborescence, recherche rapidement des dossiers, avec les projets qui contiennent un .whackagent en suggestion
> - si le projet ajouté n'a pas de .whackagent, me proposer de le setup, à la même manière que l'update

Validated proto: `.whackagent/wiki/protos/235-add-project-import.html` (untracked, in the main checkout). Its layout, keys and copy are the reference.

**Project list**
- The tab bar shows only the projects the user added. Sessions and transcripts never add a tab anymore.
- The list is `tabs.json` (`Tabs`), saved through `Flow::SaveTabs`. `Collector::discover`, `look_again` and `track_new` track the added projects only.
- First launch after the change: saved tabs with a `.whackagent/config.md` stay, the others leave. Done once: a project added later without a config stays.
- `x` on the focused tab removes the project. Its files and sessions are untouched, its workspaces leave the inbox and come back when it is added again.
- `u` / `r` undo and redo the removal: new `Reversible` case, the tab goes back to its place.
- A dim `+` ends the tab bar. No project → empty state offering `+`.

**Import view**
- `+` on the board or the tabs opens it full screen, new `Mode`, nav bar subtitle `Ajouter un projet`.
- One column, `BOARD_MAX_WIDTH` at most, the whole page scrolls: `Suggestions`, then `Dossiers`. The title of the section holding the cursor is strong, the other dim. No suggestion → no section.
- `Suggestions`: main checkouts with a `.whackagent/config.md`, not added yet. Name, then parent path aligned in a column. Linked worktrees left out.
- `Dossiers`: tree from the home folder, all folded at first. `▸` `▾` before a folder with subfolders, faint wires `├─ └─ │`. Right side, dim: `ajouté` or `.whackagent`. Added folders are dim.
- Keys: `↑↓` rows, `{ }` sections, `↵` folds or unfolds, `→` unfolds, `←` folds or goes to the parent, `+` adds the row, `/` search, `esc` closes. `↵` on a suggestion adds it.
- `+` on an added folder opens its tab. Adding opens the new tab on its board.
- Hidden folders are not listed.

**Search**
- Same bar, keys and highlight as the main screen (`Search`, `Found`): `/`, `↵` to walk, `n` / `b`, `esc`, result count. Case-insensitive substring on the folder name.
- Suggestions never move or hide: found names are only highlighted. `n` / `b` walk them first, then the tree.
- The tree keeps only found folders and the dim folders leading to them, unfolded, even when never opened. Leaving the search keeps the cursor's folder in view.
- `↵` on a found folder while walking leaves the search and unfolds it.

**Folder scan**
- One background scan of the home folder feeds the search and the suggestions. It never blocks the UI: results show as they come.
- Skipped: hidden folders, `~/Library`, `node_modules`, build outputs, symlinks. Unreadable folder → skipped silently.

**Setup**
- Added project with no `.whackagent/config.md` → row `Configurer whackagent` on top of its board, where the update offer goes. Icon: a gear, new glyph in `theme/glyphs.rs`. The update keeps `↻`.
- `↵` starts `/wa-setup` in the project and opens its conversation at once: setup asks from the start.
- Left before the end → the row spins, or shows `?` while a question waits. `↵` reopens the conversation.
- Config written → the row goes away, the board loads. Setup and update are never offered together.

**Out of scope**: folders outside home, adding several projects at once, creating a folder, mouse.

## Acceptance criteria

- [ ] A Claude session in a project not added → no new tab, nothing in the inbox
- [ ] First launch with old tabs → only those with a `.whackagent/config.md` remain
- [ ] `+` on the board → import view, cursor on the first suggestion
- [ ] Suggestions list a configured project unused for weeks, never one already added nor a linked worktree
- [ ] Suggestion paths start on the same column
- [ ] `↵` on a folder → its subfolders show under it with wires, `↵` again folds it
- [ ] `/` then a name deep in a folder never opened → it shows highlighted under its parents
- [ ] Typing a search → suggestions stay in place, found ones highlighted, `n` / `b` go through suggestions then folders
- [ ] The view opens and takes keys while the scan still runs
- [ ] `+` on a folder → view closes, new tab open, still there after a restart
- [ ] `+` on a folder marked `ajouté` → its tab opens, no duplicate
- [ ] Project without config → gear row `Configurer whackagent`, never the `↻` of the update
- [ ] `↵` on that row → `/wa-setup` conversation opens. Setup finished → row gone
- [ ] `x` on a tab → tab and its workspaces leave, `u` brings them back at the same place
- [ ] Last project removed → empty state offers `+`

## Implementation

## Review

## Verification

## Feedback
