---
title: Add due dates to todos
summary: See what is due first
size: medium
type: feature
sprint:
blocked_by: []
status: todo
wiki:
note:
created: 2026-12-10
---

## Context / Decisions

- `todo.py add "<text>" --due YYYY-MM-DD`: optional due date, stored with the todo.
- Bad date (`--due 2026-13-40`, `--due tomorrow`) → error on stderr, exit 1, nothing saved.
- `list` sorted by due date, earliest first. Todos without a date after, in the order added.
- A todo keeps its number (order added) when sorted: `done <n>` still targets the same todo.
- Dated todo → date after the text: `2. [ ] Pay rent (due 2026-12-01)`.
- Overdue = due before today and not done → marked `overdue` instead of `due`: `2. [ ] Pay rent (overdue 2026-12-01)`.
- Done todos never overdue.
- No time of day, no time zones: today = local date.

## Acceptance criteria

- `add "Pay rent" --due 2026-12-01` → saved; `list` shows `(due 2026-12-01)` after the text.
- `add "x" --due tomorrow` → exit 1, error names the bad date, `list` unchanged.
- Todos with dates listed earliest first, undated last in the order added.
- Due date before today, todo not done → `overdue` instead of `due`.
- `done <n>` after sorting marks the todo numbered `n` in `list`.
- Existing tests still pass, new behavior covered by tests in `tests/`.

## Implementation

## Review

## Verification

## Feedback
