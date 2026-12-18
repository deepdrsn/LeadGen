# LeadGen Developer Handoff

## A. Project overview

**Project name:** LeadGen

**Full title:** An Intelligent Career Opportunity Discovery, Recommendation and Management System

**Academic context:** Tribhuvan University, BCA 8th semester, final-year project (6 credit hours).

LeadGen helps job seekers, students, graduates, remote workers and freelancers discover opportunities, compare them against a candidate profile, identify skill gaps and track applications. It combines lead/client management with opportunity discovery, explainable recommendation scoring, resume review and application history.

The target users are individual candidates and a project-level administrator. The system is not simply a job-listing aggregator: it ranks listings, explains matched and missing skills, generates grounded application drafts and records application progress.

Core completed areas include account authentication, isolated per-user databases, candidate profiles, PDF/DOCX resume extraction with review confirmation, permitted public-feed discovery, manual URL imports, duplicate and freshness controls, explainable recommendations, skill-gap roadmaps, application tracking, client conversion and dashboard statistics.

## B. Technology stack

- **Rust:** Backend implementation language.
- **Axum 0.7:** HTTP routing, middleware, authentication, JSON, multipart uploads and protected endpoints.
- **SQLite via rusqlite:** Central account/session database plus one isolated SQLite database per registered candidate.
- **React 18:** Frontend component and state framework.
- **TypeScript:** Typed frontend API and UI models.
- **Vite 6:** Frontend development server and production bundling.
- **Tailwind CSS 4:** Application styling.
- **React Router 6:** Frontend routes.
- **reqwest:** HTTP clients for public opportunity feeds and optional LinkedIn/OpenAI-compatible integration.
- **rss:** Public RSS parsing.
- **pdf-extract / zip / quick-xml:** PDF and DOCX resume extraction.
- **ring:** Password hashing support and SHA-256-based user database filenames.
- **Vitest and Testing Library:** Frontend tests.
- **Tokio:** Backend async runtime and background discovery worker.

## C. Architecture

```mermaid
flowchart LR
    Browser["React / TypeScript UI"] -->|"HTTP + Bearer token"| Axum["Rust / Axum API"]
    Axum --> Auth["Session and role middleware"]
    Auth --> Central["Central SQLite: users, sessions, auth limits"]
    Auth --> UserDB["Per-user SQLite: leads, resumes, applications, settings"]
    Axum --> Matcher["Weighted recommendation and skill-gap engine"]
    Axum --> Sources["RSS / public APIs / manual import"]
    Axum --> Integrations["LinkedIn OAuth / optional AI-compatible draft endpoint"]
```

The frontend uses route-level pages for login, dashboard, leads, discovery, applications, clients and settings. API calls are in `frontend/src/api.ts`, with typed models in `frontend/src/types.ts`.

The backend has one public router for health, registration and login, one protected router for candidate operations and one admin-only router for user management. Authentication middleware validates a bearer session and injects the matching user's isolated `Db`.

The central database contains account registry, sessions and authentication failure records. Business data belongs in an opaque hashed per-user database. The database directory is derived from `DATABASE_PATH`; the default main database is `leadgen.db`.

## D. Main system workflows

1. **Registration and login:** Register or log in through `/register` and `/login`. Passwords are hashed; successful authentication creates a persistent opaque session. Password changes and recovery rotate sessions. Account failures use a persistent sliding window.
2. **Candidate profile:** A profile stores name, title, skills, location, experience, education, links, category preferences and employment preferences. Saving a profile rescoring opportunities and refreshes the high-fit queue.
3. **Resume upload:** PDF/DOCX files are limited to 10 MiB plus multipart overhead. Extraction is stored for review and is not automatically applied. Unreviewed and rejected resumes cannot be merged.
4. **Opportunity discovery:** Public RSS/APIs are supported for Indeed, Remotive, We Work Remotely and RemoteOK. The scheduling worker is disabled unless enabled for the candidate.
5. **Manual import:** Listing URLs are normalized and validated; embedded credentials and non-HTTP schemes are rejected. Duplicate URLs are conflict-safe.
6. **Duplicate detection:** Similarity candidates are stored for review. Confirmation/dismissal is transactional and does not silently merge or delete listings.
7. **Freshness:** Source freshness metadata may be active, stale, expired or unverified. Marking a listing active/expired records the current check and rescoring. It is not a live internet availability guarantee.
8. **Recommendation:** Profile and opportunity text are normalized, skills are compared, preferences and recency are evaluated, and the weighted matcher produces a 0–100 score.
9. **Match score:** Skills, location, recency, optional preferences and optional experimental factors contribute to the breakdown. The production matcher is deterministic and clamps its result to 0–100.
10. **Matched and missing skills:** Exact aliases are reported as matched, transferable related skills as partial, and absent required skills as missing.
11. **Skill-gap analysis:** It summarizes possessed, partial and missing skills and generates system-generated roadmap steps with links to established learning resources. The roadmap is not predictive evidence of hiring outcomes.
12. **Applications:** Users create, save and update applications, status, dates, notes, follow-ups and outcome. Status and follow-up events are stored in application history.
13. **Dashboard:** Aggregates leads, clients, applications, pipeline status and due follow-ups.
14. **Admin:** Backend routes exist for listing users, changing roles and deleting users, with last-admin safeguards. The frontend currently has no corresponding admin UI.

## E. Recommendation algorithm

`KeywordBaselineMatcher` scores keyword overlap only and is primarily a baseline.

`WeightedExplainableMatcher` is the production algorithm. It evaluates canonical skills and aliases, exact and partial matches, location/remote preferences, candidate posting preferences and recency. Its normal production scoring excludes experience and education factors.

`HybridSemanticMatcher` adds TF-IDF text similarity to the weighted base for evaluation only. It is not the production auto-queue scorer.

Experience and education are exposed through an opt-in experimental function only. They are not silently made mandatory and have not been claimed to improve real-world accuracy.

The labelled evaluation fixture includes synthetic profiles and listings. It should not be presented as real-world accuracy. The latest recorded K=3 fixture values are in `PROJECT_STATUS.md`.

## F. Database documentation

Normal local configuration uses `DATABASE_PATH=leadgen.db` from the backend working directory. Per-user files use opaque SHA-256-derived names alongside that database.

Main central tables include `users`, `sessions`, `auth_failures` and settings. Per-user tables include `leads`, `clients`, `applications`, `resumes`, `settings`, `opportunity_metadata`, `opportunity_duplicates`, application status history and supporting indexes.

The application history table is `application_events` with `application_id`, `event_type`, `status`, `occurred_at` and `note`. The migration also creates `idx_application_events_app_time`. It backfills one `created` event per existing application using current status and available application date/notes. It does not reconstruct historic transitions.

**Existing database status:** The `application_events` migration has been implemented and tested only with disposable/test databases and SQLite unit tests. It has **not** been approved or applied to the existing local `backend/leadgen.db`. Do not start the unreviewed existing database with current code until backup and migration review are complete.

Before migration:

```cmd
cd /d "C:\path\to\LeadGen\backend"
copy leadgen.db "leadgen.db.backup-%DATE:/=-%-%TIME::=-%"
copy leadgen.db-wal "leadgen.db-wal.backup-%DATE:/=-%-%TIME::=-%" 2>NUL
copy leadgen.db-shm "leadgen.db-shm.backup-%DATE:/=-%-%TIME::=-%" 2>NUL
```

Back up every `user_*.db*` file alongside the central database. Verify copies with SQLite `PRAGMA quick_check` before starting migration. Use a disposable database for any migration rehearsal.

## G. Windows 10 setup

Prerequisites: Git, Rust stable/Cargo, Node.js 24-compatible Node/npm and Windows CMD.

```cmd
git clone https://github.com/deepdrsn/LeadGen.git
cd LeadGen
git switch main

cd backend
cargo check
cargo test

cd ..\frontend
npm install
npm test
npm run build
npm run dev
```

**Normal development: backend port 8080**

```cmd
cd /d "C:\path\to\LeadGen\backend"
set PORT=
set BIND=0.0.0.0:8080
set DATABASE_PATH=leadgen.db
cargo run
```

In another CMD:

```cmd
cd /d "C:\path\to\LeadGen\frontend"
set VITE_API_URL=
npm run dev
```

Open `http://127.0.0.1:5173`. `frontend/vite.config.ts` proxies API paths to `http://127.0.0.1:8080`. These settings must match.

Health check:

```cmd
curl.exe -i http://127.0.0.1:8080/health
```

**Isolated testing: temporary database and port 8081**

```cmd
cd /d "C:\path\to\LeadGen\backend"
set BIND=127.0.0.1:8081
set DATABASE_PATH=%TEMP%\LeadGen-isolated.db
cargo run
```

In another CMD:

```cmd
cd /d "C:\path\to\LeadGen\frontend"
set VITE_API_URL=http://127.0.0.1:8081
npm run dev -- --port 5174 --strictPort
```

Open `http://127.0.0.1:5174`. Delete only the generated `%TEMP%\LeadGen-isolated.db*` files after testing and do not copy the temporary database to the repository.

Environment variables are optional for normal local use. `DATABASE_PATH`, `BIND`, `PORT`, `CORS_ORIGIN`, `LEADGEN_ADMIN_USER`, LinkedIn credentials and optional AI-compatible endpoint variables are documented in `.env.example`. Never commit real credentials or database files.

## H. Current project status

- **Milestone 1:** Implemented account security, sessions, account throttling, recovery, user isolation and safe admin provisioning. Verified baseline was 84 backend tests, 19 frontend tests and a successful frontend build.
- **Milestone 2:** Implemented opportunity validation/import, permitted discovery sources, duplicate/freshness workflows, production weighted recommendations, application history and frontend integration.
- **Deadlock fix:** `Db::stats()` now releases its SQLite connection guard before querying due applications. A bounded regression test was added.
- **Latest verification:** `cargo check` passed with four backend warnings. `cargo test` passed 99 tests. Frontend: 4 test files and 19 tests passed. `npm run build` passed.
- `git diff --check` passed.
- Browser/HTTP workflow verification was performed only against an isolated disposable database on port 8081, not against the existing local database.
- The normal Vite proxy has been restored to port 8080.

Known warnings include one unused mutable binding and unused resume/AI/draft helper functions. Test-only scraper modules are excluded from normal builds and currently produce test-only warnings.

## I. Known limitations and bugs

- Recommendation metrics come from a small synthetic fixture, not real users or real hiring outcomes.
- No real-world external-source reliability or browser workflow test has been recorded against the normal existing database.
- Freshness describes recorded source-check metadata; it is not proof that a listing is currently open.
- The frontend does not provide admin user-management controls even though backend routes exist.
- LinkedIn OAuth and optional AI drafts depend on external configuration and credentials.
- Account login throttling is account-scoped and does not implement trusted proxy-aware IP throttling.
- Legacy free-form follow-up text is retained, but only parseable schedule values participate in due-date checks.
- External RSS/API providers may change formats or availability.
- The existing application migration has not been applied to `backend/leadgen.db`.

## J. Recommended next roadmap

1. Back up and rehearse the application-history migration in a disposable copy.
2. Apply the migration only after the existing database data is reviewed and explicitly approved.
3. Run full browser and HTTP workflows against the normal port-8080 database.
4. Expand the labelled recommendation fixture with representative, independent, documented labels.
5. Improve source reliability, retries and provider-specific error reporting.
6. Add a frontend admin workflow for user, role and system-data management.
7. Improve analytics, application notes and follow-up UX.
8. Reconcile active academic documentation and prepare diagrams, test evidence and viva notes.

These are priorities, not an instruction to redesign the existing architecture.

## K. Instructions for the next developer

Start with `README.md`, `SETUP.md`, `PROJECT_STATUS.md`, `backend/src/api.rs`, `backend/src/db.rs`, `backend/src/hunt.rs`, `backend/src/matching.rs`, `frontend/src/api.ts` and `frontend/src/pages/`.

Run backend and frontend checks before and after changes. Keep the Rust/Axum, SQLite and React/TypeScript architecture. Preserve uncommitted work and do not run reset, clean or destructive database commands.

Extra-caution areas:

- `backend/src/db.rs`: SQLite schemas, per-user isolation, transactions and migrations.
- `backend/src/api.rs`: authentication middleware and route authorization.
- `backend/src/hunt.rs`: resume review and extraction boundaries.
- `backend/src/matching.rs`: production scoring and evaluation-only matchers.
- `frontend/vite.config.ts`: keep normal proxy port 8080.
- `.env.example`, `render.yaml`, `package-lock.json`: inspect before changes and do not overwrite without approval.

Do not claim a feature is complete until it has source-level and runtime evidence. Keep real and synthetic data clearly separated.
