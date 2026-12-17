# LeadGen Project Status

## Purpose and evidence

This document records the verified Milestone 1 implementation state; it is not a live Git worktree report or clean-branch release assessment. Substantial uncommitted changes existed before Milestone 1 work began and were preserved.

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

At the time of this snapshot, the worktree included modified backend/frontend files and untracked `.env.example`, `backend/src/matching.rs`, and `package-lock.json`; `render.yaml` was also modified. Those existing changes were preserved during Milestone 1.

## Verified baseline

The following commands were run against the current worktree:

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

**Not verified:** A live end-to-end run of the application and its external integrations was not performed as part of this review.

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
| Opportunity discovery | Opportunity ingestion/discovery, filtering, scoring, and frontend display are present. Existing lead/client management and lead-to-client conversion remain in the codebase. |
| Duplicate/freshness management | Duplicate detection and listing are exposed. A database duplicate-resolution method and a freshness update method exist, but no callers were found for either. **Assessment:** Review resolution and freshness lifecycle are incomplete or not reachable through the current API. The retained duplicate-resolution method performs multiple writes without a transaction. |
| Recommendations | The weighted explainable matcher is primary. Keyword-baseline and hybrid-semantic matchers remain available for evaluation; experience and education factors are opt-in experimental factors. Skill-gap and recommendation explanation data are connected to the discovery UI. |
| Applications | Application tracking and its page/API exist. **Verified:** The frontend `Application` contract and page do not expose backend fields such as interview date, outcome, resume association, and generated drafts. |
| Blockchain/escrow | The approved scope excludes blockchain, wallets, cryptocurrency, and escrow. Current documented intent is removal; retain ordinary opportunity, lead, client, and application workflows. |

## Documentation status

Several existing documents are valuable but do not consistently describe the current implementation:

- [FEATURE_STATUS.md](./FEATURE_STATUS.md) and [IMPLEMENTATION_ROADMAP.md](./IMPLEMENTATION_ROADMAP.md) contain status/evaluation statements that conflict with the current source and verified baseline.
- [ARCHITECTURE.md](./ARCHITECTURE.md), [README.md](./README.md), and [SETUP.md](./SETUP.md) need reconciliation with current authentication, recommendation, and API behavior.
- Historical audit/removal records should remain historical; do not rewrite them as though they describe the current state.

This document now records the verified Milestone 1 outcome alongside older feature and roadmap observations.

## Current milestone results

**Milestone 1 — Account security and integration baseline: implemented and verified in the current worktree.**

- **Verified:** Password changes and recovery atomically update credentials, revoke previous sessions, and create a replacement session. The settings flow stores the replacement token.
- **Verified:** Atomic, persistent account-based login/recovery throttling has concurrency coverage for login and restart-persistence coverage. First-admin bootstrap, configured-admin recovery, and last-admin safeguards have regression coverage.
- **Verified:** Router-level HTTP tests cover authentication, account isolation, profile/preferences, recommendations, applications, resume review, and upload limits.
- **Verified database safety:** Two pre-change SQLite backups were retained and pass `PRAGMA quick_check`. The per-user backup and live source have identical per-table row counts. Compared with its pre-change backup, the central database differs only by the expected additional `user_db_layout_version` settings row; the auth-failure table/indexes are additive and empty. The hashed per-user copy and retained legacy source pass integrity checks and have matching per-table row counts. No ambiguous legacy filename mappings were found.
- **Verified migration:** The central database now has the auth-failure table and indexes, and `user_db_layout_version=2`. The schema/marker update was applied atomically in one SQLite transaction; the central database passes `PRAGMA quick_check`. The legacy user database was retained.
- **Not verified:** The complete UI flow was not run against a long-lived backend process and browser. Router-level tests are not a substitute for that manual end-to-end run.

## Remaining risks and incomplete work

1. **Proxy-aware throttling.** Account-based failures persist, but there is no trusted client-IP rate limit. Add only with deployment-aware proxy trust configuration; do not trust arbitrary forwarded headers.
2. **End-to-end integration evidence.** Backend router tests and frontend unit/build checks pass, but the complete register → profile/resume review → recommendation → application workflow has not been manually run through a live backend and browser.
3. **Admin UI.** Backend user/role administration exists without a corresponding frontend user-management UI.

### Other known issues

1. **Opportunity review workflow.** Duplicate resolution and freshness update logic are not connected to API callers; confirm intended lifecycle before exposing or removing those methods.
2. **Application contract parity.** Decide whether the backend's additional application fields are in scope for the UI, then align API types and the application page.
3. **Recommendation evidence.** Expand the manually labelled fixture with independent, representative labels before making comparative accuracy claims or changing the scoring formula.
4. **Documentation drift and compiler warnings.** Reconcile active documentation after behavior stabilizes. Address warnings only when directly related to approved work.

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

### Milestone 2 — Opportunity quality and review lifecycle

**Goal:** Make duplicate review and freshness metadata actionable without disturbing lead/client workflows.

**Acceptance criteria:** Define duplicate outcomes; expose only authorized review actions; perform coupled DB writes transactionally; specify freshness update semantics; add tests for repeated, conflicting, and failure cases; verify ordinary leads and client conversion remain unchanged.

**Dependencies:** Milestone 1 authorization baseline and a product decision on duplicate-resolution outcomes.

### Milestone 3 — Application workflow completeness

**Goal:** Close the backend/frontend application-data gap.

**Acceptance criteria:** Agree on the supported application fields; align Rust responses, TypeScript types, and UI controls; verify create/update/list flows and backward compatibility for existing rows.

**Dependencies:** Stable application schema and end-to-end test setup from Milestone 1.

### Milestone 4 — Recommendation evaluation and documentation alignment

**Goal:** Improve evidence quality without silently changing the accepted scoring approach.

**Acceptance criteria:** Use a documented, manually labelled dataset with provenance and limitations; publish Precision@K and Recall@K for each matcher from reproducible tests; do not claim gains without evidence. Reconcile active setup, architecture, feature-status, and roadmap documentation to verified behavior while preserving historical audit records.

**Dependencies:** Stable recommendation API and data collection protocol; do not add mandatory scoring factors before evaluation.

## Approval boundary

Milestone 1 is complete. Do not begin Milestone 2 or other feature work until the user reviews and approves it.
