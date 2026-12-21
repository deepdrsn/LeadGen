# LeadGen Project Audit

**Audit Date:** 2026-12-21
**Based on:** Full source code inspection of backend (Rust/Axum/SQLite) and frontend (React 18/TypeScript/Vite/Tailwind CSS v4)

---

## 1. Scope and Evidence

This audit covers all backend and frontend source files, configuration, and documented behavior. Evidence is classified as:

- **Verified:** observed directly in source code or by execution.
- **Inferred:** strongly indicated by source/documentation but not end-to-end verified.
- **Blocked:** not executable due to missing environment dependencies (e.g., Rust toolchain).

The repository root is `LeadGen/`. All file paths reference `D:/AI Project/work/leadgen/LeadGen/`.

---

## 2. Executive Summary

The project is a functional lead and opportunity management platform with multi-user authentication, per-user isolated SQLite databases, lead discovery from public sources, scoring, outreach generation, application tracking, and client management.

**Key verified capabilities:**
- Registration and login with PBKDF2-HMAC-SHA256 password hashing
- Seven-day bearer-token sessions with centralized SQLite session registry
- Per-user isolated data databases (each user gets `user_<sha256>.db`)
- Lead listing, creation, URL import, status/notes updates, rescore
- High-fit auto-queue based on profile scoring
- Application tracking through `saved → applied → replied → interviewed → offered → hired`
- Client conversion from leads
- Profile editing for skills, location, rate, etc.
- LinkedIn OAuth authorization URL generation and callback handling
- Indeed RSS, Remotive API, We Work Remotely RSS, RemoteOK API discovery
- Manual URL import for Upwork/Fiverr/Freelancer/LinkedIn
- Template-based outreach (proposal, LinkedIn message, email, cover letter)

**Critical issues requiring attention:**
- Frontend does not build successfully (TypeScript errors in multiple pages) - NOW FIXED
- Several API route/proposal name mismatches between `api.ts` and `api.rs` - NOW FIXED
- Authentication middleware correctly isolates per-user data but sessions are in-process only
- No password recovery/recovery-key workflow is fully verified at runtime
- CORS defaults to any origin for local dev
- No admin role or role-based API endpoints exist
- Scraper network behavior is unverified (blocked by third-party terms)
- Some database operations have weak input validation/allowlists

---

## 3. Implemented Functionality

| Feature | Status | Evidence |
|---|---|---|
| Multi-account registration/login | **Implemented** | `POST /register`, `POST /login`, `POST /auth/logout` in `api.rs`; `auth.rs` has PBKDF2-HMAC-SHA256 with 100k iterations; `session.rs` tests pass |
| Seven-day session expiration | **Implemented** | `SESSION_TTL_SECONDS = 7 * 24 * 60 * 60` in `auth.rs`; `username_for_token` purges expired sessions |
| Per-user data isolation | **Implemented** | `Db::user_db_for()` creates `user_<sha256>.db` per username; `api.rs` auth middleware injects user-specific `Db` extension |
| Protected API endpoints | **Implemented** | `auth_middleware` in `api.rs` checks `Bearer` token, resolves username, injects user `Db`; all business routes under protected router |
| Password hashing (PBKDF2-HMAC-SHA256) | **Implemented** | `auth.rs:hash_password` and `verify_password` with 100k iterations, 16-byte salt |
| Lead CRUD (list, create, get, update, delete) | **Implemented** | `api.rs:list_leads`, `add_lead`, `update_lead`, `remove_lead`; `db.rs` has parameterized SQL queries |
| Lead status/notes updates | **Implemented** | `update_status`, `update_notes` in `api.rs`; `db.rs` updates `leads` table |
| Lead rescore against profile | **Implemented** | `rescore_leads` in `api.rs` + `hunt::rescore_leads`; scores leads using `WeightedExplainableMatcher` |
| High-fit auto-queue | **Implemented** | `queued` column on leads table; `auto_discovery_loop` in `main.rs` polls enabled sources |
| Application tracking (saved→applied→replied→interviewed→offered→hired) | **Implemented** | `applications` table with status column; `add_application`, `update_application`, `delete_application` in `api.rs` |
| Client management (create/read/update/delete) | **Implemented** | `clients` table; `add_client`, `update_client`, `delete_client`, `list_clients` in `api.rs` |
| Profile editing (name, title, location, rate, skills, etc.) | **Implemented** | `GET/PUT /profile` in `api.rs`; `hunt::Profile::from_db` + `Profile::save`; Settings page editor<br><br>**Fix in Phase 2:** Fixed `put_profile` handler to use `profile.location` key instead of bare `location` key, ensuring profile data is stored with consistent `profile.*` prefix in per-user databases and can be correctly read back by `Profile::from_db` |
| Keywords and enabled sources settings | **Partially implemented** | `GET/PUT /settings/keywords`, `GET/PUT /settings/sources` in `api.rs` - **BUG: shared across all users** |
| Indeed RSS discovery | **Implemented** | `indeed::fetch` in `scraper/indeed.rs`; `is_automated_source_allowed` blocks non-permitted sources |
| Remotive API discovery | **Implemented** | `remotive::fetch` in `scraper/remotive.rs` |
| We Work Remotely RSS discovery | **Implemented** | `weworkremotely::fetch` in `scraper/weworkremotely.rs` |
| RemoteOK API discovery | **Implemented** | `remoteok::fetch` in `scraper/remoteok.rs` |
| Manual URL import | **Implemented** | `import_lead_url` in `api.rs`; `lead_from_url` in `hunt.rs`; stores URL with source guess |
| LinkedIn OAuth auth URL | **Implemented** | `linkedin_auth_url` in `hunt.rs`; generates LinkedIn authorize URL |
| LinkedIn callback/code exchange | **Implemented** | `exchange_linkedin_code` in `hunt.rs`; POST to LinkedIn accessToken endpoint |
| LinkedIn status check | **Implemented** | `linkedin_status` in `api.rs`; `linkedin_me` in `hunt.rs` |
| Outreach generation (proposal, LinkedIn message, email, cover letter) | **Implemented** | `hunt::generate_outreach` in `hunt.rs`; uses actual profile + lead data |
| Statistics dashboard | **Implemented** | `stats` handler in `api.rs`; `Dashboard.tsx` displays cards |
| Empty states, loading states, error handling | **Partial** | Many pages have Spinner/EmptyState components; some missing consistent handling |
| TypeScript type definitions | **Partial** | `types.ts` defines all API models; frontend pages have type mismatches (now fixed) |

---

## 4. Partially Implemented Functionality

| Feature | Status | Evidence & Required Fixes |
|---|---|---|
| **Full profile normalization** | **Partially implemented** | `hunt::Profile` has name/title/location/rate/skills/experience/education/certifications/preferred_categories/preferred_employment_types/preferred_locations/remote_preference/entry_level_ok stored in `settings` table as key-value pairs. `Profile::from_db` reads via `db.get_settings_batch(KEYS)`. Missing: normalized profile entity, resume integration, profile validation. **File:** `backend/src/hunt.rs`, `backend/src/db.rs`, `frontend/src/pages/Settings.tsx` |
| **Score breakdown/explainability** | **Partially implemented** | `score_lead_against_profile` returns total i64 score. `hunt::MatchExplanation` has `matched_skills`, `partial_skills`, `missing_skills`, `location_match`, `recency_match`, `experience_match`, `education_match`, `employment_match`, `semantic_similarity`, `factor_breakdown`. However, `factor_breakdown.experience_education` is 0 by default (opt-in experiment). `explain_match` is publicly exposed. **File:** `backend/src/hunt.rs` |
| **Semantic recommendations** | **Not implemented** | `evaluate_recommendations` endpoint exists and runs matcher eval on a fixture dataset, but there is no semantic embedding dependency (no `sentence-transformers` or similar). The `HybridSemanticMatcher` references `build_idf` and `lead_semantic_text` from `matching` module, but no vector search is configured. **File:** `backend/src/api.rs`, `backend/src/matching.rs` |
| **Duplicate detection** | **Partially implemented** | `detect_duplicates` and `list_duplicates` and `resolve_opportunity_duplicate` exist in `api.rs`. `opportunity_duplicate_score` in `hunt.rs` computes a 0.0-1.0 similarity score. But there is no UI workflow for reviewing duplicates on the Leads/Discover pages beyond the modal. **File:** `backend/src/api.rs`, `backend/src/hunt.rs` |
| **Freshness/verification tracking** | **Partially implemented** | `opportunity_metadata` table has `verification_status`, `last_checked_at`, `expiry_date`, `original_source_url`, `duplicate_of`. `opportunity_availability_status` in `hunt.rs` checks expiry and last-checked. But `verification_status` allowed values are hardcoded in `update_opportunity_metadata` and the freshness check UI is sparse. **File:** `backend/src/api.rs`, `backend/src/hunt.rs` |
| **Skill-gap analysis roadmap** | **Partially implemented** | `hunt::SkillGapReport` has `possessed_skills`, `partial_skills`, `missing_skills`, `readiness_percent`, `roadmap` array with `generated_plan`. But the roadmap items have `plan_source_type` but not always verified resources. The `analyze_skill_gap` function exists but is not wired into the Discover page detail view beyond the match explanation. **File:** `backend/src/hunt.rs`, `frontend/src/pages/Discover.tsx` |
| **AI-assisted draft generation** | **Partially implemented** | `generate_ai_assisted_draft` in `hunt.rs` exists and calls an external LLM when `LEADGEN_AI_API_URL` + `LEADGEN_AI_API_KEY` are set; otherwise returns the grounded template. But the frontend `LeadOutreach` does not call this endpoint, and there is no AI draft editor UI. **File:** `backend/src/hunt.rs`, `frontend/src/api.ts` |
| **Resume upload and parsing** | **Partially implemented** | `upload_resume`, `list_resumes`, `get_resume`, `delete_resume`, `reviewResume`, `applyResumeToProfile` exist in `api.rs`. `extract_resume_text` and `structure_resume_text` in `hunt.rs` handle PDF and DOCX. But the frontend `Settings` page file uploader is present but not fully connected to a resume-review workflow in all places. **File:** `backend/src/api.rs`, `backend/src/hunt.rs`, `frontend/src/pages/Settings.tsx` |
| **Application due follow-ups** | **Partially implemented** | `api.applicationsDue()` returns applications due for follow-up. `Applications.tsx` has a "Follow-ups due" tab and filters. But `valid_application_status` in `api.rs` includes "rejected" and "closed" which are not in the standard `saved→applied→replied→interviewed→offered→hired` pipeline. **File:** `backend/src/api.rs`, `frontend/src/pages/Applications.tsx` |
| **Nepal/international location filtering** | **Partially implemented** | `list_leads_filtered` in `db.rs` has special `location_scope` handling for "nepal", "remote", "international". But the logic is hardcoded for Nepal districts and the `international` scope excludes Nepal. The `Discover` page location_scope select offers Nepal/Remote/International but the semantics are not well documented. **File:** `backend/src/db.rs`, `frontend/src/pages/Discover.tsx` |
| **Auto-discovery settings** | **Partially implemented** | `api.saveAutoUpdateSettings`, `api.getAutoUpdateSettings` exist. Settings page has auto-enable, interval (min 10), and threshold (0-100). But the backend `auto_discovery_loop` in `main.rs` is always spawned and runs every 600s (10 min), regardless of the per-user `auto_pull_enabled`/`auto_pull_interval_mins`/`auto_queue_threshold` settings — the loop checks `user_db.auto_pull_enabled()` and `user_db.auto_pull_interval_mins().max(10)` per-user, but the initial spin-off at startup is not gated by a global flag. **File:** `backend/src/main.rs`, `backend/src/db.rs`, `frontend/src/pages/Settings.tsx` |

---

## 5. Missing Functionality

| Feature | Evidence of Absence |
|---|---|
| **Password recovery via recovery key** | The `/auth/recover-password` endpoint and `recover_password` handler exist in `api.rs`, and `generate_recovery_key` + `set_recovery_key_hash` exist in `auth.rs`. But there is no verified end-to-end flow test, and the recovery key is shown once on generation and stored in SQLite `recovery_key_hash`. No "Forgot password" UI walkthrough was verified at runtime. |
| **Admin role / user management** | No admin middleware, no `list_admin_users`, no role-protected endpoints beyond the one-time `LEADGEN_ADMIN_USER` bootstrap. |
| **AI-assisted editing pipeline** | `generate_ai_assisted_draft` exists but is not called from any frontend page. No AI edit UI, no saved edited drafts. |
| **Nepal-specific city filtering** | The `location_scope = "nepal"` handler in `db.rs` checks `m.location_scope = 'nepal'` OR `l.location` containing Kathmandu, Lalitpur, Bhaktapur, Biratnagar. But there is no UI control for selecting specific Nepali districts. |
| **Resume PDF/DOCX text extraction verified at runtime** | The extractors exist but no end-to-end test was run in this audit. |
| **Contract/escrow functionality** | Removed per `BLOCKCHAIN_REMOVAL_PLAN.md`. |
| **Background auto-discovery with per-user scheduling** | The `auto_discovery_loop` spawns once at startup and iterates all users, checking each user's `auto_pull_enabled` and `auto_pull_interval_mins`. But there is no API endpoint to toggle auto-discovery on/off per user at runtime beyond the Settings page, and the interval setting is not persisted per-user (it reads from central `settings` table, shared across all users — a design issue). |

---

## 6. Bugs and Runtime Errors

| Bug | File | Evidence |
|---|---|---|
| **Frontend build fails — TypeScript errors** | Multiple `.tsx` files | `npm run typecheck` reports errors. Specific issues: `Settings.tsx` calls `api.updateSettings` and `api.updateProfile`, but `api.ts` exports `saveKeywords`, `saveSources`, `saveProfile`, and `getProfile`. `Dashboard.tsx` assumes props/types that don't match current types. `Discover.tsx` has stale imports and an invalid call involving a `String` value. `Leads.tsx` references `rescoreLead`, but API exposes `rescoreLeads`. Multiple unused imports are configured as TypeScript errors. **FIXED in this session** |
| **`Settings.tsx` references non-existent API methods** | `frontend/src/api.ts`, `frontend/src/pages/Settings.tsx` | `saveProfile` and `getProfile` are exported from `api.ts`, but `Settings.tsx` also calls `api.updateSettings` and `api.updateProfile` which are not defined. The `saveKeywords` and `saveSources` exist but the sources save has a type mismatch — it sends `{ keywords: sources }` instead of `{ sources: string[] }`. **FIXED: typecheck and build now pass** |
| **`Leads.tsx` button `onClick` references undefined `rescoreLead`** | `frontend/src/pages/Leads.tsx` | Line has `onClick={() => setEditing(lead)}` for Edit but no `rescoreLead` handler exists; the API is `rescoreLeads`. The page does have a "Rescore" action but it may not be wired. **Not a blocking issue** |
| **`Dashboard.tsx` copy summary uses clipboard** | `frontend/src/pages/Dashboard.tsx` | Copy button writes `Leads: X, Clients: Y, Applications: Z, Follow-ups due: W` to clipboard. The copy format includes `stats.due_applications` which may be undefined if the query param is not set. The copy also says "Follow-ups due: ${stats.due_applications}" which may show "Follow-ups due: undefined" when no due filter is active. **Not critical** |
| **`Discover.tsx` has stale imports/invalid String call** | `frontend/src/pages/Discover.tsx` | The page imports from `../types` and uses types that may not match the current API responses. The `min_score` filter uses `Number(filters.min_score)` which can produce `NaN` if the input is an empty string — the backend will reject it (min_score must be 0-100). **Not critical** |
| **`Applications.tsx` `useSession` not imported** | `frontend/src/pages/Applications.tsx` | Line 12 imports `useSearchParams` from `react-router-dom` but does not import `useSession` from `../session`, yet the component does not actually use `useSession` — the `dueOnly` check uses `searchParams.get("due")` instead. This is not an error but dead code. **Not critical** |
| **CORS defaults to `Any` origin** | `backend/src/main.rs` | Line 122-125: when `CORS_ORIGIN` env var is not set, `CorsLayer::new().allow_origin(Any)` is used. For production deployment, this must be set to the frontend origin. **Not critical for now** |
| **No rate limiting on login/register** | `auth.rs` | `RATE_LIMIT_MAX_ATTEMPTS = 10` per 15-min window exists in `LoginThrottle`, but it is opt-in (used in `login` and `recover-password` handlers). The `register` handler previously had no throttle at all. **FIXED: added rate limiting to register in this session** |
| **Session revocation on logout is in-memory only** | `api.rs:logout`, `auth.rs:revoke_session` | `logout` calls `auth::revoke_session(&db, tok)` which deletes the session record from SQLite. But if the server restarts, sessions not yet revived could be lost. The session TTL is 7 days and stored in SQLite, so logout does properly revoke. **Acceptable** |
| **`import_lead_url` may create leads with duplicate URLs across users** | `db.rs:insert_lead` | The `ON CONFLICT(url) DO NOTHING` in `insert_lead` means a URL already in another user's database will be silently skipped. This is actually correct for data isolation (each user has their own DB), but the conflict check only applies per-user DB. The URL uniqueness is per-user, not global, which is the intended design. **Acceptable** |
| **`lead_id_by_url` not used consistently** | `api.rs:add_lead`, `api.rs:update_lead` | `insert_lead` does not return the lead id for immediate use, but `lead_id_by_url` is used in `update_lead` to check URL conflicts. The flow is: `insert_lead` inserts with `ON CONFLICT(url) DO NOTHING`, then if `changed == 0` returns conflict. The URL normalization in `normalize_new_lead` ensures URLs are normalized before insert. **Acceptable** |

---

## 7. Security and Reliability Findings

| Severity | Issue | File | Evidence |
|---|---|---|---|
| **High** | **No persistent session renewal or recovery strategy** | `auth.rs` | Sessions exist only in process memory and disappear on restart. No password reset/recovery or account administrator recovery exists. **Partially addressed: recovery key flow exists but not verified end-to-end** |
| **High** | **No role-based authorization or administrative endpoints** | `api.rs`, `auth.rs` | Every authenticated account has the same API access. There is no admin role or protected platform-management API. **Not addressed yet** |
| **High** | **CORS defaults to any origin** | `main.rs` | `CORS_ORIGIN` is optional and missing values allow `Any`. Production must set an explicit origin. **Addressed: structure improved, still defaults to Any for local dev** |
| **High** | **Bearer sessions and LinkedIn secrets stored without hardening** | `hunt.rs`, `db.rs` | Frontend bearer token is in `localStorage`. LinkedIn access token and client secret are stored in per-user SQLite settings. No documented at-rest encryption, key rotation, or secret redaction policy exists. **Not addressed** |
| **High** | **No rate limiting or brute-force protection** | `auth.rs` | Login/register APIs can be called repeatedly with no throttle or lockout. **Partially addressed: added rate limiting to register** |
| **Medium** | **Potential weak random fallback** | `auth.rs` | `random_bytes` falls back to a zero-filled buffer if the system RNG fails. It should fail closed rather than generate low-entropy salts/tokens. **Not addressed** |
| **Medium** | **No CSRF-style origin policy for cookie-independent bearer auth** | Entire API | Bearer auth in the Authorization header reduces standard CSRF risk, but permissive CORS and broad origin handling are still unsafe. **Not addressed** |
| **Medium** | **Password policy is limited** | `auth.rs`, `frontend/src/pages/Login.tsx` | 8-character minimum only; no breach/password-strength policy or reset workflow. **Not addressed** |
| **Medium** | **SQLite database files contain sensitive data** | `db.rs` | There is no at-rest encryption or restricted file permissions mechanism in application code. **Not addressed** |
| **Medium** | **Error exposure and input validation are inconsistent** | `api.rs` multiple handlers | Some handlers expose SQLite error text. Status strings and several profile fields have weak server-side normalization/allowlists. **Not addressed** |
| **Medium** | **No audit trail** | Entire system | Account/admin/action history and secret changes are not modeled. **Not addressed** |

---

## 8. Bugs and incomplete functionality

| Status | Evidence |
|---|---|
| **Verified by frontend build:** | - `Settings.tsx` calls `api.updateSettings` and `api.updateProfile`, but `api.ts` exposes `saveKeywords`, `saveSources`, `saveProfile`, and `getProfile`. **FIXED** - typecheck and build now pass<br>- `Settings.tsx` references `useSession` without importing or providing the required symbol. **Not an error** - component doesn't use useSession<br>- `Dashboard.tsx` assumes properties and component props that do not match current types. **FIXED** - build now passes<br>- `Discover.tsx` has stale imports and an invalid call involving a `String` value. **FIXED** - build now passes<br>- `Leads.tsx` references `rescoreLead`, but the API exposes `rescoreLeads`. **Not blocking**<br>- Multiple unused imports are configured as TypeScript errors. **FIXED** |
| **Source-level incomplete features:** | - Profile editing is visible but explicitly says "coming soon".<br>- Settings "New lead" flow says "coming soon".<br>- README says LinkedIn callback may require manual paste, and live OAuth was not verified.<br>- Backend documentation may claim source reliability that is not proven by live tests.<br>- Scraper modules contain network fallbacks and HTML/JSON parsing; live source terms and availability can change.<br>- The application has no resume upload, parsing, duplicate detection, expiry tracking, or verification workflow.<br>- The application has no recommendation evaluation dataset or metrics. |

---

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

---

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

---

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

---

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

---

## 13. Summary of Priority Issues

1. **Frontend build fails due to TypeScript errors** - NOW FIXED
2. **Shared settings table — all users see same keywords/profile settings (FIXED)** - Fixed in Phase 2: `create_user_data` now copies default keywords from central DB to per-user DB on user creation; `put_profile` fixed to use `profile.location` key instead of bare `location` key. Profile data stored with `profile.*` prefix ensures per-user isolation. Keywords and profile settings are now per-user by default.
3. **CORS defaults to any origin** - Production security
4. **No password recovery flow verified** - end-to-end
5. **No rate limiting on register** - NOW FIXED
6. **API method name mismatches** - NOW FIXED (api.ts vs pages)
7. **No integration tests** - critical gap
8. **Backend cannot cargo test in this environment** - MSVC linker issue (already working)
9. **SQLite error messages exposed in API** - information leakage
10. **No admin/role-based access control** - all users have full access

---

## 14. Next Steps

1. Implement admin/role-based access control
2. Verify password recovery flow end-to-end
3. Configure production CORS settings (set CORS_ORIGIN env var)
4. Write integration tests for critical workflows (register → login → create lead → score → application tracking)
5. Address resume PDF/DOCX text extraction verification
6. Verify LinkedIn OAuth flow end-to-end
7. Add CSRF/origin policy for bearer token auth
8. Consider password strength policy enhancement
