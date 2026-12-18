# LeadGen Project Status

## Purpose and evidence

This document records verified Milestone 1 and Milestone 2 implementation work; it is not a live Git worktree report or clean-branch release assessment. Earlier user work was preserved.

Claims are marked as:

- **Verified** — observed in the current source, documentation, or command output.
- **Assessment** — a limitation, risk, or recommendation inferred from the verified implementation.

## Architecture

**Verified:** The application uses a Rust/Axum backend, SQLite persistence, and a React/TypeScript frontend. The backend has a central account/session database and isolated per-user data databases. Career profile preferences are primarily stored as settings rather than as normalized profile records.

Relevant implementation areas:

- API and authentication: [backend/src/api.rs](./backend/src/api.rs), [backend/src/auth.rs](./backend/src/auth.rs)
- Database schema and data access: [backend/src/db.rs](./backend/src/db.rs)
- Resume parsing and recommendation logic: [backend/src/hunt.rs](./backend/src/hunt.rs), [backend/src/matching.rs](./backend/src/matching.rs)
- Frontend API/types and pages: [frontend/src/api.ts](./frontend/src/api.ts), [frontend/src/types.ts](./frontend/src/types.ts), [frontend/src/pages/Discover.tsx](./frontend/src/pages/Discover.tsx)

The source and test observations below were made directly in the current LeadGen checkout. Historical Git-state observations from the Milestone 1 review are not assertions about the current worktree.

## Milestone 1 baseline

These results predate Milestone 2 and are retained as the comparison baseline:

| Check | Result |
| --- | --- |
| `cargo check` | Passed; emitted non-fatal warnings. |
| `cargo test` | Passed: 84 passed, 0 failed. |
| `npm test` | Passed: 4 test files, 19 tests. |
| `npm run build` | Passed, including the TypeScript check and Vite production build. |

Recommendation fixture results at K=3:

| Matcher | Precision@3 | Recall@3 | F1 | MRR |
| --- | ---: | ---: | ---: | ---: |
| Keyword baseline | 0.778 | 0.933 | 0.848 | 0.917 |
| Weighted explainable | 0.778 | 0.933 | 0.848 | 1.000 |
| Hybrid semantic | 0.778 | 0.933 | 0.848 | 1.000 |

**Verified limitation:** These metrics come from a synthetic fixture of 6 profiles, 20 opportunities, and 120 labels, including 15 positive labels. They are not evidence of real-world recommendation accuracy. The three matchers tie on Precision@3 and Recall@3 in this fixture.

**Milestone 1 limitation:** A live end-to-end run of the application and its external integrations was not performed then. See the Milestone 2 verification below.

## Feature status

| Area | Current status |
| --- | --- |
| Authentication | **Implemented and hardened in the current worktree.** Registration, login, session renewal, logout, recovery keys, password changes, and role-gated backend routes exist. Password changes and recovery revoke prior sessions and return a replacement token. First-user admin assignment uses an immediate transaction; later registrations receive the user role. |
| Authentication lifecycle | **Verified:** Login and recovery use an atomic, persistent SQLite sliding window (10 attempts per account in 15 minutes); successful authentication clears the relevant attempt history. Existing-account admin recovery uses `LEADGEN_ADMIN_USER` only when no admin exists; role changes and deletion protect the last admin. |
| Authentication limitation | **Verified:** Unknown usernames are not persisted in the account throttle table, and no trusted client-IP integration is configured. **Assessment:** Distributed guessing across source IPs is not independently rate-limited; proxy-aware IP throttling may be needed for deployment. |
| User database filenames | Per-user data files use SHA-256-based names to avoid collisions between distinct usernames. Migration verifies copies, retains legacy files, and aborts on ambiguous legacy mappings. |
| Administration | Backend user/role administration exists. **Verified:** No corresponding admin route or user-management UI was found in the frontend. |
| Candidate preferences | Preference fields and settings are integrated with the profile/recommendation workflow. Data is stored primarily through settings rather than normalized profile tables. |
| Resume review | Resume extraction, review state, and profile application flows exist. Backend profile merging requires review confirmation; the frontend also disables merge before confirmation. DOCX extraction has archive-entry and decompressed XML size limits. |
| Resume upload boundary | **Verified:** The multipart route applies a request cap of 10 MiB plus 64 KiB overhead, and the per-file cap remains 10 MiB. Router-level HTTP tests cover oversized uploads and the review workflow. |
| Opportunity discovery | **Implemented and integrated:** Validated/normalized manual imports and automatic RSS/API discovery for Indeed, Remotive, We Work Remotely, and RemoteOK. Other services are manual-import only. Lead/client management and lead-to-client conversion are preserved. |
| Duplicate/freshness management | **Implemented and integrated:** Duplicate detection, conflict-safe import, transactional duplicate review, freshness classification/update routes, stale/expired visibility, and frontend controls. Freshness describes stored source-check metadata and is not a live external verification. |
| Recommendations | **Implemented and integrated:** `WeightedExplainableMatcher` remains the production matcher; matched/partial/missing-skill explanations, skill gaps, and preference-aware scoring are wired to discovery. Profile and confirmed resume changes trigger rescoring and queue refresh. Keyword-baseline and hybrid-semantic matchers remain evaluation-only; experience and education factors remain opt-in experiments. |
| Applications | **Implemented and integrated:** Save/track, status changes, notes, application/interview dates, outcome, follow-up scheduling, status/due filters, and event history are exposed through the UI/API. Existing applications receive a single initial history event; the migration cannot reconstruct historical transitions. |
| Blockchain/escrow | **Removed in the prior approved stage:** blockchain, wallets, cryptocurrency, and escrow. Ordinary opportunity, lead, client, and application workflows remain. |

## Documentation status

Several existing documents are valuable but do not consistently describe the current implementation:

- [FEATURE_STATUS.md](./FEATURE_STATUS.md) and [IMPLEMENTATION_ROADMAP.md](./IMPLEMENTATION_ROADMAP.md) contain status/evaluation statements that conflict with the current source and verified baseline.
- [ARCHITECTURE.md](./ARCHITECTURE.md) and [README.md](./README.md) may still need reconciliation with current authentication, recommendation, and API behavior. [SETUP.md](./SETUP.md) was updated for the verified sources, rescoring, and follow-up semantics.
- Historical audit/removal records should remain historical; do not rewrite them as though they describe the current state.

This document records the verified Milestone 1 and Milestone 2 outcomes alongside historical audit observations.

## Current milestone results

**Milestone 1 — Account security and integration baseline: implemented and verified in the current worktree.**

- **Verified:** Password changes and recovery atomically update credentials, revoke previous sessions, and create a replacement session. The settings flow stores the replacement token.
- **Verified:** Atomic, persistent account-based login/recovery throttling has concurrency coverage for login and restart-persistence coverage. First-admin bootstrap, configured-admin recovery, and last-admin safeguards have regression coverage.
- **Verified:** Router-level HTTP tests cover authentication, account isolation, profile/preferences, recommendations, applications, resume review, and upload limits.
- **Verified database safety:** Two pre-change SQLite backups were retained and pass `PRAGMA quick_check`. The per-user backup and live source have identical per-table row counts. Compared with its pre-change backup, the central database differs only by the expected additional `user_db_layout_version` settings row; the auth-failure table/indexes are additive and empty. The hashed per-user copy and retained legacy source pass integrity checks and have matching per-table row counts. No ambiguous legacy filename mappings were found.
- **Verified migration:** The central database now has the auth-failure table and indexes, and `user_db_layout_version=2`. The schema/marker update was applied atomically in one SQLite transaction; the central database passes `PRAGMA quick_check`. The legacy user database was retained.
- **Not verified:** The complete UI flow was not run against a long-lived backend process and browser. Router-level tests are not a substitute for that manual end-to-end run.

**Milestone 2 — Core functionality and integration: implemented and verified.**

- **Implemented:** Validated import normalization, duplicate prevention/review, permitted automatic-source dispatch, freshness lifecycle, weighted rescoring after profile changes and discovery, and high-fit queue refresh.
- **Implemented:** Application history is additive and records future status/follow-up changes. Existing rows are seeded with one current-state event; prior events cannot be inferred.
- **Implemented:** Frontend flows for discovery review, lead editing, application filtering/history, follow-ups, dashboard navigation, and profile-triggered recommendation refresh.
- **Data safety:** The migration adds `application_events` and an index, then backfills one current-state event per existing application. No existing application/lead/client rows are deleted or rewritten. Migration behavior is covered by tests, but it has not been run against the long-lived local database during this milestone.
- **Source policy:** Automated fetching is limited to Indeed RSS, Remotive API, We Work Remotely RSS, and RemoteOK API. Other services remain manually importable; their pages are not automatically scraped.
- **Backend validation:** `cargo check` passed with non-fatal warnings. `cargo test` passed: 98 passed, 0 failed. The separately run labelled-evaluation test also passed.
- **Frontend validation:** `npm test` passed: 4 files and 19 tests. `npm run build` passed, including TypeScript checking and the Vite production build.
- **Evaluation at K=3:** Keyword baseline: Precision 0.778, Recall 0.933, F1 0.848, MRR 0.917. Weighted explainable: 0.778, 0.933, 0.848, 1.000. Hybrid semantic: 0.778, 0.933, 0.848, 1.000. These are fixture results, not claims about real-world accuracy.
- **Initial runtime diagnosis:** The process on port 8080 was an older LeadGen executable. Its dashboard statistics request could deadlock: `Db::stats()` held the SQLite mutex while calling `list_applications_due()`, which attempted to acquire the same non-reentrant mutex. The dashboard request then blocked runtime workers, and subsequent `/health` requests timed out.
- **Runtime correction and verification:** `Db::stats()` now releases the connection guard before calling `list_applications_due()`. A regression test verifies `stats()` completes within a bounded time. On 2026-12-18, the current source was built and run on port 8081 against a disposable SQLite database. HTTP checks passed for health, login, dashboard stats, profile, opportunity list/queue/import/freshness, match scoring, recommendation evaluation, application create/list/status update, and application history. Browser checks against the same isolated runtime confirmed login and rendered Dashboard, Discover, and Applications pages. No automated source discovery was triggered.
- **Existing database safety:** The process on port 8080 (PID 51776) was not stopped or restarted. The existing `backend/leadgen.db`, WAL/SHM files, and backups were not opened for application use or modified; no migration was applied. The corrected runtime verification therefore establishes behavior on the disposable database, not on the existing local database.
- **Diagnostic validation:** `cargo check` passed with non-fatal warnings; `cargo test` passed with 99 tests and 0 failures, including the new stats-lock regression test. `git diff --check` passed.
- **Repository check:** `git diff --check` passed. No files were staged, committed, or pushed.
- **Diagnostic files changed:** `backend/src/db.rs` (mutex release and regression test) and `PROJECT_STATUS.md` (diagnosis, verification, and safety status), in addition to the pre-existing Milestone 2 work listed below.
- **Files changed:**
  - Backend: `backend/src/api.rs`, `backend/src/db.rs`, `backend/src/hunt.rs`, `backend/src/models.rs`, `backend/src/scraper/mod.rs`.
  - Frontend: `frontend/src/api.ts`, `frontend/src/types.ts`, `frontend/src/pages/Applications.tsx`, `frontend/src/pages/Dashboard.tsx`, `frontend/src/pages/Discover.tsx`, `frontend/src/pages/Leads.tsx`, `frontend/src/pages/Settings.tsx`.
  - Documentation: `SETUP.md`, `PROJECT_STATUS.md`.

## Remaining risks and incomplete work

1. **Original backend process/database not migrated or restarted.** The stale process on port 8080 remains untouched because starting current code on the existing database could apply its pending application-history migration. The deadlock fix was verified on port 8081 with a disposable database. Back up the existing database first and explicitly review migration impact before restarting the backend against it.
2. **Proxy-aware throttling.** Account-based failures persist, but there is no trusted client-IP rate limit. Add only with deployment-aware proxy trust configuration; do not trust arbitrary forwarded headers.
3. **Admin UI.** Backend user/role administration exists without a corresponding frontend user-management UI.

### Other known issues

1. **Recommendation evidence.** The manually labelled fixture is synthetic and small; expand it with independent, representative labels before making real-world accuracy claims or changing the scoring formula.
2. **External source availability.** Feed/API providers may change formats, rate limits, or availability. Imports report source errors; no external service was queried as part of this milestone.
3. **Legacy follow-up text.** Existing free-form reminders are retained, but only parseable date/time values participate in due-date filtering.
4. **Compiler warnings.** Backend builds pass with non-fatal warnings, including existing dead-code and unused-mut warnings. Address warnings only when directly related to approved work.

## Proposed implementation roadmap

### Milestone 1 — Account security and integration baseline (completed)

**Goal:** Establish trustworthy account/session behavior and integration checks before exposing more administrative or user-data workflows.

**Acceptance criteria — status:**

- **Passed:** Regression coverage includes login/recovery throttling (including a concurrent-login test), session rotation/revocation, registration, and admin bootstrap/recovery.
- **Passed:** HTTP authorization and user-isolation tests cover protected routes and per-user data.
- **Passed:** Race-safe bootstrap and last-admin safeguards have database tests.
- **Passed:** Router-level workflow tests cover profile preferences, resume upload/review/confirmation, recommendations, and applications.
- **Passed:** Upload-limit behavior is exercised through the router; malformed and oversized resume cases are rejected.
- **Passed:** `cargo check`, all 84 backend tests, all 19 frontend tests, and the frontend production build. No recommendation weights or overall architecture were changed for this milestone.

**Dependencies:** Current session and role schema; per-user database isolation; the existing resume review gate. Database backups and compatibility checks were completed before the additive auth-rate-limit schema and user-database filename marker were applied.

### Milestone 2 — Core functionality and integration (implemented)

**Goal:** Complete core opportunity discovery, explainable recommendations, and application tracking without disturbing lead/client workflows.

**Verified:** Duplicate outcomes and freshness semantics are implemented and covered by backend tests; coupled duplicate writes are transactional; application history is additive; discovery, recommendations, and application workflows are integrated into the frontend. Ordinary lead, client, conversion, and application flows remain present. Final checks are recorded above.

**Dependencies:** Milestone 1 authorization baseline and a product decision on duplicate-resolution outcomes.

### Milestone 3 — End-to-end workflow verification

**Goal:** Exercise the complete user journey through the running backend and browser; resolve any issues revealed by manual verification.

**Acceptance criteria:** Verify account-isolated opportunity discovery, profile/resume confirmation, recommendations, saved opportunities, application status/history, and follow-ups through HTTP/UI; verify that an existing database opens with the additive application-history migration.

**Dependencies:** Restart the local backend to load Milestone 2 changes; take/retain a local database backup before first startup migration as a prudent operational safeguard.

### Milestone 4 — Recommendation evaluation and documentation alignment

**Goal:** Improve evidence quality without silently changing the accepted scoring approach.

**Acceptance criteria:** Use a documented, manually labelled dataset with provenance and limitations; publish Precision@K and Recall@K for each matcher from reproducible tests; do not claim gains without evidence. Reconcile active setup, architecture, feature-status, and roadmap documentation to verified behavior while preserving historical audit records.

**Dependencies:** Stable recommendation API and data collection protocol; do not add mandatory scoring factors before evaluation.

## Approval boundary

Milestone 2 implementation and automated verification are complete. Stop here for user review; do not begin another milestone until approved.

## Developer handoff

The complete handover and continuation guide is [DEVELOPER_HANDOFF.md](./DEVELOPER_HANDOFF.md). It records architecture, workflows, database safety, Windows setup, known limitations and the recommended next milestone.

## Final handover verification

- Repository branch: `main`.
- `origin`: `https://github.com/deepdrsn/LeadGen.git`.
- Normal frontend proxy: `http://127.0.0.1:8080`.
- `cargo check`: passed.
- `cargo test`: 99 passed, 0 failed.
- `npm test`: 4 test files passed, 19 tests passed.
- `npm run build`: passed.
- `git diff --check`: passed.
- The existing local database and application-history migration were not modified or applied.
