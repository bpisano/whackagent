---
issue: 54
status: to-close
wiki: [[skills]]
note: Grilled 2026-12-03. Agents dodge file length limits by moving extensions to another file.
created: 2026-12-03
---

## Context / Decisions

> sur les linter, j'ai mis des limites de ligne par fichier. Parfois les agents essayent de contourner en mettant des extensions dans un autre fichier. Le soucis c'est que cette règle est là pour indiquer à l'agent qu'il y a surement un problème de conception. Un fichier trop gros, c'est probablement trop de responsabilité dans un seul truc. Il faut split de manière intelligente mais se poser la question de l'architecture avant tout sur cette regle

- Size limits (file length, type body length, function length, any stack) = a design signal: too many responsibilities in one thing.
- Implementer, any size limit hit: list the type's responsibilities first, move one or more out into their own types, placed per the architecture module, and name the split in its receipt. Never: an extension of the same type moved to another file, a size-based split (`Foo+Part2`, `FooHelpers`). The right split changes a layer or a public API → `BLOCKED:` with the proposed split.
- Verifier: 🔴 `structure` for an extension of a type moved to a new file with no new responsibility, or a size-based split. Autofix applies the implementer rule. Allowed extensions stay allowed: protocol conformance, extension of another module's type.
- Rule lives once (lint reference or the implementer agent, whichever owns size limits); verifier cites it.

## Acceptance criteria

- Implementer handed a type over its file length limit: the fix creates a new type with its own responsibility (named in the receipt), never `extension <SameType>` in a new file.
- Diff with `extension Foo` moved to `Foo+More.swift` and nothing else changed → verifier 🔴 `structure`, naming the rule.
- Diff adding a protocol conformance extension in its own file → no finding.
- `scripts/lint-skills` green, budgets kept.

## Implementation

- Rule once in `reference/lint.md` → new **Size limits** (linter owns the limits): design signal, list responsibilities, move one out into its own type per architecture module, receipt names it; layer / public API change → `BLOCKED:` with the split; never same-type extension moved, never size-based split; conformance + other-module extensions allowed.
- `agents/wa-implementer.md` Build step cites it. Three lines shortened to stay at 800 words.
- `agents/wa-verifier.md` `structure` lens: size-limit dodge → 🔴, cites it.
- Proof: lint-skills, clippy, cargo build, cargo test green.
- `conventions/swift/architecture-{global,app,package}.md`: extension files only for a protocol conformance or another module's type (review autofix).
- main merged into the branch first (grill base lacked `tui/`).

## Review

- validation 2026-12-03, round 1: 🔴 rule unreachable (agents got no path to lint.md) · 🟠 Swift architecture modules still allowed `<Type>Extension.swift` for any extension · 🟡 "Not proof" and "improvised" lost in budget cuts · 🟡 "any stack" unclear.
- Autofix: both agents cite `${CLAUDE_PLUGIN_ROOT}/reference/lint.md` → Size limits; verifier lens excludes conformance / other-module extensions; architecture-global/app/package allow extension files only for conformance or another module's type; wording restored. Round 2: clean, 4 lenses.

## Verification

manual validation — not run by agent (verify.mode off). Build + lint-skills = proof.

## Feedback
