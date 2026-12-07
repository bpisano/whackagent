---
issue: 86
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

> j'aimerai bien prototyper une interface web [...] je valide ce proto. Décompose et fait un sprint

- First task of the Web board sprint: the server and the data feed. No board UI here, #87 draws it.
- New subcommand `whackagent web` in the existing `tui/` binary. It reuses `domain/`, `sources/` and `sync/`: same data, states and locks as the TUI.
- Listens on `127.0.0.1:4242` by default. `--port <n>` changes it. Opens the default browser on start (`open`).
- Any request whose `Host` or `Origin` isn't localhost / 127.0.0.1 gets 403: actions will run `claude` commands, so no other site may call it (CSRF, DNS rebinding).
- `GET /` serves the page shell: one HTML file embedded in the binary, CSS and JS inline, no build step.
- `GET /events` streams a JSON snapshot over SSE: one on connect, then one each time sync changes something. Same snapshot for every project (tasks, PRs, sessions, locks, links).
- The page renders the snapshot in JS, like the proto. Here it only proves the feed: the project list and the task count per project.
- No async runtime: a small blocking HTTP server on its own thread, beside the sync worker.
- Ctrl-C stops the server.

## Acceptance criteria

- `whackagent web` → browser opens `http://127.0.0.1:4242`, page lists every project with its task count.
- `whackagent web --port 5000` → served on 5000.
- Port taken → error message naming the port, exit code ≠ 0.
- A task changes on the board → the open page updates within a few seconds, no reload.
- `curl -H 'Host: evil.com' 127.0.0.1:4242/` → 403. Same with `Origin: https://evil.com` on `/events`.
- `whackagent` with no argument → TUI as before.
- `cargo test` green, clippy clean.

## Implementation

## Review

## Verification

## Feedback

