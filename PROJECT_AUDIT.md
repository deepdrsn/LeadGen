# LeadGen Project Audit

Audit date: 2026-12-15

This is a repository audit only. No application source code was modified.

> **Historical snapshot:** The findings below describe the repository during the original audit, before the approved blockchain-removal stage. The blockchain and escrow implementation has since been removed; see `BLOCKCHAIN_REMOVAL_PLAN.md` and the current `FEATURE_STATUS.md` for the resulting state. The original source/test observations are retained as audit history, not as a description of current functionality.

## 1. Scope and evidence

I inspected the master plan, repository structure, backend, frontend, SQLite schema, API routing, authentication, scrapers, smart contracts, configuration, and existing tests.

Evidence is classified as follows:

- **Verified:** observed directly in source or by executing commands.
- **Inferred:** strongly indicated by source/documentation but not end-to-end verified.
- **Blocked:** not executed because of a missing environment dependency or toolchain.

The repository root for this audit is `LeadGen/`.

## 2. Executive summary

Post-audit implementation note:

- Stabilization fixes now allow the frontend to typecheck and produce a production build.
- Backend tests execute successfully after installing the Visual Studio C++ Build Tools.
- Sessions persist in SQLite and survive process restarts.
- Resume upload, PDF/DOCX extraction and review JSON are implemented.
- Opportunity metadata, duplicate-review records and explainable match explanations are implemented.
- Application due counts, status distribution and 30-day trends are returned by the backend.

The existing application is a Rust/Axum + SQLite + React/TypeScript lead and freelance pipeline. It has multi-user bearer-token authentication, per-user SQLite databases, lead and application tracking, profile/settings storage, public-source collection, template outreach, a dashboard, LinkedIn OAuth configuration, and a separate Solidity escrow system.

The revised master plan is materially different. LeadGen should be an intelligent career opportunity platform focused on explainable job matching, resume parsing, profile intelligence, duplicate/freshness detection, skill-gap analysis, application tracking, analytics, and Nepal/international opportunity discovery. In the initial audit, escrow and wallet integration were identified as out of scope. Client management and lead-to-client conversion have since been explicitly retained.

The stack should remain Rust/Axum, SQLite, and React/TypeScript. It is capable of supporting the revised goals; no strong technical reason was found to replace it.

## 3. Existing architecture

### Backend

- Rust 2021 application using Axum 0.7.
- `backend/src/main.rs` initializes logging, database paths, CORS, the router, and a background auto-discovery task.
- `backend/src/api.rs` defines public and protected REST routes.
- `backend/src/auth.rs` implements password hashes and in-memory bearer sessions.
- `backend/src/db.rs` owns SQLite initialization, migrations, account registry, per-user databases, and query methods.
- `backend/src/hunt.rs` contains profile fit scoring and template outreach.
- `backend/src/models.rs` contains API/database data structures.
- `backend/src/scraper/` contains source-specific collectors and parsers.

### Frontend

- React 18, React Router, TypeScript, Vite 6, and Tailwind CSS v4.
- The frontend uses lazy-loaded routes and a bearer token stored in `localStorage`.
- API calls are centralized in `frontend/src/api.ts`.
- Main routes include dashboard, leads, applications, discovery, clients, contracts, settings, and LinkedIn callback.

### Database

- A central SQLite database holds account registry users and password hashes.
- Each user gets a separate `user_<username>.db` file for leads, clients, contracts, settings, and applications.
- The data database schema is initialized in `db.rs`.
- Tables include `leads`, `clients`, `contracts`, `settings`, `applications`, and central `users`.
- SQLite WAL mode, foreign keys, busy timeout, and some indexes are enabled.
- There is no normalized skills, opportunity-source, resume, recommendation, or duplicate entity model.

### Authentication

- Registration and login validate username/password shape.
- Passwords use PBKDF2-HMAC-SHA256 with a random 16-byte salt and 100,000 iterations.
- Sessions are opaque random Base64 strings held in memory for seven days.
- Protected routes resolve the bearer token and inject the user-specific `Db`.
- Logout revokes the in-memory token.

## 4. API surface

**Verified from router configuration:**

Public:

- `GET /health`
- `GET /auth/status`
- `POST /auth/logout`
- `POST /register`
- `POST /login`

Protected:

- Dashboard: `GET /stats`
- Leads: list/create, import URL, rescore, queue, get/delete, status/notes, outreach/apply kit, convert to client
- Clients: list/create/get/update/delete
- Contracts: list/create, deploy metadata, status update
- Applications: list/create/get/update/delete and due follow-ups
- Profile: get/update
- Settings: keywords, sources, LinkedIn, auto-update
- Scraping: `POST /scrape`
- LinkedIn: auth URL, callback, status

No role-based administrator API or authorization role model was found.

## 5. Existing feature status

| Feature | Status | Evidence |
|---|---|---|
| Multi-account registration/login/logout | Implemented but needs improvement | Backend routes and isolated SQLite files exist; sessions are memory-only; no recovery/admin/password reset |
| Password hashing | Implemented but needs improvement | PBKDF2-HMAC-SHA256 implemented; 100k iterations may be increased; no migration/security policy |
| Protected business APIs | Implemented but needs improvement | Bearer middleware exists; no roles; CORS defaults are permissive |
| Per-user data isolation | Implemented but needs improvement | Separate database files; sanitization and caching exist; central token/session state remains process memory |
| Candidate profile | Partially implemented | Name/title/location/rate/skills/experience/education/certifications are settings fields, but not normalized profile entities |
| Resume upload and parsing | Not implemented | No upload route, file storage, parser, or structured resume model found |
| Job and freelance discovery | Implemented but needs improvement | Scrapers, RSS feeds, public APIs, and manual URL import exist; live correctness not fully verified |
| Indeed discovery | Implemented but needs improvement | Public RSS parser exists; inherited docs disagree with master-plan restrictions in some places |
| RemoteOK/Remotive/WWR discovery | Implemented but needs improvement | Source parsers exist; network behavior is unverified in this audit |
| Upwork/Fiverr/Freelancer discovery | Partially implemented | Defensive parsers and fallbacks exist, but public access can be blocked or require manual import |
| Manual opportunity import | Implemented but needs improvement | URL import implementation exists; no clear source-type/verification metadata model |
| Weighted explainable matching | Partially implemented | Skill overlap + location + recency score exists, but not education, experience, employment preferences, explanation, or missing-skills output |
| Semantic recommendations | Not implemented | No embeddings or semantic similarity dependency |
| Duplicate detection | Not implemented | No URL/title/description similarity and no duplicate-review workflow found |
| Freshness/verification tracking | Not implemented | Basic posting date exists; no expiry, last-checked, availability, or verification-status model |
| Skill-gap analysis | Not implemented | No explicit missing-skill/learning-roadmap module |
| Template application assistance | Implemented but needs improvement | Offline proposal, LinkedIn, and email drafts use profile fields; no AI quality, editing persistence, or resume integration |
| Application tracking | Implemented but needs improvement | Saved-to-hired-style states, notes, follow-up dates and follow-up logging exist |
| Application analytics | Partially implemented | Counts and source/technology stats exist, but revised trend/distribution/rehired analytics are incomplete |
| Nepal-focused discovery | Not implemented | Location is free text; no Nepal/city/remote/international filter model |
| Administrator module | Not implemented | No admin role, user management, source management, manual-review or duplicate monitoring |
| Smart-contract escrow | Not required in revised project | Solidity contract, frontend wallet integration, backend contract records, and 9 passing contract tests exist |
| Client/lead business pipeline | Retain only where useful | Existing feature set is not required as a core career platform and may distract from revised goals |

## 6. Runtime verification

### Frontend tests

**Verified passing:**

- Command: `npm test`
- 4 test files passed.
- 26 tests passed.

### Frontend build

**Verified failing:**

- Command: `npm run build`
- Build failed with TypeScript errors in existing pages.
- The reported areas include stale imports/API names, `Session.user` usage, missing `due_applications` in `Stats`, mismatched `StatCard.variant`, and Settings methods that do not exist in `api.ts`.

### Frontend server

**Verified running:** Vite served successfully on `http://127.0.0.1:5173/` and returned HTTP 200.

### Contract tests

**Verified passing:**

- Command: `npm test` after `npm ci`
- 9 Hardhat tests passed.

### Backend tests

**Blocked:**

- Initial `cargo test` failed because the environment's Rust MSVC toolchain could not find `link.exe`.
- I attempted the GNU target, but the environment still selected the MSVC toolchain/linker and failed for the same reason.
- Therefore no backend test count or pass/fail result is claimed.

### Backend runtime

**Blocked:**

- The backend was not started because Rust compilation could not link in the current environment.
- No live `/health`, register/login, or protected-endpoint behavior was verified.

### Dependencies

**Verified:** `npm ci` restored frontend and contract dependencies.

- Frontend `npm ci` reported 10 dependency vulnerabilities.
- Contracts `npm ci` reported 61 dependency vulnerabilities.
- These findings come from npm audit output, not manual source analysis.

## 7. Security and reliability findings

### High priority

1. **No persistent session renewal or recovery strategy**
   - Sessions exist only in process memory and disappear on restart.
   - No password reset/recovery or account administrator recovery exists.

2. **No role-based authorization or administrative endpoints**
   - Every authenticated account has the same API access.
   - There is no admin role or protected platform-management API.

3. **CORS defaults to any origin**
   - `CORS_ORIGIN` is optional and missing values allow `Any`.
   - Production must set an explicit origin.

4. **Bearer sessions and LinkedIn secrets stored without hardening**
   - Frontend bearer token is in `localStorage`.
   - LinkedIn access token and client secret are stored in per-user SQLite settings.
   - No documented at-rest encryption, key rotation, or secret redaction policy exists.

5. **No rate limiting or brute-force protection**
   - Login/register APIs can be called repeatedly with no throttle or lockout.

6. **No resume security controls**
   - No resume upload exists yet, so this is a future implementation requirement rather than an existing vulnerability.

### Medium priority

1. **Potential weak random fallback**
   - `random_bytes` falls back to a zero-filled buffer if the system RNG fails.
   - It should fail closed rather than generate low-entropy salts/tokens.

2. **No CSRF-style origin policy for cookie-independent bearer auth**
   - Bearer auth in the Authorization header reduces standard CSRF risk, but permissive CORS and broad origin handling are still unsafe.

3. **Password policy is limited**
   - 8-character minimum only; no breach/password-strength policy or reset workflow.

4. **SQLite database files contain sensitive data**
   - There is no at-rest encryption or restricted file permissions mechanism in application code.

5. **Error exposure and input validation are inconsistent**
   - Some handlers expose SQLite error text.
   - Status strings and several profile fields have weak server-side normalization/allowlists.

6. **No audit trail**
   - Account/admin/action history and secret changes are not modeled.

### Low/other

- No HTTPS enforcement is implemented in the application itself; deployment configuration must handle TLS.
- The application does not validate every public source against a canonical opportunity freshness model.
- Status transitions are not centrally constrained.

## 8. Bugs and incomplete functionality

**Verified by frontend build:**

- `Settings.tsx` calls `api.updateSettings` and `api.updateProfile`, but `api.ts` exposes `saveKeywords`, `saveSources`, `saveProfile`, and `getProfile`.
- `Settings.tsx` references `useSession` without importing or providing the required symbol.
- `Dashboard.tsx` assumes properties and component props that do not match current types.
- `Discover.tsx` has stale imports and an invalid call involving a `String` value.
- `Leads.tsx` references `rescoreLead`, but the API exposes `rescoreLeads`.
- Multiple unused imports are configured as TypeScript errors.

**Source-level incomplete features:**

- Profile editing is visible but explicitly says "coming soon".
- Settings "New lead" flow says "coming soon".
- README says LinkedIn callback may require manual paste, and live OAuth was not verified.
- Backend documentation may claim source reliability that is not proven by live tests.
- Scraper modules contain network fallbacks and HTML/JSON parsing; live source terms and availability can change.
- The application has no resume upload, parsing, duplicate detection, expiry tracking, or verification workflow.
- The application has no recommendation evaluation dataset or metrics.

## 9. Blockchain audit

**Verified:**

- `contracts/contracts/FreelanceEscrow.sol` implements native ETH escrow with funded, in-progress, submitted, completed, disputed, and refunded states.
- The contract supports a client, freelancer, optional mediator, deadline refund, approval release, and dispute settlement.
- Hardhat 9-test suite passed.
- Frontend contains wallet APIs and escrow ABI/bytecode integration using ethers v6.
- Backend has contract records, contract lifecycle routes, and records external deployment transaction/address metadata.

**Dependencies:**

- Frontend: `ethers`, wallet provider, `FreelanceEscrow.json`.
- Contracts: Hardhat, Nomic Foundation toolbox, dotenv.
- Backend: no direct chain RPC or verification dependency; it only stores deployment metadata supplied by the wallet/frontend.

**Disposition:** the user approved removing blockchain and escrow from the active product. The associated frontend, backend, schema, dependencies, contract package, and active setup/deployment documentation have since been removed. This section documents only the pre-removal audit findings.

## 10. Master-plan gap analysis

| Revised requirement | Existing implementation | Gap |
|---|---|---|
| Registration/login/recovery/roles | Accounts and login, memory sessions | Add password recovery, persistent session policy, roles/admin |
| Candidate profile | Settings fields | Normalize profile and resume entities |
| Resume PDF/DOCX upload/extraction | None | Required implementation |
| Opportunity discovery | Lead scrapers/manual import | Add opportunity schema, legal source governance, manual import review |
| Filters and Nepal | Basic location text | Add city/country/remote/employment/international/entry-level filters |
| Explainable recommendations | Basic 0-100 score | Add weighted factors, match/missing explanations, modular engine |
| Duplicate detection | None | Implement normalized similarity and review workflow |
| Freshness verification | No expiry/last-checked model | Implement source and verification lifecycle |
| Skill-gap roadmap | None | Implement matched/partial/missing and learning suggestions |
| AI application support | Template drafts | Add optional API-based assistant with editability and actual-profile grounding |
| Application tracking | Partial lead/application statuses | Unify with revised statuses and documents/reminders |
| Analytics | Basic dashboard stats | Add distributions, trends, shortlist/interview/rejection/offer data |
| Admin | None | Implement roles and management endpoints |
| Recommendation evaluation | No test dataset | Add curated dataset and precision/recall/F1-like metrics |

## 11. Features to retain, improve, replace or remove

### Retain

- Rust/Axum backend.
- SQLite and per-user database isolation.
- React/TypeScript/Vite frontend.
- Login/registration foundation.
- Leads/opportunity discovery and original URLs.
- Manual opportunity import.
- Public-source scraper architecture.
- Profile skills/location fields.
- Application tracking foundation.
- Template-generated outreach.
- Dashboard shell and existing UI components.

### Improve

- Authentication, sessions, CORS, password policy, and secret handling.
- Frontend/build integration and stale API names.
- Scoring with explainability and modular factors.
- Scraper source metadata and live verification.
- Application states and follow-up reminders.
- Database normalization and migration quality.

### Replace

- Settings-as-profile with normalized candidate profile entities.
- Lead-specific title/status model with opportunity-oriented entities.
- Template-only drafts with optional AI and editable application content.
- Fragmented blockchain and client pipeline presentation with career-job workflows.

### Remove or isolate

- Smart-contract escrow and wallet UI from the main roadmap.
- Client and freelancer sales pipeline if it conflicts with the opportunity-management UX.
- Hard-coded inherited demo/default career terms unless clearly marked.
- Unverified external claims in user-facing copy.

## 12. Technical limitations

- Per-user SQLite files create scaling and operational complexity; a shared database with proper tenant IDs and constraints may become preferable later, but is not required for the revised MVP.
- In-memory sessions do not persist or scale across multiple processes.
- SQLite concurrency is manageable for the target, but the current connection-per-process cache and background worker require careful locking.
- The matching algorithm is keyword-oriented and cannot support partial semantic matching or education/experience weighting until the profile/opportunity model is improved.
- The hardware target is modest and cannot rely on large local language models.
- Public source changes can invalidate scraper behavior; permission and terms tracking are required.
- No PDF/DOCX resume parser dependency or extraction pipeline exists.
- Frontend currently does not build successfully, so runtime integration cannot be fully trusted.
- The backend cannot currently be built or tested in this Windows environment until the VS/MSVC build tools/linker are installed or a working alternate toolchain is configured.

