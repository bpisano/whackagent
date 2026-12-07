---
issue: 63
status: to-close
wiki: [[tui]]
note: on va simplifier la status bar : espace sélection, { } section, 1-9 [ ] projets → on n'affiche pas, seulement dans l'aide. [ ] → naviguer entre projets, ( ) → déplacer.
created: 2026-12-07
---

## Context / Decisions

> on va simplifier la status bar :
> espace sélection { } section   1-9 [ ] projets -> on affiche pas. On l'affiche que dans le menu aide
> [ ] -> ça ne déplace plus les projets, ça permet de naviguer à gauche à droite dans les projets. C'est ( et ) qui déplacent

- Builds on #61 Run each task's next step with Tab (toolbar as #61 lands it: `↵`, `⇥` next step, `n` conversation, `s`, `x`, `R`).
- Toolbar of the board drops `espace sélection`, `{ } section`, `1-9 [ ] projets`. Every other key stays. Selection toolbar unchanged.
- `[ ]` open the previous / next project (same as ←/→ on the tabs: `Msg::SwitchTab`). `( )` move the open project's tab (`Msg::MoveTab`, today on `[ ]`). Both in `Board::on_key` and `Board::on_tabs_key`.
- Help (`?`) refactored, proto validated: `proto: [[protos/simplify-board-shortcuts-help]] · https://claude.ai/artifact/H9DnqCmbDv4xU7XXXQd7TF`
  - Variant A, two columns, title `Aide` (was `Légende`).
  - Left column `États`: the 12 state glyphs with short labels: question, bloquée, PR à merger, à clôturer, à tester, en cours, to do, idée, interrompue, tenue ailleurs, abandonnée, non poussé.
  - Right column, every key, sections in order:
    - `Naviguer`: `↑ ↓` ligne · `→` agents · `{ }` section · `1-9` projet · `[ ]` projet voisin · `( )` déplacer le projet
    - `Sélection`: `espace` sélectionner · `esc` vider
    - `Actions`: the board toolbar keys as #61 lands them: `↵` conversation · `⇥` étape suivante · `n` conversation · `s` sprint · `x` annuler · `R` libérer
    - `Autres`: `r` rafraîchir · `q` quitter
    - `Souris`: `⌘ clic` sur un #n ouvre la PR
  - Section headings dim, keys bold in foreground, labels dim, keys in a fixed-width column.
  - Bottom line: `esc fermer`. `?` still closes too.
- Wiki `tui` page: `[ ] move` → `[ ]` switch, `( )` move.

## Acceptance criteria

- Board toolbar shows no `espace`, `{ }` or `1-9 [ ]` hint.
- On the board, `]` opens the next project tab, `[` the previous one. Tab order unchanged.
- From the tabs row, `[ ]` do the same.
- `)` moves the open project's tab one slot right, `(` one slot left. The order is saved after relaunch.
- `?` opens a dialog titled `Aide`: states left, keys right, sections `Naviguer`, `Sélection`, `Actions`, `Autres`, `Souris` in that order.
- Every key listed in the help does what its label says.
- `esc` or `?` closes the help.

## Implementation

- Board toolbar drops `espace`, `{ }`, `1-9 [ ]` (`footer.rs`). Selection toolbar unchanged.
- `[ ]` → `Msg::SwitchTab`, `( )` → `Msg::MoveTab`, in `Board::on_key` and `Board::on_tabs_key`.
- Help rebuilt (`screens/help.rs`): title `Aide`, `États` left, Naviguer · Sélection · Actions · Autres · Souris right, `esc fermer` at the bottom. Actions reuse the footer shortcuts.
- `Shortcut::key_width` + `into_aligned_line` for the fixed key column.
- Short screen (`Arrangement::fitting`): sections closed up, then Souris, Autres moved under the states. Still too short → `…` marks the cut. `esc fermer` keeps its own row.
- build ✅ (lint-skills, clippy -D warnings, release build) · tests ✅ (579 unit + 12 render + 1). Snapshots: toolbar line, help dialog, help at 80x26 and 80x20.

## Review

validation · 2026-12-07 · base origin/main · LENSES style ✓ elegance ✓ structure ✓ correctness ✓
- 🟡 correctness help.rs: under ~28 rows sections dropped silently, `esc fermer` squeezed → fixed
- 🟡 style help.rs: `Columns` held only keys → `KeyColumn` · fixed
- 🟡 elegance help.rs: width re-implemented → `components::width_of` reused · fixed
- 🟡 style help.rs test: magic `+ 8` → computed · fixed
- 🟡 elegance help.rs: inherent `render` → `impl Widget for KeyColumn` · fixed
- clean after 3 autofix rounds

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
