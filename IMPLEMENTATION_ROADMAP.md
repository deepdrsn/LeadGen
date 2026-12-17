# LeadGen Implementation Roadmap

## Implementation status

- Phase 1 stabilization: implemented and verified.
- Phase 2 authentication foundation: implemented and verified.
- Phase 3 resume/profile foundation: implemented and verified.
- Phase 4 opportunity metadata and duplicate foundation: implemented.
- Phase 5 deterministic weighted scoring: edge cases and queue behavior tested. A small synthetic labelled fixture and Precision@K/Recall@K harness are implemented; representative evaluation remains incomplete.
- Phase 6 application tracking and analytics: existing tracking expanded with due/status/trend analytics.
- Phase 7 role-gated admin API foundation: implemented; the UI and final role-management workflow remain follow-up work.
- Blockchain and escrow removal: implemented and verified; clients, leads, discovery, and applications remain in scope.

This roadmap follows the revised master plan and reflects the approved removal of the inherited blockchain feature.

## Recommended principles

- Preserve Rust/Axum, SQLite, and React/TypeScript.
- Stabilize the inherited application before adding major features.
- Make every matching, parsing, duplicate, and freshness result auditable.
- Avoid paid AI or large local models as mandatory dependencies.
- Keep real, imported, manually submitted, and demonstration data clearly labeled.
- Keep blockchain, cryptocurrency, wallets, and smart-contract escrow out of the product.

## Phase 1: Repository stabilization

**Objective:** make the existing stack build and run reliably.

Affected areas:

- Frontend pages/API compatibility.
- Rust build environment and test execution.
- CORS and authentication configuration.
- Documentation setup commands.

Work:

1. Fix frontend TypeScript/build failures.
2. Confirm backend toolchain and add Windows copy-paste setup instructions.
3. Run and document backend and frontend test/build results.
4. Add `.env.example` or approved configuration patterns without secrets.
5. Verify `/health`, registration, login, logout, and protected routes with integration tests.

Risks:

- Broad type/API fixes may expose unrelated stale code.
- Environment setup can differ between PowerShell, VS/MSVC, and GNU toolchains.

Stop condition:

- Backend and frontend start locally.
- Existing frontend tests remain passing.
- Backend tests execute successfully.
- Critical build/API mismatches are resolved.

## Phase 2: Authentication and foundation

**Objective:** implement secure, maintainable account and authorization behavior.

Affected areas:

- `auth.rs`
- `api.rs`
- SQLite account schema
- Frontend login/session handling

Work:

1. Add stronger session storage policy or signed/persistent sessions.
2. Add session expiration/renewal behavior.
3. Add password recovery/reset if technically feasible.
4. Add role and authorization framework.
5. Restrict CORS in deployed environments.
6. Add login throttling or equivalent brute-force protection.
7. Add server-side input validation and safe error responses.

Risks:

- Session migration could invalidate existing users.
- SQLite persistence of sessions may increase schema complexity.

## Phase 3: Profiles and resume intelligence

**Objective:** create a real candidate profile and resume extraction workflow.

Affected areas:

- Backend profile entities/routes.
- SQLite profile/resume/skill tables.
- Frontend profile/resume UI.
- Optional PDF/DOCX parser.

Work:

1. Replace settings-only profile fields with normalized profile data.
2. Add resume upload validation for PDF/DOCX and size/type limits.
3. Extract skills, education, experience, certifications, projects, and summary.
4. Store extracted data separately and let users review/correct it.
5. Add preferred job category, employment type, location, remote, and entry-level preferences.

Risks:

- PDF/DOCX parsing quality varies.
- Large dependencies may exceed the target hardware constraints.
- Incorrect extraction must never silently overwrite user-confirmed data.

## Phase 4: Opportunity model and discovery

**Objective:** standardize opportunities while retaining permitted sources.

Affected areas:

- Lead/opportunity database model.
- Scraper modules.
- Import endpoints.
- Frontend discovery/filter UI.

Work:

1. Introduce normalized opportunity/source/skills structures.
2. Preserve source, source URL, posting date, expiry date, verification state, and last-checked date.
3. Add Nepal/city/country/remote/international/employment filters.
4. Replace legal-uncertain inherited scraping with permitted feeds/APIs/manual review.
5. Add manual opportunity submission and admin review status.

Risks:

- Changing the database model affects all lead/application/client integrations.
- External source availability is unreliable.

## Phase 5: Matching and skill gap

**Objective:** implement the primary technical contribution.

Affected areas:

- `hunt.rs` or a new matching module.
- Candidate and opportunity skills.
- Frontend recommendation and skill-gap views.
- Test dataset/evaluation tooling.

Work:

1. Expand the manually labelled fixture beyond its current 2 profiles, 6 fictional opportunities, and 12 labels; retain clear provenance and labeling guidance.
2. Evaluate the existing scorer with Precision@K and Recall@K, then compare against a documented keyword baseline and relevance feedback.
3. Review the evaluation results and limitations before changing ranking behavior.
4. Do not add experience or education scoring, partial-skill inference, or semantic similarity until the evaluation is reviewed and approved.
5. Continue skill-gap roadmaps after the recommendation evaluation has established reliable match inputs.

Risks:

- Arbitrary weights could make scores misleading.
- Skill aliases and partial matches require careful normalization.
- Evaluation data must be manually reviewed and documented.

## Phase 6: Duplicate and freshness management

**Objective:** prevent duplicate/outdated opportunities and show trust.

Affected areas:

- Opportunity database.
- Import/scrape pipelines.
- Admin review UI/API.

Work:

1. Normalize title, company, URL, description, and location.
2. Implement similarity scoring and duplicate candidate relationships.
3. Preserve source links rather than deleting duplicates automatically.
4. Track posting, expiry, last check, availability, and verification status.
5. Support manual verification and source verification.

Risks:

- False duplicate merges can hide valid listings.
- Automated freshness checks may violate source terms.

## Phase 7: Application assistance and tracking

**Objective:** finish a complete career application workflow.

Affected areas:

- Applications schema/API.
- Outreach generation.
- Frontend tracker/dashboard.

Work:

1. Standardize statuses: saved, interested, applied, shortlisted, interview, rejected, offer.
2. Add application date, notes, interview dates, follow-ups, documents, and outcome.
3. Keep optional AI generation editable and grounded in actual profile/opportunity data.
4. Never claim automatic submission unless a real permitted integration exists.

Risks:

- Application data and documents require stricter authorization.
- AI output can fabricate experience; validation and disclaimers are needed.

## Phase 8: Analytics, administration, and finalization

**Objective:** make the platform complete and demonstrable.

Affected areas:

- Dashboard and analytics queries.
- Admin roles/routes/UI.
- Tests and deployment docs.
- Academic documentation.

Work:

1. Add status distribution, opportunity categories, and application trends.
2. Implement user/opportunity/source/duplicate management for administrators.
3. Add system analytics and review queues.
4. Run module and end-to-end tests.
5. Add diagrams, screenshots, methodology, limitations, and defence materials.

## Blockchain disposition

Completed under user approval:

- Removed wallet and escrow routes, API handlers, database models/table, UI, and dependencies.
- Removed the Solidity/Hardhat package and deployment instructions.
- Retained ordinary client management, lead conversion, opportunity discovery, and application tracking.

## UI/UX and performance phase

Completed:

- Consolidated the frontend design system into one coherent light theme.
- Fixed stale utility names and low-contrast/visibility paths.
- Standardized major page headers and responsive table surfaces.
- Debounced Leads search.
- Wired Lead import, Discover scrape/tracking, Dashboard summary, and Settings profile editing.
- Verified frontend build/tests and Rust check/tests.

Remaining:

- Browser automation screenshots at 1920x1080, 1366x768, 768x1024, and 390x844.
- Production API timing with representative per-user data.
- Optional profile normalization and expanded mobile card/table presentation.

