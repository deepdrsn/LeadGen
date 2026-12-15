# Blockchain Removal Impact Plan

**Status:** Approved and implemented on 2026-12-15. The plan remains as a record of scope and migration decisions.

## 1. Scope and findings

The revised LeadGen product excludes blockchain, cryptocurrency, MetaMask/wallet connections, smart-contract escrow, and on-chain payment handling.

The current blockchain feature is not isolated to one page. It crosses the frontend application shell, client-linked contract CRUD, dashboard statistics, assistant responses, SQLite schema, Rust API and models, Solidity/Hardhat sources, dependencies, tests, and setup/deployment documentation.

The ordinary career workflow is independent and should remain: opportunity/lead discovery and import, candidate profiles and resumes, recommendations, client management, lead-to-client conversion, and application tracking.

### Critical data note

Removing LeadGen's integration does not remove contracts already deployed to a blockchain and cannot recover or return funds. Before migrating any real user database, inspect its contract records and export contract addresses, transaction hashes, amounts, counterparties, and statuses. If a deployment is live or funds may remain locked, users need to manage it outside LeadGen before the app loses its wallet/escrow controls.

## 2. Affected files and recommended disposition

### Frontend blockchain implementation

| File | Impact | Recommendation |
|---|---|---|
| `frontend/src/lib/escrow.ts` | ethers contract factory, deployment, chain explorer, read/write lifecycle methods | Remove. No replacement blockchain service. |
| `frontend/src/lib/wallet.tsx` | EIP-1193/MetaMask connection, provider, account and chain state | Remove. Remove `WalletProvider` from application bootstrap. |
| `frontend/src/pages/Contracts.tsx` | Contract creation, ETH amounts, addresses, wallet deployment, state machine, disputes, refunds, chain links | Remove as escrow UI. Preserve `Clients.tsx` and the separate client CRUD workflow. |
| `frontend/src/lib/FreelanceEscrow.json` | Generated ABI and bytecode | Remove with contract integration. |
| `frontend/src/components/WalletButton.tsx` | Connect/disconnect MetaMask UI | Remove from desktop and mobile layouts. |
| `frontend/src/lib/escrow.test.ts` | Explorer URL tests for chain explorers | Remove; replace with career-workflow tests where appropriate. |
| `frontend/src/main.tsx` | Wraps all routes in `WalletProvider` | Remove the wallet provider wrapper; preserve router and toast providers. |
| `frontend/src/App.tsx` | Lazy-imports and routes `/contracts` | Remove the import and route. Retain all other routes. |
| `frontend/src/components/Layout.tsx` | Contracts navigation, wallet controls, escrow tagline, shield-like logo icon | Remove contracts link and wallet controls; replace brand tagline/icon with career/opportunity language. Keep Clients navigation. |
| `frontend/src/pages/Dashboard.tsx` | Displays `total_contracts` contract card | Remove this card and its statistic. Do not remove client/application/opportunity stats. |
| `frontend/src/pages/Login.tsx` | Escrow feature bullet, escrow-funded demo chip, crypto copy, contract icon reuse | Replace with accurate opportunity, resume, recommendation, skill-gap, or application-management messaging. Remove demo-like escrow chip. |
| `frontend/src/lib/assistant.ts` | Greetings, help, client answer, escrow/payment classifier, answer text and suggested question | Remove chain/payment explanations and wallet instructions. Keep client answers, but remove their claim that escrow/contracts follow conversion. Add responses for opportunity recommendations, resume extraction, skills and application tracking. |
| `frontend/src/components/AskPratik.tsx` | Default stats include `total_contracts`; greeting and prompt copy mention escrow | Remove contract statistic and rewrite copy/prompts around supported career functionality. |
| `frontend/src/components/Icon.tsx` | `wallet` and shield-style `contracts` glyphs; contract glyph also reused as brand/login icon | Remove wallet glyph if no other usage remains. Replace `contracts` uses with a relevant generic icon (such as briefcase); then remove the obsolete icon key. |
| `frontend/src/api.ts` | Contract request types and `/contracts` wrappers | Remove contract API methods and imports. Keep client methods. |
| `frontend/src/types.ts` | `ContractRow`, `NewContract`, and `Stats.total_contracts` | Remove escrow contract types and statistic. Retain `Client`, `NewClient`, `Lead`, and `Application` models. |
| `frontend/src/lib/format.ts` | `formatWei` and `shortAddress` are escrow/wallet helpers | Remove `formatWei` and `shortAddress` if no other use remains. Preserve general date/time/tag helpers. |
| `frontend/src/lib/format.test.ts` | Tests for `formatWei` and `shortAddress` | Remove those cases; retain and run non-chain formatting tests. |
| `frontend/src/pages/Clients.tsx` | No direct wallet or contract dependency | Retain unchanged except for any copy that may refer to contracts if found during implementation. It manages ordinary client records. |

`Contracts.tsx` depends on `Clients` data only to select a client for creating an escrow record. This is a one-way UI dependency, not a dependency of client management itself. No client CRUD endpoint should be removed because of this feature removal.

### Backend API, models and SQLite

| File | Impact | Recommendation |
|---|---|---|
| `backend/src/api.rs` | `/contracts` list/create, `/contracts/:id/deploy`, `/contracts/:id/status`; fallback stats includes `total_contracts` | Remove contract routes, request DTOs, handlers and contract count fallback field. Keep `/clients`, `/leads/:id/to-client`, applications, stats and all opportunity APIs. |
| `backend/src/models.rs` | `Contract`, `NewContract`, and `Stats.total_contracts` | Remove contract DTOs and contract count. Keep client and application models. |
| `backend/src/db.rs` | Creates `contracts`; contract CRUD/status/deployment methods; contract-address migration; default keywords include blockchain/solidity; stats query counts contracts; row mapper and status test | Remove contract schema/query/migration/stat/mapping/test code. Preserve `clients` and `leads` relations. Update initial default keywords to omit chain-oriented defaults, without rewriting custom user keywords. |
| `backend/README.md` | Describes escrow management and contract tests/dependencies | Rewrite the description and test coverage around the career platform. |
| `backend/Cargo.toml` | No direct blockchain dependency found | No blockchain package removal is required here. |

#### Database schema currently coupled to escrow

The `contracts` table currently stores:

- `client_id` foreign key to `clients`
- `client_address`
- `freelancer_address`
- `contract_address`
- `title`
- `amount_wei`
- `currency` (default ETH)
- lifecycle `status`
- `tx_hash`
- `deployed_at`
- notes and creation time

There are no other application tables that reference `contracts`. The table references `clients`, but `clients` is used by its own API/UI and by lead conversion; those client capabilities must stay.

The `total_contracts` count is included in backend `Stats`, frontend shared `Stats`, dashboard, and assistant fallback stats.

#### Migration requirements

1. Add an explicit schema migration/version for existing databases; do not rely on editing only the initial `CREATE TABLE` statement.
2. Before destructive change, detect existing `contracts` rows in every database file and offer/export a backup. User data is stored in both the central database schema and per-user `user_<username>.db` files because the shared initializer creates the same tables in each.
3. If any deployed contract or nonzero amount is recorded, stop for user/operator review. Removing the app integration does not cancel that contract or make held funds safe.
4. Recommended retention policy: export relevant legacy records to a user-controlled, clearly labeled archive, then transactionally drop `contracts` after explicit confirmation. Do not silently discard contract/transaction metadata.
5. Apply the migration to the central DB and every existing per-user DB. Preserve users, profiles/settings, leads, clients, applications, resumes, opportunity metadata and duplicate-review data.
6. Remove the old migration which conditionally adds `contract_address`; it must not run after the `contracts` table is dropped.
7. Verify foreign-key integrity and client CRUD after migration. Keep lead-to-client conversion working.
8. For default settings, remove only the known seeded `blockchain`/`solidity` terms from the untouched default keyword value. Do not automatically delete custom search terms: “blockchain developer” could be a user's desired opportunity search category and is not wallet/payment functionality.

### Solidity and Hardhat project

The complete contract-specific package is under `contracts/`:

- `contracts/contracts/FreelanceEscrow.sol`
- `contracts/hardhat.config.js`
- `contracts/package.json`
- `contracts/package-lock.json`
- `contracts/scripts/deploy.js`
- `contracts/test/escrow.test.js`
- `contracts/.env.example`
- `contracts/README.md`
- generated Hardhat artifacts/cache and local `node_modules` when present

Recommendation: remove the tracked Solidity/Hardhat project and its deploy/test/configuration instructions after preserving any desired academic/archive copy and confirming there are no active contract records requiring user action. The ignored/generated `contracts/node_modules`, artifacts, and cache are not source functionality; do not treat them as application source or commit them.

### Dependencies

| Manifest/lockfile | Blockchain dependency | Planned change |
|---|---|---|
| `frontend/package.json` | `ethers` runtime dependency | Remove only after all imports and wallet/escrow usages have been removed and frontend build/tests pass. |
| `frontend/package-lock.json` | Locked frontend dependency graph includes ethers | Regenerate using the repository's npm workflow after package change; review lockfile diff. |
| `contracts/package.json` | Hardhat, toolbox, dotenv and related packages | Remove with the contract package. |
| `contracts/package-lock.json` | Hardhat/ethers and EVM dependency graph | Remove with the contract package. |
| `backend/Cargo.toml` / `Cargo.lock` | No Ethereum, wallet, or chain client dependency found | No blockchain dependency change indicated. |

Do not remove `ethers` from the frontend until `rg` confirms there are no remaining imports or `window.ethereum`/chain calls. Some Hardhat packages bring their own ethers versions; removing the standalone contracts project removes that dependency tree separately.

### Documentation and deployment references

Update or remove stale blockchain instructions in:

- Root `README.md`: remove escrow vision, lifecycle, contract run/deploy section, `/contracts` endpoints, close-with-escrow flow, and Solidity/ethers stack entry. Retain the frontend/backend run instructions and all non-chain API docs.
- `SETUP.md`: remove contracts test instruction and remove contract data from account-isolation descriptions. Keep backend/frontend steps and opportunity source guidance.
- `DEPLOY.md`: remove Sepolia contract setup/deployment/verification and “Escrow” deployment verification bullets. Keep Render frontend/backend deployment.
- `backend/README.md`: remove escrow coverage claims and contract endpoint descriptions.
- `frontend/README.md`: remove ethers, wallet, escrow feature/source file, and wallet flow references.
- `contracts/README.md`: remove with the contracts package.
- `ARCHITECTURE.md`: remove the blockchain package/boundary from the target architecture and remove the current contracts page/wallet data flow. Retain clients.
- `PROJECT_AUDIT.md`, `FEATURE_STATUS.md`, `IMPLEMENTATION_ROADMAP.md`: update previously audit-specific blockchain status to the new approved disposition after implementation.
- `.opencode/STATE.md`: historical notes may remain as a chronological record, but current “completed feature” summaries should be clearly marked historical or updated. Do not confuse historical records with active product instructions.
- `.gitignore`: remove Hardhat-specific artifact/cache patterns only if the tracked contracts directory is removed and those patterns have no other purpose.

## 3. What to retain and what replaces the removed feature

### Retain

- Candidate and opportunity profile information.
- Lead/opportunity records, public-source discovery, manual import and original source URLs.
- Skills, fit scoring, resume upload and reviewable extraction.
- Applications, follow-ups, analytics, client CRUD, and lead-to-client conversion.
- Client contact details and ordinary notes/preferences.
- Existing Rust/Axum, SQLite and React/TypeScript architecture.

### Remove

- ETH/cryptocurrency payment handling and amounts.
- Wallet discovery, connect/disconnect and MetaMask requirements.
- Smart-contract deployment, reads, lifecycle actions, disputes and refunds.
- Contract addresses, chain IDs/explorer URLs, transaction hashes and escrow lifecycle statuses.
- Contract records and their API/DB models, after export/migration policy.
- Blockchain-focused assistant copy and setup/deployment instructions.

### Appropriate replacement

The product should lead users from opportunity discovery to application tracking:

1. Save or import an opportunity and preserve its original source URL.
2. Explain recommendation fit and missing skills.
3. Generate editable, profile-grounded application assistance.
4. Track application status, interviews, follow-ups and outcomes.
5. Retain client management for users who convert a lead or opportunity to a client.

Do not replace escrow with fake payment guarantees, pseudo-escrow, wallet fields, or claims that LeadGen submits an application. If a later requirement needs non-financial freelance project tracking, treat that as a separate user-approved feature; do not silently repurpose the old contracts feature.

## 4. API and frontend compatibility changes

Remove:

- `GET /contracts`
- `POST /contracts`
- `POST /contracts/:id/deploy`
- `PATCH /contracts/:id/status`

Keep:

- `GET/POST /clients` and `GET/PUT/DELETE /clients/:id`
- `POST /leads/:id/to-client`
- All leads/discovery, profile/resume, matching and application APIs

API clients that still call `/contracts` will receive 404 after removal. Frontend navigation to `/contracts` should be removed and the existing catch-all route should route old bookmarks to the dashboard or a not-found page. Remove contract fields and `total_contracts` from response types and JSON stats; downstream API clients must adjust to the revised stats shape.

## 5. Breaking changes and risks

- Existing UI bookmarks and external API clients that depend on `/contracts` stop working.
- Existing SQLite contract records could be lost if the migration drops the table without export/approval.
- Users could be unable to interact with funds in a deployed escrow through LeadGen after wallet code is removed; on-chain contracts remain deployed.
- `Stats.total_contracts` removal is a JSON/API contract change.
- Frontend lockfile changes can be large; verify that ethers is absent from the direct app dependency graph after package update.
- Assistant behavior and login marketing copy change; update related tests/snapshots if present.
- Historical docs or `.opencode/STATE.md` may still mention the old feature; distinguish history from current instructions rather than claiming the project never had blockchain support.
- Avoid broad string-based removal of “contract” because it can mean an employment contract or ordinary job contract type, and the scraper may encounter these words in opportunity descriptions.

## 6. Implementation sequence after approval

1. Inventory all existing databases and contract rows; identify deployed addresses and transactions. Export/backup before migration.
2. Remove frontend wallet provider, wallet button, escrow page/helpers/artifact, route/nav/dashboard/login/assistant references, and associated types/API methods.
3. Remove backend contract endpoints/models/queries/stat field/test and implement a versioned migration to archive/drop legacy `contracts`.
4. Remove Solidity/Hardhat tracked files and contract-only docs/config references.
5. Remove `ethers` only after frontend source searches show no remaining direct usage; update `package.json` and lockfile.
6. Keep the existing clients page/API, lead conversion, opportunity discovery, and application tracking.
7. Update root/backend/frontend/deployment/architecture/status documentation.
8. Run source searches to confirm no active wallet, chain, escrow or cryptocurrency feature remains; review legitimate job-category references individually.
9. Run backend tests, frontend unit tests/build, database migration tests on a copy of an old schema, and end-to-end checks for clients, leads, opportunity discovery and applications.

## 7. Required verification

- Search frontend/backend/docs for active references to `ethers`, `window.ethereum`, MetaMask, wallet, chain ID, escrow, deployment, tx hash, contract addresses, ETH/wei, and `/contracts`.
- Ensure any remaining “contract” references are ordinary opportunity/employment terminology or clearly labeled historical documentation.
- Verify fresh DB schema does not create `contracts`.
- Verify an old DB migrates safely, preserves `clients`, leads and applications, and exports/removes contract data according to the confirmed policy.
- Verify startup works for both the central DB and multiple per-user DB files.
- Verify dashboard stats no longer require a contract count and still show application/client/opportunity analytics.
- Verify routes, nav, mobile layout, login page and assistant contain no wallet/escrow UI or unsupported payment claims.
- Run backend unit/integration tests and frontend tests/build.
- Test lead-to-client conversion, client CRUD/deletion, opportunity imports/discovery, resumes/recommendations, and application tracking after migration.
- If any on-chain records exist, separately validate the user's external process for managing them before removing the old UI. LeadGen tests cannot prove funds were returned.
