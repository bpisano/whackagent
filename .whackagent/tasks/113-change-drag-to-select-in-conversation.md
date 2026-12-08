---
issue: 113
status: to-close
wiki: [[tui]]
note: Plain drag selects in the conversation, no ⌥ needed. Auto-copy on release is fine.
created: 2026-12-08
---

## Context / Decisions

> lorsque je clic et drag la souris, je peux plus selectionner, Je suis obligé de hold alt. Je veux pouvoir selectionner sans hold alt, peu importe si ça copie automatiquement

- Reverses the #106 mouse decision (`41aef14`): left press, drag and release go to Claude again.
- Claude draws the selection itself and copies it on release. Accepted.
- Mouse capture unchanged: wheel still scrolls the conversation, ⌥-drag still selects natively.
- Board and agents panel untouched: no capture there, native drag already works.
- Lives in `tui/src/terminal/mouse.rs` (`report`, `bytes_of` doc comment, tests). Update `[[tui]]` → Embedded conversation line.

## Acceptance criteria

- Plain drag over the conversation → text highlighted, no ⌥.
- Release → clipboard holds the selected text.
- Wheel over the conversation → scrolls it, as before.
- ⌥-drag over the conversation → still selects.
- Left press in SGR mode → `bytes_of` returns `ESC [<0;x;yM`, release `…m` (unit test).

## Implementation

- `tui/src/terminal/mouse.rs`: `report` no longer drops the left button. Press, drag and release go to Claude in the program's encoding. Doc comments of `bytes_of` and `report` updated.
- Test `a_left_drag_goes_out_as_sgr_and_the_wheel_too` replaces `the_left_button_never_goes_out_but_the_wheel_does`: SGR Down `ESC[<0;5;2M`, Drag `ESC[<32;5;2M`, Up `ESC[<0;5;2m`, wheel `ESC[<64;5;2M`.
- Build: lint-skills, clippy `-D warnings`, release build green.
- Tests: 774 pass, 1 fails: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, fails without this change too, unrelated.

## Review

- round validation @ ec546f3 : ✅ review clean (style · elegance · structure · correctness)

## Verification

manual validation — not run by agent

## Feedback
