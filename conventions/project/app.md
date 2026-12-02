# Project — App

> whackagent convention module · verifier: **conventions**. Trait `app`: an app the user installs and runs (iOS, Android, desktop). Layers + file tree, any language; `language/<lang>/app.md` names them.

## Layers

Strict layers, one job each:

```
Navigation (composition + child injection)
   → View model (presentation state, behind an interface + a mock)
      → Store (state + business logic)
         → View (UI only; talks up via callbacks)
```

- **Views UI only.** Render state, send events up. No business logic, no store access.
- **Business logic in stores.** View models bridge store to view.
- **View model behind an interface, with a mock.** Previews and tests run without the real store.
- **One-way flow.** State down, events up.

## File tree — group by feature, never by type

- Each feature folder own what it need: screen, its view models, components, local models.
- **Never** global `Models/`, `Services/`, `Networking/`, `Persistence/` buckets for features.
- Cross-cutting infra + shared state in one core folder. Shared UI components in one UI folder.
- **No flat tree.** Feature folders get sub-folders as they grow.

## Review checklist (architecture category)

- **No flat tree.** Pile of files at target root = finding.
- **Group by feature, not by type.** No global buckets for app features.
- **Feature-local models** live in that feature's folder. Shared domain models from the API client or a shared package.
- **Layer boundaries respected**: views UI only, talk up via callbacks; business logic in stores; view models bridge.
