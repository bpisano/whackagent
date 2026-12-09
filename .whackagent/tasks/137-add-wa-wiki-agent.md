---
issue: 137
status: todo
wiki: [[agents]], [[skills]]
note: Context diet sprint. #133 merged in. The wiki update logic moves from the /wa-wiki command to an agent; the command goes.
created: 2026-12-09
---

## Context / Decisions

wa-close runs `/wa-wiki` update mode at each close (`skills/wa-close/SKILL.md` **Wiki**). That logic moves to an agent, and the command is removed in the same change (#133 canceled, merged here).

- **New agent `wa-wiki`**, `model: sonnet` (writing). Takes the **Update** block of the wa-wiki skill as is:
  - scope: the task's diff, `wiki:` field, `## Implementation`, report;
  - writes and updates pages, creates the missing ones `wiki:` flagged, cross-links, narrative never a code dump, glossary terms only;
  - `compress_wiki: true` → caveman-compress each page written, never `pitch.md`;
  - runs `voice-check --ai` on each page (#131);
  - never commits: wa-close commits the pages with the code.
- **Glossary rows** tied to those pages: the agent writes them and returns them; the session shows one **Glossary rows** at the end (**voice → Learning**). Grill-time rows in wa-task stay in the session.
- **Unsure page** → the agent returns the question, never guesses. The session asks, then continues it by SendMessage.
- **Callers**: wa-close **Wiki** step, wa-pitch **Pitch page**.
- **Removed**: `skills/wa-wiki/` (Update and Query modes), `.claude-plugin/plugin.json` entry, README line, `/wa-wiki` mentions in `templates/config.md` and `templates/wiki-index.md`. Query mode → wa-scout answers from the wiki (#130). Manual sync mode goes: the wiki updates at every close.
- **Migration** `skills/wa-update/migrations/<next version>-wiki-command.md`: `{wiki}/index.md` line pointing to `/wa-wiki` → rewritten (template text copied into user projects).
- **Check at start of coding**: a plugin agent can run the caveman-compress skill. Not the case → stop, ask.
- Budget: wa-wiki agent ≤ 800 words; wa-close loses its Wiki block detail.

## Acceptance criteria

- `/wa-close` on a task with a `wiki:` field: one wa-wiki Agent call; the page is updated and committed with the code; the session never reads the wiki pages.
- A task flagging a missing page in `wiki:` → the page exists after close, linked from `{wiki}/index.md`.
- A term recurring in the written page, absent from the glossary → a `+` row shown at the end of `/wa-close`.
- Two candidate pages for a change → the session asks which one; nothing is written before the answer.
- `compress_wiki: true` → written pages are compressed, no `*.original.md` left, `pitch.md` untouched.
- `/wa-pitch` writes the pitch page through wa-wiki.
- `/wa-wiki` no longer exists: not in `plugin.json`, no `skills/wa-wiki/`, `git grep "/wa-wiki"` finds only migrations and task files.
- `/wa-update` on a project whose `{wiki}/index.md` names `/wa-wiki` rewrites that line; a second run changes nothing.
- `scripts/lint-skills` green: wa-wiki agent ≤ 800 words.

## Implementation

## Review

## Verification

## Feedback
