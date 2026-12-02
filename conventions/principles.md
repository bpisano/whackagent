# Principles

> whackagent convention module · verifier: **conventions**. Every project, any language. Trait modules (`project/<trait>.md`) carry structure: layers, file tree. Language modules (`language/<lang>/`) say how to write it.

Architecture here = how feature **decomposed, made testable, kept modular** — not how code reads (that language modules).

## YAGNI · SOLID · DRY

- **YAGNI** — build what task need now, nothing speculative. No hook/param/interface/config with single caller and no near-term second use. Add generality when second real case arrive, not before.
- **SOLID** —
  - *Single responsibility*: one type, one reason to change. Type that fetch *and* parse *and* render = three types.
  - *Open/closed*: extend via new implementing types, not by growing `switch` case-by-case.
  - *Liskov*: implementations honor interface contract — no surprise crashes or no-ops.
  - *Interface segregation*: small focused interfaces over one fat interface; client depend only on what it use.
  - *Dependency inversion*: depend on abstractions (protocol, interface, trait), never concretions.
- **DRY** — no duplicated or re-implemented logic. Same block copy-pasted across files, or re-implementation of something already in codebase → factor it, reuse it.

## Design principles

arch: no_class_inheritance, error_is_enum

- **Composition over inheritance.** No class inheritance for domain logic. Data = value types, immutable by default; shared mutable state = isolated owner (actor, store), not base class. Dependencies = fields, injected — never inherited.
- **Abstraction-driven boundaries (dependency inversion).** Depend on interface, never concrete type. Hold collaborators by their interface; inject concrete impl through constructor. This what make things swappable + testable (fakes).
- **Interface + value types over enum when cases not fixed.** Enum / union only for fixed, closed one-of (domain values, events, errors — each case carry own data). When set open/extensible, or each case own its creation/logic, model as interface with implementing types.
- **Constructor injection.** Every dependency required or defaulted in constructor. No service locators, no global singletons for logic. Complex construction → factory.
- **Errors as sum types.** Typed error enum / tagged union over exceptions-as-control-flow, codes, sentinels.
- **Single responsibility, small files.** One type, one reason to change; files stay small + focused. One primary type per file.
- **Self-documenting code.** Names say what; comment only non-obvious *why*.
- **Testability by design.** Interface boundaries + constructor DI make fakes trivial. Type hard to test = design wrong.

## Review checklist (architecture category)

- **YAGNI**: no speculative abstraction/param/interface with single caller and no near-term use.
- **DRY**: no duplicated logic; no re-implementation of something already in codebase.
- **Single responsibility**: no type doing several unrelated jobs; small, focused units.
- **Composition, not inheritance**: no domain class inheritance; value types + isolated state, deps injected.
- **Abstraction-driven**: collaborators depended on via interface, injected through constructor — not concrete instantiation inside.
- **Enum vs interface + types**: enum only for fixed closed sets; open/extensible or self-creating cases → interface + types.
- **Testability**: every unit reachable with fakes through its constructor; anything hard to test = design finding.
