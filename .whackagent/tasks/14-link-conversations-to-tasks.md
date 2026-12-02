---
issue: 14
status: todo
wiki: [[tui]], [[scripts-and-hooks]], [[skills]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Task (file + branch) = the only shared truth. Conversations are a local index per machine: a session id is useless on another machine.
- `board-hook` writes the link, never the model: on each `claim` / `release` it records `session_id` (+ `agent_id` for autopilot workers; check it reaches hook input) → `~/.cache/whackagent/links.json`: task → list of sessions (phase, date).
- Liveness from the session pid (`~/.claude/sessions`), not from `SessionEnd` (missing on kill, reboot, power loss).
- ↵ resolution:
  - live session here → focus tab or `claude attach`
  - ended here → `claude --resume <id>`
  - autopilot → parent conversation; row shows its worker state
  - nothing here (someone else had it, history purged) → new conversation with the command of the task state (`/wa-code #n`, `/wa-feedback #n`…)
  - several sessions → latest; one key lists the local history
- Display-only states: ⏸ interrupted (pid dead, lock held), 🔒 owner + age when held by someone else, 🔒 orphan when stale (offer release), ⚠ unpushed work in the worktree.
- Lock never auto-released; task `status` never changed by an exit.
- Edge cases covered: `/exit`, terminal closed, iTerm quit, reboot, `/clear` (new session id), autopilot killed mid-wave, TUI killed (recomputes all at launch).
- Ends the TUI sprint: delete `tui-legacy/`.

## Acceptance criteria

- One scenario per edge case above, each with the expected icon and ↵ outcome, passes.
- Take over a task coded by another person: ↵ starts `/wa-code #n` here; the history then lists the new session.
- Kill an autopilot mid-wave: undelivered tasks show ⏸; ↵ resumes the parent.
- No code path infers a task from subagent description text.

## Implementation

## Review

## Verification

## Feedback
