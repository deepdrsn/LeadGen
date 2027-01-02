# LeadGen Architecture

## Current system

```text
Browser: React 18 + TypeScript + Vite
   | same-origin development proxy or configured API base URL
   v
Rust + Axum REST API
   |-- public registration/login/recovery/health routes
   |-- protected user routes (Bearer session)
   |-- role-protected admin routes
   |-- scheduled discovery worker
   |
   +-- central SQLite registry: accounts, roles, sessions, auth failures
   +-- separate hashed SQLite database per account:
       leads, clients, settings/profile, resumes, applications,
       application_events, opportunity metadata and duplicate review
   +-- permitted public RSS/API sources (only when enabled)
```

## Backend responsibilities

- `backend/src/main.rs`: environment configuration, database startup, CORS, tracing, listener, worker.
- `backend/src/api.rs`: public, protected, and admin routes; request validation and response handling.
- `backend/src/auth.rs`: PBKDF2-HMAC-SHA256 password hashes, bearer-session lifecycle, and account-scoped attempt throttling.
- `backend/src/db.rs`: repeatable schema initialization, legacy compatibility, connection cache/retirement, and per-user SQL operations.
- `backend/src/hunt.rs`: profile/resume handling, opportunity normalization, template assistance, and discovery helpers.
- `backend/src/matching.rs`: weighted explainable production score plus evaluation matchers and skill-gap functions.
- `backend/src/scraper/`: automated-source allowlist and parsers for permitted RSS/API sources.

## Frontend responsibilities

- `frontend/src/api.ts`: JSON/multipart API client and local bearer token handling.
- `frontend/src/App.tsx`: routes and authenticated application shell.
- `frontend/src/pages/`: login, dashboard, Discover, Leads, Applications, Clients, Settings, and admin UI.
- `frontend/src/components/`: shared dialogs, navigation, controls, feedback, and layout.
- `frontend/src/lib/`: shared formatting and UI helpers.

## Data model and initialization

The central registry stores account identity, password hashes, role, persistent session records, and authentication-failure records. Each registered account receives a separate database named from a one-way hash of its username. The directory is derived from `DATABASE_PATH`, so all account databases must be on the same persistent volume as the registry.

Current per-user tables include leads, clients, settings, resumes, applications, `application_events`, opportunity metadata, and duplicate-review records, with indexes and foreign keys. Profile fields and preferences are primarily key/value settings rather than normalized profile entities.

`Db::new` creates missing tables/indexes in a transaction and performs supported compatibility upgrades. Fresh database initialization is tested. Existing legacy-database compatibility is retained for local data; it is not a separate versioned migration framework. `application_events` backfills one current-state event for an old application, not its unknown historical transitions. Empty legacy contract tables can be removed; a nonempty one requires review and stops startup.

## Authentication boundaries

- Public: health, registration, login, password recovery, and authentication status/logout flows.
- Authenticated: candidate data and business workflows. Middleware resolves the bearer session and injects the matching per-user database.
- Admin-only: user listing, role update, and account deletion, with a last-admin safeguard.

Passwords are hashed; bearer tokens and recovery hashes are stored in SQLite. User business records are isolated by per-user database. SQLite files and stored provider configuration are not application-encrypted at rest.

## Recommendation algorithm

The production `WeightedExplainableMatcher` returns a deterministic 0–100 profile-fit score and explanation. Skill overlap is canonicalized and can be full or partial; location/remote fit, configured employment/category preferences, and posting recency contribute. The weighting adjusts when profile factors are enabled. Experience/education are an opt-in experimental path, not part of normal production scoring. `KeywordBaselineMatcher` and `HybridSemanticMatcher` are comparison/evaluation implementations, not the production queue scorer.

Scores are heuristics. The checked labelled fixture is synthetic and does not establish accuracy on real listings or hiring outcomes.

## External boundaries

Automatic discovery is allowlisted to Indeed RSS, Remotive API, We Work Remotely RSS, and RemoteOK API. Other sources are not automatically fetched. The worker is enabled per account, observes the saved interval, and checks for due work on a 30-second loop. Listing freshness/verification labels describe stored metadata, not guaranteed live availability.

Application drafts are editable templates; users must review and submit externally themselves. No automatic application submission is implemented.
