# Steps

Task history rewritten as build steps at close, read like a build manual. Each `Changes` line = one step = one commit. `commit.steps: off` → none of this: round commits, `Changes` by type, signals per file.

## Step

- Build order, bottom up: each step stands on the previous ones and builds alone.
- Order: generated files (`chore:`, alone) → moves and renames, no behavior change (`refactor:`) → behavior, lowest layer first → `docs:` last.
- Tests in the step of their code.
- One step = one line a reviewer understands. Can't name it in one line → split.
- ≤ 8 steps. Over → merge neighbors, never past 8.
- Start from the bricks of `## Implementation`.

## Message

```
feat: Ajout du nettoyage de la saisie Distance

Le curseur revient en fin de case à chaque frappe : coût accepté.
```

- Subject = `<prefix>: <Changes line>`, `pr_language`, ≤ 60 chars. Prefix per step: `feat` · `fix` · `refactor` · `test` · `chore` · `docs`.
- Body optional, rare: only what the reviewer can't see in the diff. **voice → Human style**, **Tics**.
- No number, no task slug. Author → **git → Commits**.

## Docs commit

Task file, wiki pages in the repo, reports → one last commit `docs: <Changes word for docs>`. Only commit without code, never built, never a `Changes` line.

## Split

At `/wa-close`, once, code frozen: between `round close --prepare` (close commit, rebase) and the same call resumed (push, PR ready, sprint merge) (**round-end → Script**).

1. One `wa-commit-split`. Inputs: task file, base (stack point if stacked), `HEAD` sha from the `ready to split` line, `build.command`, `pr_language`, task type, key.
2. Returns `STEPS` → `--split wa-split/<key>`: tree equal → history replaced, branch deleted. Else old history kept, `steps fallback` → **Warning**.
3. Returns `FALLBACK` → `--split-fallback "<reason>"`: old history kept, **Warning** with its reason. Never blocks the close.
4. Pushed before → `--force-with-lease`, own task branch only: the script does it.
5. Round after close (PR back to draft) → new commits stack, next close splits again.

Tree identical = `## Review` still valid: code unchanged.

## Changes

- Construction order, never by type. Line text = commit subject without prefix (`Ajout du nettoyage de la saisie Distance`).
- Line = what changes for the user, as a teammate would say it: `Ajout d'exos depuis leur détail`, `Le picker ajoute sans retirer`. Never `<thing> : <action noun>` (`Exo depuis son détail : ouverture en sheet`) or a mode noun (`en ajout seul`).
- `: <detail>` only when it adds a fact the title lacks (`: 5 chiffres max`). Plain step (move, generated) → never.
- Signals per commit: `pr-check signals <base-branch> --steps`. Step with signals → fold (**how-it-works**). No signal, or `refactor` / `chore` / `docs` → plain `- ` line.
- Check: `pr-check check <body.md> <base-branch> --steps`: one line per code commit, same order, fold when signals.
- Fold **Read** links point to the commit diff: `pull/<n>/commits/<sha>#diff-<sha256(path)>R<line>`.
- Draft before close (round commits): lines from planned bricks, no commit links.

## Sprint PR

One fold more: task → its steps → each step's fold.

````md
<dl><dd><details>
<summary>Ajout du tableau Distance (#1377)</summary>
<dl><dd><br>

- Mise à jour des traductions depuis Loco
- Renommage des lignes répétitions en lignes éditables

<dl><dd><details>
<summary>Ajout du nettoyage de la saisie Distance</summary>
…
</details></dd></dl>

</dd></dl>
</details></dd></dl>
````

- Task fold content = its task PR `Changes`, copied as is (commit links stay valid). Order = merge order into the sprint branch.
- `files` without task PR → write that task's `Changes` now, same rules.
- Sprint never re-split: tasks were split at their close, merged without squash.
