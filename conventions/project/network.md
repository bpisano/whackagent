# Project — Network

> whackagent convention module · verifier: **conventions**. Trait `network`: the project talks to a remote service over the network.

## Rules

- **One client per API.** Each remote API behind one client type, behind an interface. Base URL, auth, headers, decoding live there once. No ad-hoc request built at a call site.
- **Wire types stay in the client.** Response DTOs decoded and mapped to domain models inside the client. Callers never see raw JSON, status codes or transport types.
- **Typed errors.** Client returns its own error type: offline, timeout, unauthorized, not found, server, decoding. Callers branch on cases, never on status codes or message strings.
- **Timeouts on every request.** Explicit, sane default; no infinite wait.
- **Retries with backoff.** Only idempotent requests, only transient errors (timeout, 5xx, connection lost). Exponential backoff with jitter, bounded attempts. Never retry 4xx.
- **Cancellable.** Request cancelled when its caller ends.
- **Offline is its own case.** No connection → a dedicated error case; callers tell it apart from a failure.

## Review checklist (architecture category)

- Requests built only inside the API's client.
- No DTO, status code or transport error outside the client.
- Errors typed; no match on codes or strings at call sites.
- Every request has a timeout.
- Retries: idempotent + transient only, backoff, bounded.
- Requests cancelled with their caller.
- Offline a distinct error case, not a generic failure.
