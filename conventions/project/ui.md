# Project — UI

> whackagent convention module · verifier: **conventions**. Trait `ui`: the project draws a user interface (screens, views, terminal UI). Any platform; `language/<lang>/ui.md` says how.

Each bullet = one check on a diff: pass, or a finding.

- **Token**: named design value (color, spacing, typography, icon).
- **Primitive**: design-system component (button, field, badge). Knows no domain type.
- **Domain component**: built from primitives, shows one domain thing (`MessageRow`).
- **Screen**: one place the user navigates to. Assembles domain components.

## Design system (style category)

- **No literal value in a screen or a component.** Colors, spacing, typography, icons come from tokens. Hex, RGB, raw size, font name, icon path outside the design system = finding.
- **Exempt**: zero, and the platform's role-named semantic values (label, background, primary, secondary, text styles). They act as tokens. A named hue (`red`, `systemBlue`) = finding.
- **Tokens named by role, never by value**: `accent`, `danger`, `spacing.m`. Never `blue`, `gray2`, `sixteen`.
- **New value → new token** in the design system, then used. Never a one-off literal.
- Tokens and primitives live in one design-system folder.

## Components (structure category)

- **One component per file** (→ principles → Single responsibility, small files). Two components in one file = finding.
- **Layers point down**: primitives → domain components → screens. A primitive using a domain type, or a component using a screen = finding.
- **A screen assembles, never draws.** Screen = components + layout (stacks, grids, spacing tokens) + event wiring. Color, font, border, shape, shadow set in a screen = finding: move it into a component.
- **Used twice → extracted** (→ principles → DRY). Same UI block in two places = finding.

## Composition (structure category)

- **No inheritance between components** (→ principles → Composition over inheritance). Subclassing one of your components = finding. Only exception: the framework's own base view type when the platform requires it.
- **Variants by parameter or style.** One component + a parameter (`variant: primary`) or a style. One copied component per variant (`PrimaryButton`, `SecondaryButton` with the same body) = finding.
- **Data in, events out.** A component gets what it shows as inputs and reports user actions through callbacks. A component that fetches data, reads a store, or navigates = finding.
- **State lifted.** State lives in the highest owner that needs it (screen, view model, store). A component keeps only ephemeral UI state: focus, hover, expanded, text being typed. Same state held in two components = finding.
- **Pure components.** Same inputs → same output. Rendering with a side effect (network, disk, timer, global write, clock or random read) = finding.

## Self-documenting code (style category)

- **Components named by what they show or do**: `UnreadBadge`, `SendButton`. Never by look or place: `RedCircle`, `TopView`, `Container2`.
- **Callbacks named by the user action**: `onSend`, `onSelect(message)`. Never `onClick2`, `callback`, `action`.
- **No comment paraphrasing code** (→ principles → Self-documenting code): `// title label` above the title = finding.

## States (correctness category)

- **Every screen showing loaded or listed data designs empty, loading and error.** One missing = finding.
- **Empty** says why it is empty and what to do next. Blank area = finding.
- **Error** says what failed and offers retry when one exists. Raw error text or blank screen = finding.
- **Each state reachable without the backend**: preview, story or test per state (language module says which).
