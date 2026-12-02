# Project — Network

> whackagent convention module · verifier: **conventions**. Trait `network`: the project talks to a remote service over the network.

## Rules

- **One client per API.** Each remote API behind one client type, behind an interface. Base URL, auth, headers, decoding live there once. No ad-hoc request built at a call site.
- **Wire types stay in the client.** Response DTOs decoded and mapped to domain models inside the client. Callers never see raw JSON, status codes or transport types.
- **Typed errors.** Client returns its own error type: offline, timeout, unauthorized, not found, server, decoding. Callers branch on cases, never on status codes or message strings.
- **Timeouts on every request.** Explicit, sane default; no infinite wait.
- **Retries with backoff.** Only idempotent requests, only transient errors (timeout, 5xx, connection lost). Exponential backoff with jitter, bounded attempts. Never retry 4xx.
- **Cancellable.** Request tied to its caller's lifetime; leaving the screen or task cancels it.
- **Offline is a state.** No connection → a typed error the UI shows as offline, with retry. Cached data shown when the project keeps some.
- **No secret in code.** Keys and tokens from config, keychain or env. Never logged.
- **Fake behind the interface.** Tests and previews run on a fake client, no network.

## Review checklist (architecture category)

- Requests built only inside the API's client.
- No DTO, status code or transport error outside the client.
- Errors typed; no match on codes or strings at call sites.
- Every request has a timeout.
- Retries: idempotent + transient only, backoff, bounded.
- Requests cancelled with their caller.
- Offline handled as a state, not a generic failure.
- No key or token in source or logs.
- Logic tested with a fake client.
