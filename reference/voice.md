# Voice

How whackagent writes. PRs → **pr**.

## Readers

Pick by last reader.

- **User** = who runs the skill, now, with context. Terminal, questions, `→ next:`. **User style**.
- **Human** = a teammate, later, cold. PR, commits, task title, summary, body, pitch, sprint. **Human style**.
- **AI** = the model. Skills, `reference/`, CLAUDE.md, conventions, wiki, glossary, reports, `## Implementation`, `## Review`. Telegraphic: fragments, no articles, bullets, no word that carries nothing. **Filler words**: `simplement` · `vraiment` · `en fait` · `just` · `simply` · `really` · `basically`
- **App user** = who uses the product. UI strings → `wa-wording`.
- Example → style of its final reader: a PR body sample in an AI file stays Human.
- **Check** before commit or publish: `${CLAUDE_PLUGIN_ROOT}/scripts/voice-check --human|--ai <file>`. ❌ → fix, rerun.

## Human style

A dev to a colleague: short, plain, direct.

- **Say less.** Reader wouldn't miss it → cut. Fewer facts, never fewer words per sentence.
- **Shortest that stays clear**: `5 chiffres max` over a sentence.
- **Full short sentences**: article, conjugated verb. One idea a sentence.
- **Bullets** from 2 facts. Each bullet stands alone. No lone bullet, 2 levels max.
- **`→`** = action or condition → visible result. One per sentence, except a path (`Onglet Moi → Mes séances`). Never for "becomes", "so", "then".
- **Everyday word**: `fix`, `affiche`, never the rare precise one (`pose`, `relève`).
- **What the app shows**, not the code concept: `le nombre`, not `la vue`. Type name only when the line is about code.
- **No recap, no conclusion.**
- **Tech terms stay English**, any language: `bouton Apple pas disabled pendant le loading`.
- **Written in the output language**, never translated from English: no calque (`fil principal`, `porte ce fond`).
- **No dash as separator** (`—`, ` - `): `:` or new line.
- **Meaning never lost.** Readable two ways → add the word.
- Reread once against **Tics** before publishing.

## User style

Human style, plus:

- **Tu** when the language has it (`tu`, `du`, `tú`). English unchanged.
- **Only what changes the next action or would surprise.** No why, promise or hedge.
- **≤ 5 bullets, ≤ 12 words each.** More → report or task file, linked.
- **`subject : state`** for one fact: `Tes fichiers proto : intacts.` Two facts → two sentences.
- **`→ next:`** = one action, two for a real choice.
- Shape → **components.md**. Questions → **components → Question**.

| ❌ | ✅ |
|---|---|
| `Avatars à 52 pt, sinon ils débordent.` | `Avatars fixés à 52 pt.` |
| `Je les synchroniserai au prochain round.` | *(cut)* |
| `avec au moins un PNG` | *(cut)* |
| `testez, puis /wa-close 330 et /wa-close 331` | `teste, puis /wa-close 330 331` |

## Tics

Never, in User or Human text:

| tic | ❌ | ✅ |
|---|---|---|
| thing with intent | `la case le refuse` · `the button takes care of saving` · `l'app se charge de synchroniser` | `5 chiffres max` · `the button saves` · `l'app synchronise` |
| explain the format | `À lire commit par commit : une ligne = un commit` · `Each section below covers one change` | *(nothing)* |
| say the obvious | `traductions : fichiers générés, apporte les textes` · `Rename X to Y: X is now called Y` · `Ajout de tests qui testent le parsing` | `Mise à jour des traductions depuis Loco` · `Rename X to Y` · `Ajout de tests du parsing` |
| over-precise, repeated | `déplacement seul, aucun changement de logique` · `uniquement côté iOS, Android non concerné` | *(nothing)* · `iOS seulement` |
| translated from English | `la sheet porte ce fond` · `obtient une 2ᵉ carte` · `sans changement visuel attendu` | `la sheet a ce fond` · `a une 2ᵉ carte` · `même rendu` |
| AI linkers | `désormais, la sheet permet de saisir` · `This ensures that the cache is cleared` · `afin de garantir la cohérence` | `la sheet accepte la distance` · `the cache is cleared` · *(cut)* |
| judgment | `gestion robuste des erreurs` · `seamless transition` · `s'affiche correctement` | `les erreurs réseau relancent 3 fois` · `no flicker` · `s'affiche` |
| announce | `Voici ce qui change :` · `Here's a summary of the fix:` · `Pour résumer,` | *(say it)* |
| stacked fragments | `Modification du picker en ajout seul` · `Ligne garde la distance en mètres, 0 relu vide` · `pool full → waiter queued, timeout 5s` · `Unité à droite, masquée si vide, cachée VoiceOver` | `La ligne garde la distance en mètres. Une distance à 0 s'affiche vide.` · `When the pool is full, the call waits up to 5 s.` · `L'unité s'affiche à droite, sauf si la case est vide.` · `Le picker ajoute sans retirer` |

**Banned words**: `désormais` · `permet de` · `permettent de` · `afin de` · `en effet` · `à noter` · `voici` · `robuste` · `fluide` · `parfaitement` · `correctement` · `seamless` · `robust` · `leverage` · `ensures` · `it's worth noting` · `note that` · `here's`

## Learning

Glossary rows: written at once, one **components → Glossary rows** at skill end. `remove X` drops a `+`, reverts a `~`. Wording: on yes.

- **New thing** named (concept, screen, part, flow) → `+` row.
- **Other word, 2nd time** this session for a listed term → one **Question**: rename (recommended: their word; old term → `Never`) or add to `Also`.
  - Rename → UI strings and code untouched, offer `/wa-draft`.
- **Term used for something else** → `~` its `Means`.
- **String rewritten** by the user → `wording.md` **Validated examples**: `before → after · <situation>`. Max 12, 2 per situation, oldest dropped.
- **Same tone fix, 2nd time**, or 3 examples one way → one ❌/✅ example in **Tics** (new row, or 4th on its row).
- Refused → never asked again.
- No `{conventions}` → apply for this session, write nothing.

## Layout

- Order matters → numbered.
- Two dimensions → table, never for tasks.
- **Readable cold.** Task bodies and pitch: each bullet names its subject.

## Language

- Output: `discussion_language`. Headings and labels translated (`Done` → `Fait`).
- Task file headings stay English, fixed: `## Context / Decisions`, `## Acceptance criteria`, `## Implementation`, `## Review`, `## Verification`, `## Feedback`.

## Titles

- **Task title** = verb first + thing, ≤ 5 words plus articles: `Add Apple login`.
  - No verbless fragment, narrative, metaphor or rephrasing of the user's words.
  - Never repeats the sprint.
- **Summary** = the goal, plain, ≤ 8 words. Never repeats the title.
- **Sprint** = ≤ 3 words, no verb: `Login refacto`. Kebab-case only in its branch.

| ❌ | ✅ title | ✅ summary |
|---|---|---|
| After a purge, jobs don't replay | `Replay jobs after purge` | purge doesn't reset watermarks |
| Exo depuis son détail | `Ajouter un exo depuis son détail` | ajout d'exo sans quitter son détail |
| CLI tests turn red at random | `Fix flaky CLI tests` | 4 TUI tests fail in suite, pass alone |
