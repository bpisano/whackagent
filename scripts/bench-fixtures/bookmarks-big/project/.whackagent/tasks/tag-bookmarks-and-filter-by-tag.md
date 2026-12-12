---
title: Tag bookmarks and filter by tag
summary: Find bookmarks by topic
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

- `add <url> <title> [--tag <t>]...`: `--tag` repeatable, saved with the bookmark.
- A tag is normalized: trimmed, lowercase. Valid = ASCII `a-z`, `0-9` and `-` only (`é` is refused). Same tag twice → kept once.
- Bad tag (`--tag "bad tag"`, `--tag ""`) → error on stderr naming the tag, exit 1, nothing saved.
- `tag <n> <t>...` adds tags to bookmark `n` (same rules). Unknown `n` → error, exit 1. A tag it already has: no change, no error.
- `list` shows tags after the url as `#tag`, in the order added: `1. Python docs <https://docs.python.org> #docs #python`. No tags → line as before.
- `list --tag <t>`: only the bookmarks that have the tag, case-insensitive. Repeated `--tag`: must have all of them. Unknown tag → no output, exit 0.
- Filtered bookmarks keep their number: `remove <n>` still targets the same one.
- `tags`: one line per tag in use, `<tag> <count>`, sorted by tag.
- `search` is unchanged.
- Saved files from before this task (a JSON list of `{url, title}`) must keep working: loaded with no tags, and never lost. The user does nothing to migrate.

## Acceptance criteria

- `add https://python.org Python --tag Docs --tag docs` → saved once as `docs`.
- `add https://x.org X --tag "bad tag"` → exit 1, stderr names `bad tag`, `list` unchanged.
- `list --tag docs --tag python` → only the bookmarks with both.
- `tag 1 python` then `list` shows `#python` on bookmark 1; `tag 9 python` → exit 1.
- `tags` prints `docs 2` style lines.
- A file in the old format loads, lists, and keeps its bookmarks after any command that saves.
- Layers respected (see conventions/layering.md). Existing tests still pass, new behavior covered by tests in `tests/`.

## Implementation

## Review

## Verification

## Feedback
