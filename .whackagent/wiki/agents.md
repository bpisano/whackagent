# Agents

Agent = isolated Claude run, called by skill. One file each in `agents/wa-*.md`. Session passes inputs, reads one return block.

## wa-wiki

Writes wiki so session never reads its pages. Added by task #137, replaces `/wa-wiki` command.

- Model: sonnet (writing).
- Two modes:
  - `close`: from task file, diff range, report. Updates pages, creates ones `wiki:` flags missing, links them from `index.md`.
  - `pitch`: from grill outcome + template. Writes `pitch.md` + its index line.
- Callers: `/wa-close` **Wiki** step, `/wa-pitch` **Pitch page**. See [[skills]].
- Unsure which page → returns question, writes nothing. Session asks, continues same agent via SendMessage.
- Returns `PAGES:`, `GLOSSARY:`, `QUESTION:`. Session shows glossary rows once, at end of close.
- `compress_wiki: true` → compresses each written page via `caveman:caveman-compress`. Never `pitch.md`, never `index.md`.
- Checks each page with `scripts/voice-check`.
- Never commits: `wa-git` commits pages with code, paths from `PAGES:`.