---
issue: 131
status: to-close
wiki: [[scripts-and-hooks]], [[skills]]
note: Context diet sprint. Mechanical word rules move to a script, so they cost no context and catch slips in any written file.
created: 2026-12-09
---

## Context / Decisions

`scripts/pr-check words <file>` already checks banned words (read from `voice.md`) and `→` chains. Only `/release` uses it.

- **New `scripts/voice-check`**: the wording check moves out of `pr-check` into it. `pr-check` calls it for PR bodies. `pr-check words` is removed, `/release` calls `voice-check --human`.
- **Rules stay in `reference/voice.md`**: the script parses them, never hardcodes a word. The AI filler list (`simplement`, `vraiment`, `just`, `basically`…) is added to **voice → Readers**, AI line.
- **Modes** follow **voice → Readers**:
  - `--human` (PR, commits, task title / summary / body, pitch): banned words, `→` chains, `—` or ` - ` used as separator, lone bullet, bullets nested past 2 levels.
  - `--ai` (wiki, reports, `## Implementation`): banned words + filler list.
  - No `--user`: terminal messages reach the user directly, never as a file. The session keeps User style + Tics loaded (#130).
- Never checked: code, markdown headings, fenced blocks, inline code.
- Output like `pr-check`: one `❌ <rule>: <line>` per miss, exit 1; clean → `✅`, exit 0. Usage error → exit 2.
- **Callers**, right before commit or publish. Red → rewrite the named lines, run again:
  - `--human`: task file (wa-task, wa-draft), commit messages (**git → Commits**).
  - `--ai`: wiki pages (wa-close), reports.
- `scripts/test-voice-check` with fixtures per mode, beside `test-pr-check`. CLAUDE.md **Release** gets its line.

## Acceptance criteria

- `voice-check --human` on a text with `désormais` prints `❌` naming the word and exits 1.
- `voice-check --human` flags `Le bouton — en haut` and a lone bullet; the same text with `:` and two bullets passes.
- `voice-check --ai` flags `simplement`; `--human` does not flag it.
- A banned word inside a fenced block, inline code or a heading is not flagged.
- Adding a word to the banned list in `voice.md` makes `voice-check` flag it, no script change.
- `pr-check check` still refuses a PR body with a banned word; `scripts/test-pr-check` green.
- `scripts/test-voice-check` green: good fixture passes every mode, bad fixture fails every rule.
- `grep -rn "pr-check words"` finds nothing.
- `scripts/lint-skills` green.

## Implementation

- `scripts/voice-check --human|--ai <file|->`: rules parsed from voice.md (`**Banned words**`, new `**Filler words**` on the Readers AI line). `--human`: banned words, `→` chains, `—` / ` - ` separator, lone bullet, nesting past 2. `--ai`: banned + filler. Skips fences, inline code, headings, HTML comments, link URLs. Exit 0 / 1 / 2.
- `scripts/pr-check`: `wording()` pipes body and commit messages to `voice-check --human -`; rule code and `words` subcommand removed.
- `scripts/test-voice-check` + `scripts/voice-check-fixtures/` (good/bad per mode; old `pr-check-fixtures/words/` moved there). Test adds `tartine` to a voice.md copy: flagged, no script change.
- "When to run" lives once: **voice → Readers → Check** bullet. One-clause cites in wa-task, wa-draft, wa-wiki, wa-code, wa-feedback, wa-autopilot; `voice-check --human` in **git → Commits**. `/release` → `voice-check --human`. CLAUDE.md Release line.
- Decisions past spec: wiki check in wa-wiki, not wa-close (wa-wiki writes the pages, wa-close at 1 200 words, avoids a clash with #135). Checkbox list ≠ lone bullet. A `</details>` fold counts as a list item. Tabs = 4 spaces.
- Budget cuts: voice.md 1 199, git.md 800.
- build ✅ · tests ✅ test-voice-check, test-pr-check · cargo 806/807: `sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on main too.

## Review

Round validation (base `origin/sprint/context-diet` @ 6ca4cb8 + autofix), 2 verifier passes:
- 🟠 [correctness] `voice-check` dash rule refused `—` in a `| Before | After |` cell (pr.md prescribes it) → fixed: table rows skipped, good fixture covers it.
- 🟡 [correctness] git.md budget cut dropped "never stored in config" → fixed: restored, 4 words cut elsewhere.
- 🟡 [correctness] `grep -rn "pr-check words"` matches old task records (#101, #131) → accepted: live files (skills, reference, scripts, agents, CLAUDE.md, README.md) have none.
- Verdict: clean.

## Verification

manual validation — not run by agent. Build + script tests are the proof.

## Feedback
