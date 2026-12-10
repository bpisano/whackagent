# Skills

Skill = `/wa-*` command user runs, in `skills/wa-*/`. Skills delegate heavy or isolated work to [[agents]].

## Wiki

No `/wa-wiki` command: wiki updates every close, via `wa-wiki` agent.

- `/wa-close` calls it once per close, mode `close`, before commit. Pages + glossary rows stay in tree, committed with code at land step.
- `/wa-pitch` calls it in mode `pitch` for pitch page. Later scope change reuses same agent.
- Answering questions from wiki moved to `wa-scout`.
- Existing projects: migration `1.2-wiki-command` rewrites `/wa-wiki` line in `{wiki}/index.md`.