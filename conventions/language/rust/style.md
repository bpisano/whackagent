# Rust — Coding style

> whackagent convention module · reviewer: **conventions**. `wa-implementer` obeys it too.

## Naming

RFC 430: `snake_case` functions, variables, modules, files; `UpperCamelCase` types, traits, enum variants; `SCREAMING_SNAKE_CASE` consts and statics. Acronyms are one word.

```rust
struct HttpClient;     // ✅
struct HTTPClient;     // ❌ acronym in caps
```

- No `get_` prefix on getters: `fn name(&self)`, setter `set_name`.
- Conversions: `as_` cheap borrow, `to_` costly copy, `into_` consumes.

```rust
fn name(&self) -> &str          // ✅
fn get_name(&self) -> &str      // ❌
fn into_card(self) -> Card      // ✅ consumes
fn to_card(self) -> Card        // ❌ `to_` must not consume
```

## Modules by feature

File named after its module: `board.rs` + `board/` folder. `mod.rs` never, except `tests/common/mod.rs` (see `testing.md`).

```text
src/board.rs + src/board/card.rs     // ✅
src/board/mod.rs                     // ❌ mod.rs
```

- Narrowest visibility: private default, `pub(crate)` before `pub`.
- Re-export the public surface from the parent module, callers never reach deep paths.

```rust
pub(crate) fn parse(line: &str)   // ✅ crate-only helper
pub fn parse(line: &str)          // ❌ public by habit
```

## Imports

One `use` per module path, nested braces. No glob import outside tests and preludes.

```rust
use std::collections::{HashMap, HashSet};                            // ✅ one use per path
use std::collections::HashMap; use std::collections::HashSet;       // ❌ same path split
use std::collections::*;                                             // ❌ glob
```

## Errors

- **Library code**: one error `enum` per module, derived with `thiserror`. Callers match variants.
- **Binary edges** (`main`, command handlers): `anyhow::Result`, add `.context(...)` at each boundary.
- Never `Box<dyn Error>` in a public signature. Never `String` as an error type.
- `?` to propagate. Never swallow: no `let _ = fallible();`, no `.ok()` dropping a meaningful error.

```rust
#[derive(Debug, thiserror::Error)] enum LoadError { #[error("missing {}", .0.display())] Missing(PathBuf) }  // ✅ lib
fn load() -> Result<Config, String>                                                             // ❌ stringly error
```

```rust
let config = load(&path).context("reading config")?;   // ✅ binary edge
let config = load(&path)?;                              // ❌ no context at the edge
```

## Comments

- No comments for obvious code.
- No comments when editing code after user feedback.
- No `TODO` / `FIXME` / `todo!()` left behind: do it now, or ask.
- `///` doc comments on all public API: types, functions, fields, variants, traits. `# Errors` section on fallible functions, `# Panics` when a panic is possible. `//!` on each public module. *(Disable via `public_doc` toggle for teams not requiring it.)*

```rust
/// Loads the board from `path`.
///
/// # Errors
/// [`LoadError::Missing`] when the file is absent.
pub fn load(path: &Path) -> Result<Board, LoadError>   // ✅
pub fn load(path: &Path) -> Result<Board, LoadError>   // ❌ undocumented public fn
```

## Logging

Log through `tracing` (or `log` in a library). Never `println!`, `eprintln!`, `dbg!` outside the binary's user-facing output.

```rust
tracing::warn!(%path, "config missing");   // ✅
eprintln!("config missing");                // ❌
```

## Formatting and lints

- `rustfmt` default config, always applied.
- Clippy is the reference: `clippy::all` + `clippy::pedantic` as errors in `Cargo.toml` `[lints]`. A pedantic lint is allowed only by name, in `Cargo.toml`, project-wide: never `#[allow]` at the call site.

```toml
[lints.clippy]
all = { level = "deny", priority = -1 }        # ✅
pedantic = { level = "deny", priority = -1 }   # ✅
```

```rust
#[allow(clippy::too_many_lines)] fn draw()   // ❌ silenced at the call site
```

## Item order

In a file: `use`, consts, types, `impl` blocks right after their type, free functions, `#[cfg(test)] mod tests` last. In an `impl`: constructors (`new`, `with_*`) first, then public methods, then private ones.

```rust
impl Board { pub fn new() -> Self; pub fn cards(&self); fn reindex(&mut self) }   // ✅
impl Board { fn reindex(&mut self); pub fn new() -> Self }                         // ❌ private before constructor
```
