# Swift — UI

> whackagent convention module · verifier: **conventions**. Trait `ui` in Swift: SwiftUI views. Rules in `project/ui.md`; here, how in SwiftUI.

## Design system

Tokens = static members on the SwiftUI type they feed, so call sites read dotted: `.foregroundStyle(.accent)`, `.padding(.spacingM)`, `.font(.title)`.

```swift
extension CGFloat {
    static let spacingM: Self = 12
}
```

- Colors in the asset catalog, named by role, used through Xcode's generated symbols: `Color(.accent)`, `.foregroundStyle(.accent)`. Never `Color("Accent")`. Icons = SF Symbol names behind one enum, never string literals in views.
- System semantic values (`.primary`, `.secondary`, `.body`, `.headline`) act as tokens. Named hues (`.red`, `.blue`) don't.
- Primitives = views and styles (`ButtonStyle`, `LabelStyle`) in the design-system folder.

## View structure

View = Swift type — general member order still apply: `static` constants top, methods bottom. Only instance stored properties use property-wrapper order below:

1. `let` constants
2. `@State`
3. `@FocusState`
4. `@Binding`
5. `@Environment` (system-provided first, then custom)

```swift
struct ProfileView: View {
    private static let maxTitleLines: Int = 2

    private let title: String

    @State private var isExpanded: Bool = false

    @Binding private var selection: Item?

    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.theme) private var theme

    var body: some View {
        /* ... */
    }
}
```

Component in its own file even if private to its parent. No nested view types.

## Data in, events out

- Inputs = `let` properties, or a private `var` set by a modifier method. User actions = closures named by the action: `let onSend: () -> Void`.
- `@Binding` only for a value the parent owns and the component edits (text, toggle).
- `@State` only for ephemeral UI state. Domain state lives in the view model or store, never in a component's `@State`.

## View init

Make init pretty, match SwiftUI built-ins. Hide primary param behind label-less first arg.

```swift
struct ProfileView: View {
    private let title: String

    init(_ title: String) {
        self.title = title
    }
}
```

## Modifier-style customization

Variants and optional props through view-modifier methods or a custom style, not init params. Give default value when possible.

```swift
struct ProfileView: View {
    let title: String

    private var isHighlighted: Bool = false

    var body: some View {
        Text(title)
            .foregroundStyle(isHighlighted ? .primary : .secondary)
    }
}

extension ProfileView {
    func highlighted(_ isHighlighted: Bool = true) -> Self {
        var copy: Self = self
        copy.isHighlighted = isHighlighted
        return copy
    }
}
```

## Custom styles expose a static accessor

lint: style_dotted_accessor

Every custom style type (`ButtonStyle`, `LabelStyle`, `ToggleStyle`, …) **must** ship convenience extension on its protocol constrained to `Self == TheStyle`, so call sites use dotted form. Style without this extension = incomplete.

```swift
private struct PrimaryButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { /* ... */ }
}

extension ButtonStyle where Self == PrimaryButtonStyle {
    static var primary: Self {
        .init()
    }

    // with parameters, expose a func instead:
    // static func primary(_ variant: Variant = .filled) -> Self { .init(variant: variant) }
}
```

```swift
Button("Save") { save() }
    .buttonStyle(.primary)             // ✅ dotted accessor
    .buttonStyle(PrimaryButtonStyle()) // ❌ bare initializer
```

## Accessibility identifiers (targetable UI)

lint: accessibility_id_constant

Every **interactive** or **asserted** element carries a stable `.accessibilityIdentifier(_:)` — buttons, text fields, toggles, tappable rows, and any view a test or the runtime check must find or assert on. `wa-implementer` drives the built app by the accessibility tree; without identifiers it falls back to raw coordinates — brittle, breaks on layout change. Missing identifier on an interactive element = style finding.

Rules:
- Identifier is **stable and semantic**, not positional: `"login.submitButton"`, not `"button2"`. Namespace by screen/feature.
- Set on the interactive view itself, not a wrapping container.
- Purely decorative / non-interactive views (spacers, background shapes, static labels nothing asserts) do **not** need one — YAGNI.
- Define identifiers as constants, not scattered string literals, so view and test/verify reference the same source.

```swift
Button("Sign in") { submit() }
    .accessibilityIdentifier("login.submitButton")

TextField("Email", text: $email)
    .accessibilityIdentifier("login.emailField")
```

## Previews

lint: view_has_preview

Every View has `#Preview` in its file. Multiple states → one preview per state: a screen previews content, empty, loading, error with a mock view model.

```swift
struct Badge: View {
    var isSelected: Bool = false
    /* ... */
}

#Preview("Selected") {
    Badge(isSelected: true)
}

#Preview("Deselected") {
    Badge(isSelected: false)
}
```