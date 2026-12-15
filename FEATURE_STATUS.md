# LeadGen Feature Status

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
| Session expiration | Partially implemented | Seven-day TTL exists in memory only |
| Session renewal | Not implemented | No refresh or sliding renewal |
| Password recovery | Not implemented | No reset flow |
| User roles | Not implemented | No role table or authorization policy |
| Profile settings | Partially implemented | Stored in key/value settings, not normalized |
| Per-user isolation | Implemented but needs improvement | Separate SQLite files; not a shared tenant model |

## Resume and profile intelligence

| Feature | Status | Notes |
|---|---|---|
| Manual profile fields | Partially implemented | Skills, location, experience, education and certifications exist |
| Resume upload | Not implemented | No route or storage |
| PDF/DOCX validation | Not implemented | No file validation |
| Resume parsing | Not implemented | No parser |
| Extracted skill review | Not implemented | No extracted-data workflow |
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
| Duplicate detection | Not implemented | No duplicate model or similarity workflow |
| Freshness verification | Partially implemented | Posting date exists; no expiry/last check/status model |
| Admin source management | Not implemented | No role or review workflow |

## Recommendation and career assistance

| Feature | Status | Notes |
|---|---|---|
| Weighted score | Partially implemented | Skills, location and recency only |
| Match explanation | Not implemented | Score has no matched/missing factor output |
| Missing skills | Not implemented | No structured skill-gap result |
| Partial skills | Not implemented | No compatibility normalization |
| Education/experience weighting | Not implemented | Profile fields exist but matching does not use them |
| Semantic similarity | Not implemented | No embeddings or semantic module |
| Recommendation evaluation | Not implemented | No curated dataset or metrics |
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

## Inherited client and contract features

| Feature | Status | Notes |
|---|---|---|
| Client CRUD | Implemented but needs improvement | Existing but not core revised scope |
| Lead-to-client conversion | Implemented but needs improvement | Existing but may be removed or deprioritized |
| Contract records | Implemented but needs improvement | Database/API exist |
| ETH escrow contract | Fully implemented and tested | 9 Hardhat tests pass |
| Wallet/deployment UI | Partially implemented | Frontend code exists; build integration currently needs verification |
| Backend chain verification | Not implemented | Deployment metadata is accepted; no independent chain verification |

## Inherited UI

| Feature | Status | Notes |
|---|---|---|
| Frontend test suite | Fully implemented and tested | 26 Vitest tests pass in 4 files |
| Frontend production build | Broken | TypeScript build currently fails |
| Vite development server | Fully implemented and tested | Serves HTTP 200 at localhost |
| Settings profile editing | Broken | UI says coming soon and calls mismatched API methods |
| Lead new-import UI | Partially implemented | Import/import API likely exists, but UI contains coming-soon/new-lead mismatch |
| Dashboard | Broken | Type mismatches prevent production build |
| Discover | Broken | Stale types/APIs prevent production build |
| Leads | Broken | Stale API name and type mismatch prevent production build |
| Contracts/wallet | Not fully verified | Contract tests pass; frontend build fails |

## Test and documentation status

| Area | Status | Notes |
|---|---|---|
| Frontend unit/component tests | Fully implemented and tested | 26 tests pass |
| Frontend build | Broken | TypeScript errors found |
| Contract tests | Fully implemented and tested | 9 Hardhat tests pass |
| Backend tests | Blocked | Not executed due missing `link.exe`/MSVC linker |
| Backend live runtime | Blocked | Backend could not be linked/start in this environment |
| Security testing | Not implemented | No automated authorization/security suite |
| Recommendation evaluation | Not implemented | No dataset or metrics |
| API integration tests | Not implemented | No verified live API suite |
| Academic diagrams | Documented but not implemented | Master plan requires, repository lacks them |
