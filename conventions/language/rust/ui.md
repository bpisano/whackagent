# Rust — UI (ratatui)

> whackagent convention module · reviewer: **conventions**. Trait `ui` in Rust: terminal UI with ratatui.

## Components are widgets

Each component = one type implementing `Widget` (stateless) or `StatefulWidget` (scroll, selection), in its own file under its feature. `impl Widget for &T` when the value is reused across frames.

```rust
impl Widget for &CardView<'_> { fn render(self, area: Rect, buf: &mut Buffer) }   // ✅
fn draw_card(f: &mut Frame, card: &Card, area: Rect)                              // ❌ free draw function
```

## Pure render from props

A widget holds only what it draws, borrowed from app state, and its render reads nothing else: no I/O, no clock, no mutation of app state. Same props, same buffer.

```rust
struct CardView<'a> { card: &'a Card, selected: bool }   // ✅ props
fn render(self, …) { let now = Instant::now(); }          // ❌ hidden input
```

View state that only the widget needs (scroll offset, list selection) lives in its `StatefulWidget::State`, owned by the parent.

```rust
f.render_stateful_widget(list, area, &mut self.list_state);   // ✅
static mut OFFSET: usize = 0;                                   // ❌
```

## Events out as messages

Input becomes a message `enum`; one `update(&mut App, Msg)` changes state; render follows. Widgets never handle keys or mutate state.

```rust
KeyCode::Enter => Some(Msg::Open(id)),   // ✅ key → message
KeyCode::Enter => app.open(id),          // ❌ handler mutates in the event loop
```

- Key mapping in one place per screen, a `fn on_key(&self, key: KeyEvent) -> Option<Msg>`.
- Side effects (files, network, processes) run from `update` results, never from a widget.

```rust
fn on_key(&self, key: KeyEvent) -> Option<Msg>   // ✅ pure mapping
fn on_key(&mut self, key: KeyEvent)              // ❌ mutates while mapping
```

## Theme tokens

One `theme` module holds every color, style, glyph and border set, named by role, not by look. Widgets use tokens only.

```rust
Span::styled(title, theme::TITLE)   // ✅
Span::styled(title, Style::new().fg(Color::Rgb(255, 128, 0)))   // ❌ color literal
```

```rust
Line::from(theme::GLYPH_DONE)   // ✅
Line::from("✔")                // ❌ glyph literal
```

- No `Color::`, `Modifier::`, `Style::new()` or symbol literal outside `theme`.
- Tokens are `const`/`static` values or a `Theme` passed in props: never read from global mutable state.

## No global state

No `static mut`, `lazy_static`/`OnceLock` holding app state, `thread_local!` for UI. App state is one owned `App` value, passed down.

```rust
fn render(app: &App, f: &mut Frame)            // ✅
static APP: OnceLock<Mutex<App>> = OnceLock::new();   // ❌
```

## Layout

Split with `Layout` and `Constraint`, never manual `Rect` arithmetic. Spacing values are theme tokens.

```rust
let [header, body] = Layout::vertical([Length(1), Fill(1)]).areas(area);   // ✅
let body = Rect { y: area.y + 1, height: area.height - 1, ..area };           // ❌
```

## Terminal lifecycle

Init and restore in one place (`ratatui::init` / `ratatui::restore`), restore also on panic and error. No raw-mode or alternate-screen calls elsewhere.

```rust
let terminal = ratatui::init(); let result = run(terminal); ratatui::restore(); result   // ✅
crossterm::terminal::enable_raw_mode()?;   // ❌ scattered in a widget
```

## Snapshots

Every widget has at least one `TestBackend` snapshot per state (see `testing.md`).

```rust
insta::assert_snapshot!(terminal.backend());   // ✅
// widget with no test rendering it            // ❌
```
