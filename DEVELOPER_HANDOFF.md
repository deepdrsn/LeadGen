# Developer Handoff

## Current state

LeadGen is a local academic prototype built with Rust/Axum, SQLite, React, TypeScript, and Vite. Milestones 1–5 have been completed in the current worktree. The project is not deployed, and the worktree contains uncommitted changes from the approved milestones. Do not reset or discard them.

## Source map

- `backend/src/api.rs`: HTTP routes, validation, authentication and admin boundaries.
- `backend/src/auth.rs`: password hashing, persistent bearer sessions, recovery and rate-limit helpers.
- `backend/src/db.rs`: central/user schemas, SQLite initialization, compatibility, account deletion, and data queries.
- `backend/src/hunt.rs`, `backend/src/matching.rs`: resume/opportunity helpers, production score, explanation and evaluation algorithms.
- `backend/src/scraper/`: automated-source allowlist and public feed/API clients.
- `frontend/src/api.ts`: frontend API client.
- `frontend/src/pages/`: application workflows, including Settings and admin UI.

## Safe local workflow

Follow [SETUP.md](SETUP.md). Always set an explicit new temporary `DATABASE_PATH` before starting the backend. Use synthetic data, loopback binding, and no live source scraping for routine verification. Never run the app against an existing SQLite file without explicit database review and approval.

## Verification

See [PROJECT_STATUS.md](PROJECT_STATUS.md) for latest exact test counts and evidence. The full synthetic user journey was tested in Chromium using disposable databases. Real provider availability, real-world recommendation performance, other browsers, load, and deployed operation remain unverified.

## Important constraints

- Preserve the per-user database isolation and account-deletion lock/eviction behavior.
- Keep account registry and user databases together under persistent storage.
- Do not remove legacy compatibility without a data inventory and approval.
- Do not claim provider reliability, recommendation accuracy, or automatic application submission.
- Public deployment is not ready; consult [DEPLOY.md](DEPLOY.md).
- No commits, pushes, migrations, or deployments are authorized by this handoff.
