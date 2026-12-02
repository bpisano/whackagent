# Rust — Testing

> whackagent convention module · reviewer: **conventions**.

## Unit tests

In the file they test, `#[cfg(test)] mod tests` at the bottom, `use super::*;`. Test private items there, never by making them `pub`.

```rust
#[cfg(test)] mod tests { use super::*; }   // ✅
pub fn reindex(&mut self)                  // ❌ made public to test it
```

## Integration tests

Public API only, in `tests/<feature>.rs`. Shared helpers in `tests/common/mod.rs`, never duplicated.

```text
tests/board.rs           // ✅ one file per feature
src/board_tests.rs       // ❌ integration test in src/
```

## Naming and shape

- Name says the behavior, snake_case, no `test_` prefix.
- Arrange, act, assert: one behavior per test.
- `assert_eq!(actual, expected)`; `assert!(matches!(…))` for variants.

```rust
fn moving_a_card_marks_it_done()   // ✅
fn test_move()                     // ❌
```

## Never panic in tests either

Return `Result` and use `?` over `unwrap`. `unwrap`/`expect` allowed in tests only where a failure message is the point.

```rust
#[test] fn loads_board() -> anyhow::Result<()> { let b = load(&path)?; Ok(()) }   // ✅
#[test] fn loads_board() { let b = load(&path).unwrap(); }                         // ❌
```

Expected panic → `#[should_panic(expected = "…")]` with the message, never bare.

```rust
#[should_panic(expected = "empty board")]   // ✅
#[should_panic]                             // ❌ any panic passes
```

## Fixtures

Test values via `Default` or a `fn sample(...)` in a `#[cfg(test)]` impl beside the type: every field defaulted, override one.

```rust
let task = Task { status: Status::Done, ..Task::sample() };   // ✅
let task = Task { id: TaskId(1), title: "x".into(), status: Status::Done, since: None };   // ❌ every test repeats every field
```

## Terminal UI snapshots

ratatui widgets: render into `TestBackend`, snapshot the buffer with `insta`. One snapshot per state.

```rust
let mut terminal = Terminal::new(TestBackend::new(40, 5))?;
terminal.draw(|f| f.render_widget(&CardView::new(&card), f.area()))?;
insta::assert_snapshot!(terminal.backend());   // ✅
```

```rust
assert!(format!("{:?}", buf).contains("Done"))   // ❌ string probe, not a snapshot
```

- Fixed size per snapshot, small: the smallest that shows the widget.
- Style matters (theme, selection) → assert the cell style too, not only text.
- Snapshot changes are reviewed: `cargo insta review`, never `INSTA_UPDATE=always` blindly.

```rust
TestBackend::new(40, 5)                     // ✅ smallest that shows the widget
TestBackend::new(200, 60)                   // ❌ mostly blank snapshot
```

```rust
assert_eq!(buf[(0, 0)].fg, theme::ACCENT)   // ✅ style checked
assert_snapshot!(text_only(&buf))           // ❌ selection style unchecked
```

```text
cargo insta review                          // ✅ each change looked at
INSTA_UPDATE=always cargo test              // ❌ accepted blind
```

## Async

`#[tokio::test]` for async code; never `block_on` inside a sync test.

```rust
#[tokio::test] async fn fetches_tasks()                  // ✅
#[test] fn fetches_tasks() { rt.block_on(fetch()) }       // ❌
```
