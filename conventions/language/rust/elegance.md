# Rust — Elegance (idiomatic Rust)

> whackagent convention module · reviewer: **conventions**. The "real Rust, not C or Java written in Rust" gate.

## Code speaks for itself

Names, types and structure carry meaning. Need a comment to explain *what* code does? Rename or restructure.

## Idiomatic Rust

Reviewer see a fought borrow checker, boolean soup, index loop or panic on bad input: that finding.

- **Ownership over clone.** Borrow (`&T`, `&str`, `&[T]`) by default, take ownership only when kept. `.clone()` only when two owners are real.

```rust
fn render(title: &str)                 // ✅ borrow
fn render(title: String) … render(t.clone())   // ❌ clone to please the signature
```

- **Iterators over index loops.** `iter().map/filter/find/any/sum`, `zip`, `enumerate`, `collect`. No mutable accumulator a combinator does.

```rust
let done = tasks.iter().filter(|t| t.is_done()).count();   // ✅
for i in 0..tasks.len() { if tasks[i].is_done() { n += 1 } }   // ❌
```

- **Enums over bool flags.** Fixed states = `enum`, each variant carrying its data. Model impossible states out of existence. Open set of behaviors → trait (see `principles.md`).

```rust
enum Status { Todo, Doing { since: Instant }, Done }   // ✅
struct Task { done: bool, doing: bool, since: Option<Instant> }   // ❌
```

- **`Option` over sentinels.** No `-1`, `""`, `0` meaning "absent".

```rust
fn index_of(&self, id: Id) -> Option<usize>   // ✅
fn index_of(&self, id: Id) -> isize           // ❌ -1 means missing
```

- **`match` exhaustive.** No `_ =>` arm on an enum the crate owns: a new variant must break the build.

```rust
match status { Status::Todo => …, Status::Doing { .. } => …, Status::Done => … }   // ✅
match status { Status::Done => …, _ => … }                                       // ❌ hides new variants
```

- **Early return.** `let … else`, `?`, `if let` flatten the happy path.

```rust
let Some(task) = board.selected() else { return };   // ✅
if let Some(task) = board.selected() { /* whole body nested */ }   // ❌
```

- **`impl Trait` and generics** over `Box<dyn Trait>` when one type is known per call site.

```rust
fn ids(&self) -> impl Iterator<Item = Id> + '_   // ✅
fn ids(&self) -> Box<dyn Iterator<Item = Id>>    // ❌ needless allocation
```

- **Standard traits.** `From`/`TryFrom` for conversions, `Display` for user text, `Default` for empty values, `derive` what fits.

```rust
impl From<RawTask> for Task   // ✅
fn task_from_raw(raw: RawTask) -> Task   // ❌
```

## Never panic on purpose

No `unwrap`, `expect`, `panic!`, `unreachable!`, indexing that can go out of bounds, outside tests. Only exception: a proven invariant, written as `expect("<why it holds>")`.

```rust
let n = input.parse::<u16>()?;                                   // ✅
let n = input.parse::<u16>().unwrap();                           // ❌
let re = Regex::new(r"^\d+$").expect("literal pattern is valid");   // ✅ proven invariant
```

## Newtypes

Domain values get their own type, never a bare `String`/`u64` passed around. Validation in the constructor, then the type proves it.

```rust
struct TaskId(u32); fn open(id: TaskId)   // ✅
fn open(id: u32)                          // ❌ any number fits
```

## Immutability

`let` by default, `mut` only where state changes. Narrowest scope. Shared mutable state: pass `&mut`, or own it in one place; `Rc<RefCell<_>>` / `Arc<Mutex<_>>` only when ownership truly is shared.

```rust
fn apply(board: &mut Board, msg: Msg)            // ✅
let board = Rc::new(RefCell::new(Board::new()));   // ❌ shared by default
```

## Advanced features (use sparingly)

Macros (`macro_rules!`, proc macros), custom trait objects, lifetimes beyond elision, `unsafe`. Plain version first; reach for these only when they cut real complexity. `unsafe` needs a `// SAFETY:` comment.

```rust
fn first(items: &[Item]) -> Option<&Item>                   // ✅ elided
fn first<'a>(items: &'a [Item]) -> Option<&'a Item>         // ❌ explicit for nothing
```
