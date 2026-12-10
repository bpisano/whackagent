---
issue: 163
status: to-close
wiki:
note: wa-git à ~20k tokens par appel, Agent déclaré jamais utilisé. Optimiser les autres sub-agents.
created: 2026-12-10
---

## Context / Decisions

> wa-git à ~20k tokens par appel. Regarder si on peut optimiser d'autres sub-agents.

- Scope: the tools each agent declares, plus one model change. No rewrite of agent bodies.
- `wa-git`: keeps `Agent`. Close step 3 spawns one `wa-commit-split` (steps → Split).
- `wa-wiki`: drop `Skill` from `tools`. The compress step runs the caveman-compress script through Bash. It finds the `caveman-compress` folder under `~/.claude/plugins` and runs `python3 -m scripts <page>` from it, `<page>` absolute. Script not found: skip compression, say it once in `NOTES:`.
- `wa-commit-split`: `model: sonnet`.
- `wa-implementer`, `wa-verifier`: stay on the session model (Opus).
- `wa-build`: unchanged. It needs XcodeBuildMCP, whose server name varies per install. A fixed list would break Xcode builds for a small gain.
- No wiki page yet.

## Acceptance criteria

- `agents/wa-git.md` frontmatter keeps `tools: [Bash, Read, Agent]`.
- `agents/wa-wiki.md` frontmatter has no `Skill`. Its compress step calls the script through Bash.
- With `compress_wiki: true`, a wa-wiki `close` run compresses each page written and deletes its `*.original.md`.
- Same run with the caveman plugin missing: pages written uncompressed, one `NOTES:` line.
- `agents/wa-commit-split.md` frontmatter: `model: sonnet`.
- `scripts/lint-skills` green.

## Implementation

- `agents/wa-git.md`: unchanged, `Agent` kept for the split step.
- `agents/wa-commit-split.md`: `model: sonnet`.
- `agents/wa-wiki.md`: `Skill` dropped from tools. Step 6 Compress: finds `caveman-compress` folder under `~/.claude/plugins` (holds `scripts/__main__.py`, not `tests/`), runs `python3 -m scripts <page>` from it (`<page>` absolute), deletes `*.original.md`. No script → uncompressed, one `NOTES:` line.
- Proof: `scripts/lint-skills` ✅, `voice-check --ai agents/wa-wiki.md` ✅. Script run on scratch page → compressed + `.original.md` written.
- Not run: real wa-wiki `close` with `compress_wiki: true`, and with caveman missing. Step text only.
- 4 script copies found (cache + marketplaces): any works, step picks none.

## Review

### Round validation · 2026-12-10

- 🔴 [correctness] `agents/wa-git.md`: removing `Agent` broke the split step (Close step 3 spawns `wa-commit-split`). Autofix: `Agent` restored, task file corrected.
- 🟡 [correctness] `agents/wa-wiki.md`: compress ran a repo-relative page path from the script folder. Autofix: `<page>` absolute.
- Round 2: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓.

## Verification

Manual validation, not run by the agent.

## Feedback
