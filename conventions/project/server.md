# Project — Server

> whackagent convention module · verifier: **conventions**. Trait `server`: the project serves requests (API, backend, daemon).

## Rules

- **Thin handlers.** Endpoint parses, validates, calls a service, maps the result. Business logic in services, testable without HTTP.
- **Validate at the edge.** Every input (body, params, query, headers) decoded into a typed value and validated before logic runs. Invalid → `400`/`422`, never a crash or a `500`.
- **One error shape.** Every error response uses the same body (e.g. `code`, `message`, optional details). Domain errors mapped to status + shape in one place.
- **No internals in errors.** No stack trace, SQL, file path or driver message in a response.
- **Consistent endpoints.** Naming, versioning, pagination, auth follow the existing routes. Status codes mean what HTTP says.
- **Config from env.** Ports, URLs, credentials, flags read from environment or a config file at startup, validated once, into a typed config. No hardcoded host or port.
- **No secret in code.** No key, password, token in source, tests or committed config. Never logged.
- **Auth checked per route.** Each endpoint declares its access; default denies.
- **Idempotent where retried.** Writes a client may retry accept an idempotency key or are safe to repeat.
- **Graceful shutdown.** In-flight requests finish, resources close on stop signal.

## Review checklist (architecture category)

- Handler holds no business logic.
- New input validated and typed before use; bad input → 4xx.
- Errors use the shared shape; mapping in one place.
- No internal detail in any response.
- New endpoint matches existing naming, versioning, auth.
- Config read from env / config file, validated at startup.
- No secret in source, tests, committed config or logs.
- Route access declared; nothing open by default.
- Retried write takes an idempotency key or is safe to repeat.
- Stop signal lets in-flight requests finish and closes resources.
