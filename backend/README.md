# LeadGen Backend

Rust/Axum REST API for the LeadGen academic prototype.

## Run safely

See the root [SETUP.md](../SETUP.md) for loopback-only local instructions using a fresh temporary database. The default database path is `leadgen.db` in the backend working directory; startup initializes/upgrades that file. Do not use the default blindly if an existing file may contain data.

## Environment

| Variable | Default | Description |
|---|---|---|
| `DATABASE_PATH` | `leadgen.db` | Central account registry path. Hashed per-user SQLite files are created beside it. |
| `BIND` | value derived from `PORT`, else `0.0.0.0:8080` | Listener address; takes precedence over `PORT`. |
| `PORT` | `8080` | Used when `BIND` is unset. |
| `CORS_ORIGIN` | any origin if unset/blank | Comma-separated exact allowed origins; configure explicitly when hosted. |
| `LEADGEN_ADMIN_USER` | unset | Promote this existing account only when the registry has no administrator. |

Rust does not automatically load `.env`; configure the process environment or host settings. Do not store secrets in source control.

## Database initialization

The registry and each user database are initialized from the current schema in transactions. Per-user data includes leads, clients, profile/settings, resumes, applications, `application_events`, opportunity metadata, duplicate records, and indexes/relationships. Tests cover fresh repeatable initialization and application event history.

Compatibility code remains for older local development databases (additive schema changes, safe per-user filename copying/verification, and guarded legacy-table handling). It is not required for a clean database, but do not remove it without reviewing the data it protects. A nonempty obsolete contracts table stops startup for review. Existing databases have not been opened or migrated by Milestone 5.

## Discovery

The worker checks each account every 30 seconds. When enabled and due, it honors the configured minimum interval (10 minutes), source selection, and keyword settings. Automated access is allowlisted to Indeed RSS, Remotive API, We Work Remotely RSS, and RemoteOK API. Other services are not automatically fetched. Live source reliability was not verified.

## Tests

```powershell
cargo check
cargo test
```

Tests use temporary databases and fixtures; do not run the backend against the default local database as a substitute for tests.
