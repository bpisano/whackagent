---
issue: 106
status: to-close
wiki: [[tui]]
note: Placeholder blanc au lieu de gris, shift+enter sans retour ligne, sélection souris copie auto, image collée = chemin brut, collage caractère par caractère lent, latence générale. Feel différent de claude lancé dans un vrai terminal.
created: 2026-12-08
---

## Context / Decisions

> Placeholder blanc au lieu de gris, shift+enter sans retour ligne, sélection souris copie auto, image collée = chemin brut, collage caractère par caractère lent. Feel différent de claude lancé dans un vrai terminal.

Embedded conversation (PTY, `claude attach`) must feel like `claude` run straight in iTerm2. Causes found in code:

- **Dim not drawn**: `vt100 0.15` drops SGR 2, `tui-term 0.2` can't render it. Claude's grey placeholder shows white.
- **Paste**: bracketed paste never enabled on outer terminal, `Event::Paste` ignored (`main.rs`). Outer terminal types the paste key by key, one per loop turn.
- **Image paste**: same cause. Claude turns a pasted image path into `[Image #n]` only when it gets it as one bracketed paste.
- **Shift+Enter**: outer terminal never asked to report Shift (kitty keyboard protocol), `keys.rs` has no mapping.
- **Mouse**: TUI copies nothing. Claude gets the mouse (`mouse.rs` forwards it) and copies on select itself.
- **Latency**: loop polls a key up to 30 ms (`FRAME`) before pumping PTY output, reads one event per turn, redraws after each.

Decisions:

- One task, all points: same `terminal/` module + event loop.
- Paste → forward `Event::Paste` as one bracketed paste when the program asked mode 2004, else raw.
- Shift+Enter → push kitty keyboard flags on the outer terminal (iTerm2 target), send Claude the same bytes as ⌥↵ (`ESC CR`). Pop flags on exit and on panic. Terminal.app can't report it: ⌥↵ stays the fallback there.
- Mouse → keep the TUI mouse capture: wheel scrolls the conversation (must keep). Left press/drag/release no longer sent to Claude: nothing copied on select. Select with ⌥-drag (iTerm2's own selection), then ⌘C. Plain drag highlights nothing: accepted.
- Latency → drain every pending event per loop turn, redraw as soon as PTY output arrives instead of waiting out the 30 ms poll.
- Dim → fix rendering (vt100 / tui-term upgrade or own cell mapping), decided at code time. Other SGR attributes: only if the fix covers them for free.
- Lives in `tui/src/terminal/` (keys, mouse, pty_session), `screens/conversation.rs` for rendering, `main.rs` loop. No new layer.

## Acceptance criteria

- Open a conversation, empty input → placeholder (`Try "…"`) shows grey, same shade as `claude` in iTerm2.
- Shift+Enter in the input → new line, message not sent. Enter still sends.
- Paste a 2 000-char text → appears at once in the input, no char-by-char typing.
- Paste an image path (or image from clipboard as iTerm2 pastes it) → input shows `[Image #1]`, not the raw path.
- ⌥-drag over the conversation → text highlighted, clipboard unchanged until ⌘C. ⌘C → clipboard has the selection. Plain drag → nothing copied.
- Wheel over the conversation → scrolls it, as before.
- Type fast in the input → no visible lag vs `claude` in iTerm2.
- Quit the TUI (normal exit and panic) → iTerm2 keyboard and paste modes back to normal: Shift+Enter, paste work as before in the shell.

## Implementation

Done, not yet checked by hand in iTerm2:
- Paste: outer bracketed paste on, `Event::Paste` → one bracketed paste when the program asked 2004, else raw (`terminal/keys.rs` `pasted`, `PtySession::paste`, `Msg::Paste`). Board fields still get pastes key by key.
- Shift+Enter: kitty DISAMBIGUATE flag pushed (`terminal/outer_modes.rs`), Shift+Enter → `ESC CR`, Enter → `\r`. ⌘ letters send nothing. Modes restored on exit and panic.
- Latency: every pending event drained per turn, PTY pumped before drawing, 4 ms wait while a conversation runs.
- Dim: ratatui 0.29 → 0.30, tui-term 0.2 → 0.3.4, vt100 0.15 → 0.16 (first to track SGR 2). `render::to_text` returns `String`.
- Mouse: left press, drag, release no longer sent to Claude (`terminal/mouse.rs` `report`). Capture kept: wheel still scrolls. Select with ⌥-drag, then ⌘C.

build ✅ · lint ✅ · tests 728/729: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on untouched HEAD too.

## Review

Round `validation` · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓ · base origin/main
- 🟡 [elegance] `terminal/keys.rs`: `option` also true for ⇧↵ → own arm, early return (⇧⌥↵ stays `ESC CR`), test `shift_option_enter_goes_as_option_enter`. fixed
Clean after autofix round 1. Not testable in code, manual iTerm2 pass: grey placeholder, ⌥-drag + ⌘C, modes restored after panic.

## Verification

manual validation — not run by agent
