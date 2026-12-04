---
issue: 39
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03 after #34 split its drivers into drafts though the grill had covered them.
created: 2026-12-03
---

## Context / Decisions

> lorsque je fais un wa-task, parfois il me propose de découper en plusieurs taches. C'est top. Mais le soucis c'est comme ce qu'il vient de se passer ici, concrètement on a discuté de tout le sujet, mais il m'a mis plein de tache en draft plutot qu'en todo alors qu'on a fait le tour pendant le grill. Si les taches à découper sont grosses, evidement on peut mettre en draft, mais il faut jauger.

- `/wa-task` split, per child: the grill settled its scope and its acceptance criteria can be written now → `todo`, full task file and branch like the parent (**Board landing**). Open design questions left → `draft`, those questions in `note:`.
- The split proposal says which children start `todo` and which `draft`, one word each.
- Prioritization splits of tasks never grilled (auto pass) stay `draft`.

## Acceptance criteria

- Grill covers a feature then splits it into 4 parts whose design was discussed → 4 `todo` tasks, each with criteria and a branch.
- A split child with an open question → `draft`, the question in its note.
- The split proposal shows `todo` / `draft` per child.
- `scripts/lint-skills` green, budgets kept.

## Implementation

- `skills/wa-task/SKILL.md` **Prioritization → Split**: proposal lists each child, title + `todo` / `draft`.
- Child with scope settled in this grill, criteria writable now → `todo`, written like the parent (steps 6–7: task file, branch, Board landing).
- Open question or never grilled (auto pass) → `draft`, questions in `note:`.
- Budget: cut elsewhere in the file (sprint bullet cites **Sprints**, duplicate `large` split bullet gone, rename Warning shorter, "by feature, nested, never flat" dropped: conventions say it). 1198 / 1200 words.
- Proof: lint-skills, clippy, cargo build, cargo test green.
- main merged into the branch first (grill base lacked `tui/`).

## Review

- validation 2026-12-03: clean, 4 lenses. No autofix.

## Verification

manual validation — not run by agent (verify.mode off). Build + lint-skills = proof.

## Feedback
