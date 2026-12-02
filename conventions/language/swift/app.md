# Swift — App (iOS)

> whackagent convention module · verifier: **conventions**. Trait `app` in Swift: `project/app.md` layers + file tree, named for an iOS app.

## Layers

arch: view_model_is_protocol, ui_view_model_conforms, ui_view_model_observable, view_model_has_mock, store_main_actor_observable, view_generic_over_view_model, view_no_store_access, coordinator_is_view

Strict four-layer architecture:

```
Coordinator (View struct: navigation + composition + child injection)
   → ViewModel (protocol FooViewModel + @Observable UIFooViewModel + MockFooViewModel; view generic over the protocol)
      → Store (@MainActor @Observable; state + business logic; shared singleton or per-instance)
         → View (generic over its ViewModel; UI only; talks up via .onX callback modifiers)
```

No Combine. Store→view-model propagation use `Observations` / `AsyncStream`.

## File tree

arch: no_type_bucket, extension_folder

Each feature own folder hold all it need (coordinator/view, its `ViewModels/` trio, `Components/`, own `Models/`). **Never** collect in global `Models/`, `Networking/`, or `Persistence/` bucket.

```
<App>/
├── <App>App.swift
├── Coordinators/<Feature>/{<Feature>Coordinator, <Feature>Route, Models/, Components/, ViewModels/…}
├── Core/                              # cross-cutting infra + shared state
│   ├── AppState/
│   ├── Navigation/{Route,Router}.swift
│   ├── Stores/<Domain>/<Domain>Store.swift
│   └── <ClientName>/{<ClientName>.swift, DTO/, Requests/}
├── UI/
│   ├── Views/<Feature>/{<Feature>View, Models/, Components/, ViewModels/…}
│   └── Components/  ButtonStyles/  LabelStyles/  ViewModifiers/
├── Resources/{Assets.xcassets, Localizable.xcstrings}
└── Utils/Extensions/<Type>Extension.swift
```

## Review checklist (architecture category — Swift app)

> Agnostic checks (feature folders, layer boundaries) live in `project/app.md`. Below = Swift-specific only.

- **Feature folders**: sub-folders `ViewModels/`, `Components/`, `Models/`. Shared domain models from the client's `DTO/` or a shared package — not a `Core/Domain/` folder.
- **Extensions**: one file per extended type, `<Type>Extension.swift`, in `Utils/Extensions/`.
- **Naming non-negotiable**: `FooCoordinator`, `FooViewModel` (protocol), `UIFooViewModel` (impl), `MockFooViewModel`, `FooStore`, `FooRoute`, `FooView<ViewModel: FooViewModel>`.
