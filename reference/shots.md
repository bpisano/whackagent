# Shots

PR screenshots: one surface at a time, each through the driver of its kind, then uploaded. Config `surfaces:`, `pr_screenshots`.

## Surfaces

`surfaces:` entries: `name`, `kind` (`ios` | `android` | `web` | `terminal` | `macos` | `other`), `root`, `run`, optional `target`, `shot`, `width`.

- **Owner** — a changed file belongs to the surface whose `root` holds it, deepest root wins. Outside every root → no shot.
- A shot belongs to the surface of the file it shows (screen, component, view of the behavior).
- **Driver** — `${CLAUDE_PLUGIN_ROOT}/reference/shots-<kind>.md`. Kind `other` → **Other**. File missing → every shot of that surface skipped, `no <kind> driver yet`.
- No surface → no shot.

## Driver contract

Every `shots-<kind>.md` has these sections, in this order, `None.` when empty:

1. `## Needs` — tools, devices, project setup. Missing → every shot of the surface skipped, with the reason.
2. `## Setup` — what `/wa-setup` adds to the project for this kind, and when.
3. `## Launch` — build and start from the surface's `run` (and `target`) in each worktree. Same device, window size, appearance for every shot, both sides.
4. `## Shoot` — reach each state or step of the request, wait until it settles, shoot, crop to the element. Writes `{out}/<id>-<state or step>-<new|before|after>.png`, kebab-case.
5. `## Rules` — what never to do, what to clean.

A driver runs once per surface. It gets: the surface entry, its request lines, the sides wanted (`new`, `before`, `after`), both worktrees (task, base when `before` wanted), the out dir.

- Orders its own sides: one launch per side, or both in one pass. `new` / `after` in the task tree, `before` in the base.
- State unreachable, element not found, tool down → no shot, `SKIPPED: <id · state — reason>`. Never fake data, never edit the app.
- Gives its runner name and the shot lines of **wa-screenshot → Return**.

## Other

Kind `other`: the surface's `shot` command, run from its `root` in the worktree, once per state or step: `<shot> "<state or step>" <file>`. It reaches the state, writes the PNG.

- Non-zero exit or no file → that shot skipped.
- No `shot` → every shot of the surface skipped, `no shot command`.

## Upload

From `wa-pr-writer`'s body and `wa-screenshot`'s return, matched by shot id:

1. **Swap** — each `<!-- shot:<id> -->` → its images as `![<what> <state>](<file>.png)`, path relative to the body file's folder (else gh leaves a dead link), laid out per **pr → Screenshots** (screen) or **how-it-works → UI bullet** (component, behavior). Shot failed or skipped → marker line deleted. Pair or sequence missing an image → whole shot dropped.
2. **Attach** — `gh pr edit <pr> --body-file … --attach <file>…` (`gh pr create` at `/wa-close`). Paths rewritten to `user-attachments` URLs.
3. **Size** — each `![alt](url)` → `<img src="url" width="<w>" alt="alt">` → `gh pr edit --body-file`. `w` = surface `width`, else 250 for `ios` / `android`, 600 for other kinds.

- No marker left in a published body.
- Body rewrite → keep uploaded URLs, attach new shots only.
- Failed or skipped shot, skipped surface → **components → Close report** `⚠️`, PR still published.
