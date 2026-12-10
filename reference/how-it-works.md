# How it works

Detail of each `Changes` bullet, for a reviewer new to the task.

## Signals

Before writing, from the repo: `${CLAUDE_PLUGIN_ROOT}/scripts/pr-check signals <base-branch>`. `<base-branch>` = branch name (`develop`; sprint PR → sprint branch), never a sha. Generated → `generated (skipped)`, no signal. Close with `commit.steps: on` → **steps → Changes**.

- **Coverage**: each code file → one `Changes` line. In none → add its line. Tests follow their code.
- **Split**: new types of a line not linked → one line per group.
- Line signals = union of its files. Judgment adds blocks, never drops.

| signal | block |
|---|---|
| always | **Before** / **Now**, Code fold |
| `type` | **Overview**, others named in **Now** |
| `signature` | **Callers** |
| `states` | transitions → `stateDiagram-v2`, else cases in **Now** |
| ≥ 5 files, or ≥ 2 steps | parts |
| `async` | part `When … at once` |
| `failure` | part `If … fails` |
| `ui` on a component, or a visible behavior | **UI bullet** |

Cap: 2 Overview types, 2 diagrams, 4 parts. Over → split the line, never cut.

## Place

- The line folds: `<dl><dd><details>`, `<summary>` = its text (code → `<code>`), content in `<dl><dd><br>`. Never its own section.
- No signal, trivial (copy, rename, translations) → plain `- ` line.
- `generated (skipped)` → at most one plain `- ` line naming its source (`Update translations from Loco`), never a fold.
- Custom template → the section playing `Changes`. Known bug, no issue → `## Notes`.

## PR overview

≥ 3 new types over ≥ 2 lines → `<details>` under the intro sentence, before `Changes`, `<summary>` = `Overview` translated. One real scenario, end to end:

1. Title and steps → **phrasing → Overview**.
2. Values from code or tests only.
3. `→` the visible result.

Branches → `flowchart TD` of steps instead (**Diagram**). No code.

## Fold

Labels in `pr_language`, this order:

1. **Before** / **Now**. Nothing before → **Problem**. Test → **Situation**, **Risk**, **Expected**.
2. **Overview**: the type carrying the mechanism, visible. Real code: stored properties, signatures called from outside, bodies `{ … }`, role comment per member. ≤ 20 lines.
3. **Callers**: why in one sentence, others named, a ` ```diff ` on one caller, ≤ 12 lines. Visible.
4. Diagram, only on branches or states (**Diagram**).
5. Parts, execution order: bold title, ≤ 1 context sentence, bullets, diagram if useful, Code fold. No parts → Code fold.
6. **Read**: entry function → next → next, each linked to its line: in the diff → `pull/<n>/files#diff-<sha256(path)>R<line>`, else `blob/<head sha>/<path>#L<line>`. Parts → end of fold, else in Code.

≤ 2 fold levels.

## UI bullet

A `Changes` line about a component or a behavior gets its own image, inside its fold, `<!-- shot:<id> -->` until **shots → Upload**. Screens stay in `## Screenshots`.

- **Component** → cropped to it: `| Before | After |` when changed, After alone when new. One image per variant, in a row.
  - **Usage**: the call a dev writes, real parameters, one commented call per variant, ≤ 10 lines.
- **Behavior** → 2–3 cropped images in a row: start, action, result. Caption = what each shows.
- Then the blocks of its other signals.

## Check

From the repo: `pr-check check <body.md> <base-branch>` on the final body. ❌ → fix, rerun. Hook `pr-guard` reruns it at publish (`--body-file` only); `wa-round publish` and `sprint` run it themselves.

## Code

- Code fold `<summary>` = 🧩 + what it shows: `<code>Pool.borrow</code>`, ≤ 2, ` · `.
- Mechanism → pseudo-code, real names. Contract → real code from the diff, cut, ≤ 15 lines.
- Inside its real owner: `actor IMAPSessionPool {`. Free function → none. Role comment on the type line.
- Properties the snippet reads → declared atop the owner, commented.
- One function once. `if / else` over `??` or chained `guard`.
- Comments: intent, not the name. Each branch: when it happens. No unknown name.
- Test → each `#expect` says what it proves.

## Diagram

- Steps or states, never who uses whom. Linear → numbered list.
- `flowchart TD` (never `LR`) → steps with branches. `sequenceDiagram` → exchanges. `stateDiagram-v2` → states with transitions.
- Node = a step (`Coupe la ligne au pli`) or a state, never a bare type name. Arrow = condition or real data, ≤ 4 words. ≤ 8 nodes. No caption.

## Words

**phrasing**. ≥ 2 facts → bullets.

## Truth

From the diff vs `merge-base` + `## Context / Decisions`. Link unsure → read the caller, never guess.

## Example

Full body: `${CLAUDE_PLUGIN_ROOT}/scripts/pr-check-fixtures/swift/body-good.md`.
