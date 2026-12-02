# Swift — Library (package)

> whackagent convention module · verifier: **conventions**. Trait `library` in Swift: `project/library.md` rules, named for a SwiftPM package.

## Rules (file tree / targets)

arch: no_type_bucket, no_flat_target, tests_mirror_sources, extension_folder

- **No type buckets.** No top-level `Models/`, `Services/`, `Extensions/`, `Helpers/` under `Sources/<Target>/`.
- **No flat target.** Pile of files directly under `Sources/<Target>/` = finding.
- **Targets = independent responsibilities.** One SwiftPM target per independent concern; target dependencies point one direction.
- **`public` intentional.** Only `public` what consumers need; rest stay `internal`.
- **Tests mirror source tree.** `Tests/<Target>Tests/` follow same folder structure as `Sources/<Target>/`.
- **Extensions**: one file per extended type, `<Type>Extension.swift`, in `Extensions/` folder local to feature needing it — or shared `Extensions/` only when truly cross-cutting.

## Example layout

```
Sources/<Target>/
├── <Domain>/                     # one folder per domain/feature
│   ├── <Domain>.swift
│   ├── Models/                   # domain-local value types
│   └── Internal/                 # implementation detail, kept internal
├── <OtherDomain>/
│   └── …
├── Networking/                   # a cohesive subsystem, only if it earns its place
│   ├── Client.swift
│   ├── DTO/
│   └── Requests/
└── Extensions/<Type>Extension.swift   # only genuinely cross-cutting ones
Tests/<Target>Tests/              # mirrors Sources/<Target>/
└── <Domain>/<Domain>Tests.swift
```
