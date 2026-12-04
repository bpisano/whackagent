---
issue: 56
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03. README too long (2 790 words), too complicated, reads like AI.
created: 2026-12-03
---

## Context / Decisions

> il faudrait réécrire la documentation du readme. C'est n'importe quoi, pas assez ismple, il y a bien trop de choses. Fait un /wa-proto pour que j'ai un apercu

proto: [[protos/56-rewrite-the-readme.html]] · https://claude.ai/artifact/FxKJFzKyV5EjKYSpbBuZzW (validated v4: the text to ship, "essentiel + détails repliés", TUI preview)

- README replaced whole by the proto v4 text, as is. ~400 words.
- Intro: one sentence, no storytelling: "A Claude Code plugin that takes your tasks from idea to pull request."
- Sections: Install, The flow (the user's flow image + one plain sentence per command), Several tasks at once (TUI, text preview block), Commands (one short line each), More (5 `<details>`: where tasks live, sprints and stacked tasks, your rules, settings, updating).
- Flow image: the user's `~/Desktop/flow/flow.001.jpeg` (copy in `.whackagent/wiki/protos/56-flow.jpeg`) → `docs/flow.jpeg`, linked relatively.
- Writing: Human style, plain words, no AI tics. Rewording only where the proto is wrong about current behavior.
- Dropped from the README: every config key, states table, types, files list, archtest rule list, dependencies, credits. Config stays commented line by line; wiki covers the rest.
- TUI preview = a screenshot, not a text block (decided 2026-12-03 after the autopilot block on the word count). Invented data only: no real project name visible.
  - `tui/examples/demo.rs`: opens the TUI on invented English projects, tasks, agents; no sync, no real source. Product binary untouched.
  - `scripts/readme-shot`: builds the example, runs it in tmux, shoots it with vhs (**shots-terminal** driver), writes `docs/tui.png`. Rerun to refresh.
- CLAUDE.md "Behavior change → update README" stays: future updates keep this size and style.

## Acceptance criteria

- README on GitHub: one-sentence intro, flow image shows, the five folds open and close.
- No section beyond Install, The flow, Several tasks at once, Commands, More.
- Every command in `skills/` that a user can type appears in Commands; none that can't (`wa-validate` internal).
- `wc -w README.md` ≤ 500.
- Several tasks at once shows `docs/tui.png`: the TUI with invented projects, no real project name.
- `scripts/readme-shot` regenerates `docs/tui.png`.
- `scripts/lint-skills` green.

## Implementation

- README.md replaced by proto v4 English text: Install, The flow (`docs/flow.jpeg`), Several tasks at once (`docs/tui.png`), Commands (list, 13 user-invocable skills), More (5 folds). 460 words. No reword vs proto.
- `tui/examples/demo.rs`: real TUI on invented data (acme-shop, notes-app, trail-map; sprint, tasks in several states, PRs, agents incl. autopilot 1/3). Draw loop only: keys, resize, spinner ticks, q/Esc quits. No sync, sources, actions. Nothing made public.
- `scripts/readme-shot`: builds the example, own tmux server 120×30, vhs shot, crop → `docs/tui.png`, temp + server cleaned.
- Deviations from **shots-terminal**: settle compares captures with braille spinners stripped; tape paths quoted, `Show` + `Sleep 200ms` after Screenshot (else "no frames"). shots-terminal.md likely needs both: follow-up.
- Shot: to-close icon on #38 renders as empty box (glyph missing in vhs font). TUI labels French (app's real UI).
- Proof: lint-skills, clippy --all-targets, release build, cargo test green; script run; image checked: no real project name.
## Review

- validation 2026-12-03, 3 rounds. Autofix (README): `/wa-close` no longer promised to open a PR (default `close.strategy: nothing`): PR conditional, "finishes the tasks", stacked fold "opens their PRs"; Plane named, "a task is its card on the board"; "Claude session" (glossary); "before the code lands". 474 words.
- 🟠 README.md:28 (`whackagent`, nothing installs the binary) → fix at /wa-close 2026-12-04: `cargo install --git https://github.com/bpisano/whackagent whackagent` block under Several tasks at once, install proven from GitHub. 481 words.
- validation 2026-12-04, delta: clean, 4 lenses.

## Verification

manual validation — not run by agent (verify.mode off). Build, tests, script run + image read = proof.

## Feedback
