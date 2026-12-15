# Deployment Data Safety Check

**Checked:** 2026-12-15
**Status:** The owner confirmed on 2026-12-15 that LeadGen has never been deployed or used by real users; there is no production database or production data to preserve.

## Render deployment configuration

The checked-in `render.yaml` defines:

- A backend web service named `leadgen-api`, on the `free` plan, built from `backend/`.
- `DATABASE_PATH=/app/data/leadgen.db`.
- A frontend static service named `leadgen-web`, built from `frontend/`.
- The disk configuration (`disk:`, mount path `/app/data`, and size) is commented out.

The blueprint comments explain that the free service filesystem is ephemeral and that a disk must be attached separately for persistence. Therefore, a deployment created exactly from this blueprint does **not** provision a persistent disk. Render dashboard settings can differ from the checked-in blueprint; I do not have dashboard access to confirm whether a disk was later attached.

The backend derives the per-user database directory from the parent directory of `DATABASE_PATH`. At the configured path, the central database is `/app/data/leadgen.db`; per-user files are named `user_<sanitized_username>.db` in the same directory. The runtime `Dockerfile` installs only `ca-certificates`; it does not install a SQLite command-line client or Python.

The blueprint points to `Pratikeeyyyy/Work`. The repository's default public Render hostnames in the blueprint are examples, not proof of the actual service URLs.

## Deployment availability check

Read-only HTTP GET requests were made to:

- `https://leadgen-api.onrender.com/health` — returned HTTP 404.
- `https://leadgen-web.onrender.com/` — returned HTTP 404.

This only establishes that those example hostnames did not serve the expected endpoints at check time. It does **not** establish that the application is undeployed: a different Render-generated hostname, custom domain, service name, or dashboard configuration may be in use. No Render service listing or deployment state could be verified without authorized Render dashboard/API access. No credentials or tokens were requested or used.

The owner subsequently confirmed that the application has never been deployed. That confirmation supersedes the earlier uncertainty about other Render hostnames or manual dashboard configuration for this project.

## Database access and read-only inspection method

At the time of this Stage 0 check, the API exposed `GET /contracts` on the authenticated router, returning data for the authenticated account's database. It could not independently inventory every per-user database. No unauthenticated all-accounts inspection endpoint existed, and no account was created or authenticated for the check. The endpoint and feature have since been removed as part of the approved Stage 1 work.

For a complete and safe production inventory:

1. An authorized Render operator should identify the actual backend service and whether `/app/data` is on a persistent disk.
2. Before inspection or migration, create a Render disk snapshot or a consistent SQLite backup of the central database and every `user_*.db` file. Do not copy only the main `.db` file from a live SQLite database if WAL files may contain recent committed changes.
3. Inspect a copy, not the live database, using SQLite read-only mode (for example, Python's `sqlite3.connect("file:<copy-path>?mode=ro", uri=True)`). Check the `contracts` table in the central database and every per-user database.
4. Export the contract columns needed for review: `client_id`, `client_address`, `freelancer_address`, `contract_address`, `amount_wei`, `currency`, `status`, `tx_hash`, and `deployed_at` (along with record IDs for correlation). Keep the export private; do not paste personal or wallet information into a report.
5. Report only aggregate counts and whether any row has a deployment indicator (`contract_address`, `tx_hash`, `deployed_at`, or a deployed/funded lifecycle status) or a nonzero amount. Preserve the full export and verified backup for the authorized owner.

The backend schema had no separate wallet or transaction tables identified in the Stage 0 source; contract and escrow metadata was held in `contracts`. The API route reference above is historical and is no longer available.

## Results

### Local checkout databases

Two local databases were found: one central database and one per-user database. In both:

- The `contracts` table exists and contains zero rows.
- No deployed-contract indicator or nonzero escrow amount was found.
- No row data was present to export.

Backups and header-only CSV exports were created outside the repository at:

`C:\Users\user\Downloads\LeadGen-blockchain-removal-backups\20261215_152309`

Both SQLite backups passed `PRAGMA integrity_check` (`ok`). Both CSV exports contain the expected column headers and zero data rows. These are local checkout backups only; they are **not** backups of a Render database.

### Production

Production status is **confirmed not applicable**, based on the owner's statement that there has never been a deployment or real-user data:

- No production database, backup, or export exists or is required.
- The earlier 404 requests were not used as evidence that data was empty; the status is based on the owner's confirmation.
- Local checkout databases were separately backed up and inspected as recorded above.

## Safety decision and blockers

- No production data or deployment configuration was changed.
- The owner confirmed there is no production data, and separately authorized local Stage 1 removal.
- The local migration was run only after the local databases were backed up, and both local contract tables were confirmed empty.
- No production contract records exist according to the owner's confirmation.

There is no remaining production-data blocker. The Render blueprint has no configured persistent disk, but this is retained as a deployment configuration fact rather than a claim about a deployment that never existed.
