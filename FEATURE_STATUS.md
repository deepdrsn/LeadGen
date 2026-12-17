# LeadGen Feature Status

## Post-audit implementation update

### UI/UX redesign update

- A single semantic light theme now replaces the competing palette and automatic dark-mode overrides.
- Shared application shell, page headers, surfaces, forms, tables, modals, and loading states are more consistent.
- Lead search is debounced to reduce repeated API requests.
- Lead URL import, Discover scraping, application tracking, and profile editing now use real existing API routes instead of placeholder controls.
- A 300 ms search debounce and smaller compiled CSS are implemented; live browser timing and viewport verification remain follow-up work.

The following inherited audit gaps have been implemented since the initial audit:

- Frontend TypeScript and Tailwind build mismatches were fixed.
- Sessions are now stored in the central SQLite database and survive backend restarts.
- Account role migration and role-gated `/admin/users` APIs were added.
- PDF/DOCX resume upload, 10 MB validation, SQLite storage, text extraction and review JSON were added.
- Opportunity metadata, freshness timestamps, verification states and duplicate-review records were added.
- Match explanations now expose matched skills, missing skills, location and recency factors.
- Dashboard statistics now include due applications, status distribution and 30-day application trends.

Status meanings follow the master plan:

- **Fully implemented and tested:** verified code and successful execution.
- **Implemented but needs improvement:** implementation exists but has quality, integration, or security gaps.
- **Partially implemented:** only a subset or a prototype exists.
- **Documented but not implemented:** mentioned in documentation but absent from code.
- **Broken:** verified not to work or fail required build tests.
- **Not required in revised project:** inherited feature excluded from the revised scope.

## Authentication and account management

| Feature | Status | Notes |
|---|---|---|
| Registration | Implemented but needs improvement | Validation exists; no email verification or recovery |
| Login | Implemented but needs improvement | PBKDF2 verification exists; no throttle |
| Logout | Implemented but needs improvement | Revokes in-memory token |
| Session expiration | Implemented but needs improvement | SQLite-backed seven-day TTL survives restarts; renewal policy remains to be expanded |
| Session renewal | Not implemented | No refresh or sliding renewal |
| Password recovery | Not implemented | No reset flow |
| User roles | Not implemented | No role table or authorization policy |
| Profile settings | Partially implemented | Stored in key/value settings, not normalized |
| Per-user isolation | Implemented but needs improvement | Separate SQLite files; not a shared tenant model |

## Resume and profile intelligence

| Feature | Status | Notes |
|---|---|---|
| Manual profile fields | Partially implemented | Skills, location, experience, education and certifications exist |
| Resume upload | Implemented but needs improvement | PDF/DOCX multipart upload and per-user SQLite storage are implemented |
| PDF/DOCX validation | Implemented but needs improvement | 10 MB limit and format detection are implemented; content validation should be expanded |
| Resume parsing | Partially implemented | PDF text extraction and DOCX XML text extraction are implemented |
| Extracted skill review | Implemented but needs improvement | Structured review JSON and frontend display are implemented; explicit correction workflow remains |
| Employment/location preferences | Not implemented | No structured preference model |

## Opportunity discovery

| Feature | Status | Notes |
|---|---|---|
| Indeed RSS | Implemented but needs improvement | Parser exists; live behavior unverified |
| Remotive public source | Implemented but needs improvement | Parser exists; live behavior unverified |
| We Work Remotely public source | Implemented but needs improvement | Parser exists; live behavior unverified |
| RemoteOK public source | Implemented but needs improvement | Parser exists; live behavior unverified |
| Upwork | Partially implemented | Legacy RSS/fallback/degradation exists |
| Fiverr | Partially implemented | Defensive JSON/HTML parsing exists |
| Freelancer | Partially implemented | API-style parser exists |
| Manual URL import | Implemented but needs improvement | API exists; metadata/freshness validation incomplete |
| Nepal and location filters | Not implemented | Location is only free text |
| Duplicate detection | Implemented but needs improvement | Normalized similarity candidates are stored for manual review; automatic merge remains disabled |
| Freshness verification | Implemented but needs improvement | Metadata tracks expiry, last check, verification status and original source URL |
| Admin source management | Not implemented | No role or review workflow |

## Recommendation and career assistance

| Feature | Status | Notes |
|---|---|---|
| Weighted score | Implemented but needs improvement | Deterministic 0–100 score: skills (75), location (15), and posting recency (10); matching is word-boundary-aware and duplicate profile skills are ignored |
| Match explanation | Implemented but needs improvement | API exposes matched and missing skills plus location and recency factors |
| Missing skills | Implemented but needs improvement | Match explanation identifies profile skills absent from an opportunity |
| Partial skills | Not implemented | No compatibility normalization |
| Education/experience weighting | Not implemented | Profile fields exist but matching does not use them |
| Semantic similarity | Not implemented | No embeddings or semantic module |
| Recommendation evaluation | Partially implemented | Synthetic fixture has 2 profiles, 6 fictional opportunities, and 12 manual labels. Test-calculated Precision@3 is 0.667 and Recall@3 is 1.000; this is a harness smoke result, not a real-world quality claim |
| Template proposal/LinkedIn/email | Implemented but needs improvement | Offline and profile-based, but template quality is limited |
| AI assistance | Not implemented | No optional AI API integration |
| Editable generated content | Partially implemented | Frontend can display/copy generated text in some areas; no persisted draft workflow |

## Application management

| Feature | Status | Notes |
|---|---|---|
| Application records | Implemented but needs improvement | Core database/API exists |
| Status lifecycle | Implemented but needs improvement | States exist, but revised status set and server validation need alignment |
| Follow-up dates | Implemented but needs improvement | Fields and due endpoint exist |
| Notes | Implemented but needs improvement | Lead/application notes exist |
| Interview/outcome dates | Partially implemented | Some fields exist; UI/backend coverage may be incomplete |
| Documents | Not implemented | No resume/document storage |
| Automatic submission | Not implemented | No integration; not recommended |
| Analytics dashboard | Partially implemented | Basic counts/source/technology stats exist |
| Status distribution | Not implemented | No revised distribution endpoint |
| Trends over time | Not implemented | No time-series analytics |

## Client management and blockchain removal

| Feature | Status | Notes |
|---|---|---|
| Client CRUD | Retained | Client records remain available independently of escrow |
| Lead-to-client conversion | Retained | Won leads can still be converted to client records |
| Contract records and API | Removed | `/contracts` routes/models and the SQLite table are removed |
| Smart-contract escrow | Removed | Solidity/Hardhat package and escrow lifecycle UI are removed |
| Wallet connection | Removed | No MetaMask provider, wallet controls, or ethers dependency remains |
| Legacy database migration | Implemented | Drops an empty legacy table; startup stops for export/review if any contract records remain; preserves career data and custom keywords |

## Inherited UI

| Feature | Status | Notes |
|---|---|---|
| Frontend test suite | Fully implemented and tested | 19 Vitest tests pass in 4 files after blockchain-specific tests were removed |
| Frontend production build | Fully implemented and tested | TypeScript check and Vite production build pass |
| Vite development server | Fully implemented and tested | Serves HTTP 200 at localhost |
| Settings profile editing | Broken | UI says coming soon and calls mismatched API methods |
| Lead new-import UI | Partially implemented | Import/import API likely exists, but UI contains coming-soon/new-lead mismatch |
| Dashboard | Broken | Type mismatches prevent production build |
| Discover | Broken | Stale types/APIs prevent production build |
| Leads | Broken | Stale API name and type mismatch prevent production build |

## Test and documentation status

| Area | Status | Notes |
|---|---|---|
| Frontend unit/component tests | Fully implemented and tested | 19 tests pass |
| Frontend build | Fully implemented and tested | TypeScript check and production build pass |
| Contract tests | Removed | Solidity/Hardhat feature and test suite were removed |
| Backend tests | Fully implemented and tested | 64 tests pass, including no/all/partial skill matches, duplicate skills, missing location/date, future dates, score bounds, and queue stability |
| Backend live runtime | Partially verified | `/health` returned `ok`; stored sessions were rejected and the default repository-local per-user database contains 0 opportunities. The running process may use an environment-overridden database path, so live Rescore could not be verified against its data |
| Backend build | Blocked | `cargo build` could not replace the executable while the existing backend was running; retry after it is stopped normally |
| Backend type-check | Fully implemented and tested | `cargo check` passed |
| Rust formatting check | Failing baseline | `cargo fmt --check` reports broad pre-existing formatting differences; unrelated files were not reformatted |
| Security testing | Not implemented | No automated authorization/security suite |
| Recommendation evaluation | Partially implemented | A small synthetic manually labelled fixture and Precision@K/Recall@K calculation are tested; a larger independently reviewed dataset and baseline comparison remain |
| API integration tests | Not implemented | No verified live API suite |
| Academic diagrams | Documented but not implemented | Master plan requires, repository lacks them |
