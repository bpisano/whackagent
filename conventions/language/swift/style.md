# Swift — Coding style

> whackagent convention module · reviewer: **conventions**. `wa-implementer` obeys it too.

## One type per file

lint: one_declaration_per_file, file_name

One `class` / `struct` / `enum` / `protocol` per file. Filename match top-level type (`UserStore.swift` hold `UserStore`).

Only exception: `private extension` nesting helper types of main type may share file.

```swift
// Badge.swift
struct Badge: View { /* ... */ }

private extension Badge {
    enum Layout {                 // ✅ nested helper, same file
        static let size: CGFloat = 56
    }
}
```

## Extensions

arch: extension_folder

One file per extended type, `<Type>Extension.swift`, in an `Extensions/` folder: `Utils/Extensions/` in an app; elsewhere `Extensions/` local to the feature needing it, or a shared one only when truly cross-cutting.

## Explicit types

lint: explicit_type_interface

Annotate type every declaration, even when compiler infer.

```swift
let count: Int = 0
let items: [Item] = []
let store: UserStore = .init()   // ✅
let store = UserStore()          // ❌ type not explicit
```

Exception — optional binding take no explicit type:

```swift
guard let value else { return }            // ✅
if let coordinate { center(on: coordinate) } // ✅
```

## `.init()`

lint: init_shorthand

Use `.init()` on right when type explicit on left — never repeat type name.

```swift
let store: UserStore = .init()      // ✅
let store: UserStore = UserStore()  // ❌ redundant
```

## Member order

lint: type_contents_order

Members fixed order. Within each section, order by access: `public` → internal (no keyword) → `private`, separate access subgroups one blank line.

1. Static stored properties
2. Instance stored properties
3. `init` then `deinit`
4. Static methods
5. Instance methods

```swift
final class UserStore {
    static let shared: UserStore = .init()   // 1 static stored
    private(set) var users: [User] = []      // 2 instance stored
    private let repository: any UserRepository

    init(repository: any UserRepository) { ... }   // 3

    static func live() -> UserStore { ... }        // 4
    func load() async throws { ... }               // 5 instance methods
    private func broadcast() { ... }               //   private last
}
```

## Comments

lint: missing_docs, todo

- No comments for obvious code.
- No comments when editing code after user feedback.
- No `TODO` / `FIXME` left behind: do it now, or ask.
- Add `///` doc comments for all public API (structs, classes, methods, properties, enums, protocols). Include `- Parameters:`, `- Returns:` and `- Throws:` sections when applicable. *(Disable via `public_doc` toggle for teams not requiring it.)*

## Logging

lint: no_print

Log through `Logger` (OSLog), one per type, `static let`. Never `print`, `debugPrint`, `dump`, `NSLog`, `os_log`.

```swift
private static let logger: Logger = .init(subsystem: "app", category: "sync")

Self.logger.error("Sync failed: \(error)")   // ✅
print("Sync failed")                          // ❌
```

## File header

lint: file_header

Keep default Xcode header: filename, project name, blank line, then `Created by` + author + date (`DD/MM/YYYY`). Nothing else.

```swift
//
//  File.swift
//  ProjectName
//
//  Created by Benjamin Pisano on 20/05/2026.
//
```

## Multi-line declarations

lint: multiline_parameters, multiline_parameters_brackets, multiline_arguments, multiline_arguments_brackets, multiline_condition_break, trailing_comma

When single function call or declaration span multiple lines, break after opening parenthesis and before closing parenthesis. Indent inner lines one tab (4 spaces). No trailing commas.

```swift
func doSomething(
    with parameter: SomeType,
    and anotherParameter: AnotherType
) -> ReturnType {
    /* ... */
}
```

Same for multi-line `if let` / `guard let`:

```swift
guard
    let first = items.first,
    let second = items.dropFirst().first
else {
    return
}

if
    let first = items.first,
    let second = items.dropFirst().first
{
    /* ... */
}
```

## Pattern matching

lint: pattern_matching_keywords

Bind with `case let` once on left, not `let` on each value.

```swift
case let .example(a, b):   // ✅
case .example(let a, let b): // ❌
```