---
issue: 141
status: to-close
wiki: [[tui]]
note: "j'aimerai bien pouvoir configurer la couleur d'un projet. p devrait afficher une modale avec les détails du projet et un menu pour configurer sa couleur"
created: 2026-12-09
---

## Context / Decisions

> j'aimerai bien pouvoir configurer la couleur d'un projet. p devrait afficher une modale avec les détails du projet et un menu pour configurer sa couleur

- proto: [[protos/141-add-project-color-picker]] · https://claude.ai/artifact/BRur6ZCsFR83aVS9naomPg (validated v1)
- `p` opens the project dialog for the open project, from the board and from the tabs row. Not from the agents panel: a session isn't a project.
- Dialog reuses `components/Dialog` (faint border, top-left offset). Title = project name, in its color.
- Rows, French like the rest of the TUI: `Chemin` (root), `Tâches` (`github · bpisano/11`, or `files`), `Version` (`1.1.0 · installée 1.2.0`, same when equal, `pas de config whackagent` without config), `Sync` (`ok` or the `SyncTrouble` cause), then `Couleur ‹ ● Cyan ›`.
  - Everything comes from `Project` already: nothing new to load.
- Picker: `←/→` (and `h/l`) cycles the palette, wraps around. Each step applies and saves at once: tab, nav bar title and project names recolor live. `esc` closes. No confirm, no undo.
- No "Auto" option: once picked, a project keeps a chosen hue.
- Palette grows from 6 to 12 named hues, readable on the dark background and distinct from state colors (danger, success, warning, question, link): Cyan, Turquoise, Lime, Citron, Sable, Pêche, Rose, Mauve, Pervenche, Acier, Olive, Pierre (values in the proto).
  - The name-hash default spreads over the 12: projects without a choice change color once. Accepted.
- Choice stored in the TUI preferences beside the tab order (`~/.cache/whackagent/tabs.json`), keyed by project root. Per machine, never in the project's config. Store the hue name, not its index: survives a palette reorder. Unknown name → hash default.
- `p projet` in the board toolbar and in help under Actions.

## Acceptance criteria

- Board focused, press `p` → dialog over the board, titled with the open project's name, showing Chemin, Tâches, Version, Sync, Couleur.
- Tabs row focused, press `p` → same dialog for the open tab.
- In the dialog, `→` → next hue: the dialog title, open tab and nav bar title take it at once. `←` → previous. From the last hue, `→` → first.
- `h` / `l` act like `←` / `→`.
- `esc` → dialog closes, chosen color stays.
- Quit and relaunch → the project keeps its chosen color; another project without a choice keeps its hash color.
- Sync failed (offline) → Sync row shows the cause; synced → `ok`.
- Project on an older plugin version → `Version` shows `1.1.0 · installée 1.2.0`.
- `files` backend → Tâches row shows `files`.
- `tabs.json` from before this change (no colors) still loads, tab order kept.
- Help (`?`) lists `p` under Actions; board toolbar shows `p projet`.

## Implementation

- `theme/project_hue.rs`: `ProjectHue`, 12 named hues from the proto, `for_name` (hash default), `named`, `shifted` (wraps). Old 6-hue palette and `colors::project` removed.
- `Tabs.hues: BTreeMap<PathBuf, String>` (`serde(default)`): hue name per project root in `tabs.json`. Old file loads, order kept. Unknown name dropped at load → hash hue.
- `App::hue(&Project)` feeds tab, nav bar, rows: every project name recolors live.
- `screens/project_details.rs`: `p` from board and tabs row (not agents panel). Rows Chemin, Tâches, Version, Sync, Couleur `‹ ● Cyan ›`. `←/→`, `h/l` cycle + save, `esc` / `p` close.
- Gap: `tasks.project` now read into `ProjectConfig.board` → `Project.board` for the Tâches row (`github · bpisano/11`, `plane · <url>`, `files`).
- Version row hidden when neither version is known. Chemin shows full path (no HOME in screens).
- Help lists `p` under Actions; toolbar `p projet` after `x annuler`: first key dropped on a narrow screen.
- Board nav bar title takes the open project's hue.
- Glossary candidate: `Project color | hue | | ProjectHue | a project's hue, picked or derived from its name`.

build ✅ · tests: 2 pre-existing failures, also red on untouched HEAD: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, `render::a_launched_draft_spins_among_the_grilled`

## Review

### validation · 2026-12-09
LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓
- 🟠 footer.rs — `p projet` before `x annuler` dropped cancel at 80 cols → moved after `CANCEL` · fixed
- 🟡 app.rs — `Side::Left/Right` docs tab-only → mention hue · fixed
- 🟡 project_hue.rs — `shifted` searched own index → `self as isize` · fixed
- accepted: at 80 cols with `⇥`, `p projet` falls off toolbar (still in help)
✅ review clean · reviewed tree: autofix round 1

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
