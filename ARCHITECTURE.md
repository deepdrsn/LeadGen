# LeadGen Architecture

## 1. System overview

LeadGen is a three-part application:

- React/TypeScript frontend.
- Rust/Axum REST backend.
- SQLite persistence.

The application remains a full-stack career opportunity platform; no blockchain or escrow component is part of the current architecture.

## 2. Current architecture

```text
Browser
  |
  | HTTP / Bearer token
  v
Vite frontend / React
  |
  | REST JSON
  v
Axum API
  |\
  | auth middleware
  | resolve bearer token -> username
  v
Per-user Db
  |
  v
SQLite: leadgen.db + user_<username>.db

Axum background worker
  |
  v
Public RSS/APIs/manual sources
```

## 3. Backend modules

### `main.rs`

- Initializes tracing and environment variables.
- Creates the central SQLite database.
- Sets the per-user database directory.
- Starts the auto-discovery worker.
- Configures CORS and TraceLayer.
- Starts Axum.

### `api.rs`

- Defines public/protected routing.
- Implements bearer authentication middleware.
- Handles registration/login/logout/status.
- Handles leads, applications, clients, settings, profile, LinkedIn, scraping, and stats.

### `auth.rs`

- Generates password PBKDF2 hashes.
- Generates and validates SQLite-backed bearer sessions.
- Binds sessions to usernames.

### `db.rs`

- Initializes SQLite tables.
- Executes migrations.
- Stores account registry users.
- Creates and caches per-user database connections.
- Implements lead/client/application/profile/settings queries.

### `hunt.rs`

- Stores profile settings.
- Computes deterministic 0–100 profile-fit scores: skills (75 points), location (15), and posting recency (10).
- Explains matches with matched/missing skills and location/recency signals.
- Generates template proposal, LinkedIn, and email outreach.
- Contains LinkedIn OAuth helper functions.

### `scraper/`

- Source-specific public data collection and parsing.
- Shared HTTP client and text/keyword helpers.

## 4. Frontend modules

- `App.tsx`: authentication gate, routes, session and toast providers.
- `api.ts`: centralized fetch/auth and API methods.
- `session.tsx`: username context.
- `pages/`: dashboard, leads, applications, discovery, clients, settings, login, LinkedIn callback.
- `components/`: layout and reusable UI.
- `lib/`: formatting, assistant behavior, and shared frontend utilities.

## 5. Current database model

Central database:

- `users`: username, password hash, creation time.

Per-user database:

- `leads`
- `clients`
- `settings`
- `applications`
- `resumes`
- `opportunity_metadata`
- `opportunity_duplicates`

Main lead fields include source, title, description, URL, budget, location, technologies, client name, status, score, queue state, notes, and posting/creation dates.

Main application fields include status, application/reply/interview/offer/hire dates, company/contact, next-scheduled date, follow-up count, and notes.

Profile data is stored as key/value settings rather than normalized profile entities.

## 6. Revised target architecture

```text
Frontend
  - Auth and profile
  - Resume management
  - Opportunity discovery
  - Recommendation explanation
  - Skill-gap view
  - Application tracker
  - Analytics
  - Optional admin console

Backend
  - Auth and authorization
  - Profile/resume service
  - Resume parsing
  - Opportunity import/source service
  - Duplicate detection
  - Freshness verification
  - Matching engine
  - Skill-gap engine
  - Optional AI assistance
  - Application tracking
  - Analytics
  - Admin operations

SQLite
  - users and roles
  - candidate profiles
  - resumes and resume skills
  - skills
  - opportunities
  - sources
  - opportunity skills
  - recommendations
  - duplicate relationships
  - applications
  - reminders/documents
  - feedback
```

## 7. Recommended module boundaries

### `auth`

- Registration, login, logout, password recovery, sessions, roles.

### `profiles`

- Professional profile, education, experience, certifications, preferences.

### `resumes`

- Upload validation, secure storage, parsing, extraction review.

### `opportunities`

- Opportunity CRUD, source metadata, import, manual submission, filtering.

### `matching`

- Pure weighted matching engine plus optional semantic engine behind a shared interface.

### `duplicates`

- Normalization and similarity functions, candidate relationship records, review workflow.

### `applications`

- Status lifecycle, follow-ups, interview dates, documents, outcome.

### `analytics`

- Read-only aggregations over real application/opportunity data.

### `admin`

- Roles and user/source/opportunity management.

## 8. Authentication and trust boundaries

- Public: health and account login/registration only.
- Protected: all candidate private data and operations.
- Administrative: future role-gated routes.
- User isolation: per-user SQLite database or a shared database with strict tenant and authorization constraints.
- AI: optional, with candidate/opportunity data sent only with explicit configuration and no hidden fabricated profile fields.

## 9. Matching engine design

The current pure Rust keyword scorer accepts a candidate profile and opportunity. Its score is rebuilt from the inputs each time: up to 75 points for skill overlap, 15 for location, and 10 for posting within the last 14 days. Listing completeness and budget are not match factors. Skill matches use word boundaries, and future posting dates do not receive freshness points.

The scorer and explanation currently return:

- Numeric score.
- Matched skills.
- Missing skills.
- Boolean location and recency matches.

Partial-skill aliases, experience/education weighting, employment preferences, and curated recommendation evaluation remain future work. Keep keyword and semantic implementations behind a shared interface if semantic matching is later added.

## 10. Legacy schema migration

Existing databases drop the legacy `contracts` table when it is empty. If it contains records, startup stops and requires export/review rather than deleting them. The migration preserves leads, clients, applications, and other career data. It removes blockchain-oriented terms only from the untouched seeded default keyword string; customized search terms are retained.

