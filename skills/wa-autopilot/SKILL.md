---
name: wa-autopilot
description: Codes one task or several, each in its own worktree; several run in parallel when they don't overlap.
---

# /wa-autopilot

Starts the `wa-pilot` agent on a batch and relays it. The pilot runs in a fresh context: this conversation is never re-read on its turns.

Read: voice, components

## Steps

1. **Start** — one `wa-pilot` agent (`whackagent:wa-pilot`), in the background. Prompt: `Args: $ARGUMENTS` + `Project: <cwd>`. End the turn with one line: what it pilots.
2. **User writes mid-run** — about the batch → `SendMessage` the pilot their words, one line back. Else answer them yourself.
3. **Pilot returns**
   - `QUESTIONS` → each one **Question**, recommendation first. Answers → `SendMessage` the pilot, back to 3.
   - Else reply in your words per **components → Batch report**, from `FINISH`. `NOTES` → one **Warning** each. No file, no `wa say`. The end-of-turn hook checks the voice.

## Never

- Never pilot or code the batch yourself, never run `wa` here: the pilot does.
- Never poll the pilot: its return wakes you.
- Never leave the user stuck: worst case one **Question**, your recommendation first.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <ids>`.
