---
issue: 118
status: to-close
wiki: [[skills]]
note: Every proposed glossary word gets a yes. Add it directly, mention it in the report.
created: 2026-12-08
---

## Context / Decisions

> Every time a skill proposes a glossary word the answer is yes, it is always relevant. Add it directly and mention it in the report.

- `+` rows (new term) and `~` rows (meaning changed) are written at once, with no `ok?`.
- The rename question stays a **Question**: the user picks between rename and `Also`.
- `wording.md` validated examples and **Tics** rows keep asking. Out of scope.
- Same rule in every skill that proposes rows: `/wa-task`, `/wa-setup` scan, `/wa-pitch` seed, `/wa-wiki`, `/wa-wording`, phrasing's missing screen.
- The report shows the same **Glossary rows** block, without `ok?`, at the end of the skill. The user says "remove X" to undo.
- A removed row is just deleted. No list of refused terms: no stored format change, no migration.
- Rules live in `reference/voice.md` (**Learning**) and `reference/components.md` (**Glossary rows**). Skills cite them and drop their own "on yes" wording.
- `README.md` updated if it describes the confirmation.

## Acceptance criteria

- `/wa-task` grill naming a new screen → row written to `{conventions}/glossary.md` with no question, block shown at grill end.
- `/wa-wiki` sync finding a recurring term → `+` row written, shown, no `ok?`.
- `/wa-setup` and `/wa-pitch` → seeded rows written directly, block shown.
- User's other word for a listed term, 2nd time → still one rename **Question**.
- **components → Glossary rows** example has no `ok?` line.
- No skill, agent or reference says glossary rows are written "on yes".
- `scripts/lint-skills` green.

## Implementation

- `reference/voice.md` **Learning**: glossary rows written at once, one **Glossary rows** at skill end, `remove X` deletes. Wording rows still on yes. Rename **Question** kept.
- `reference/components.md` **Glossary rows**: no `ok?`.
- Skills cite the rule, own "on yes" dropped: `wa-task`, `wa-setup`, `wa-pitch`, `wa-wiki`. `wa-wording`, `phrasing.md`: already fit, untouched.
- `templates/glossary.md` Rules: "add the row, show it". Reaches projects via **wa-update → Sync** (`## Rules` replaced): no migration.
- README: no mention of the confirmation, untouched.
- Budgets: voice 1200/1200, components 1000/1000. `scripts/lint-skills` ✅. Build ✅. Tests: 1 ❌ pre-existing `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, no Rust touched.
- Autopilot 2026-12-08.

## Review

- round validation (2026-12-08, base 56c4440, head d4fb5ce): 1 🟡 [correctness] voice.md:71 `remove X` wiped a `~` row → autofix: drops `+`, reverts `~` (5 words cut lines 77–78, cap kept). Re-verify ✅ clean. LENSES style ✓ elegance ✓ structure ✓ correctness ✓. lint-skills ✅.

## Verification

manual validation — not run by agent (verify.mode off)

## Feedback
