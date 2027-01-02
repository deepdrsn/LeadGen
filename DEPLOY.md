# Deployment Readiness Assessment

## Current decision

**Not ready for public deployment.** The current repository includes a Render Blueprint, but it has not been deployed or verified. The application is suitable for a controlled local academic demonstration with synthetic accounts/data. Do not treat the presence of `render.yaml` as proof of deployment readiness.

## Configuration review

- **Backend binding:** `BIND` overrides `PORT`; otherwise the server uses `PORT`, then `0.0.0.0:8080`. Use `127.0.0.1` locally. Hosted service configuration must bind the host-provided port.
- **CORS:** when `CORS_ORIGIN` is absent or blank, the backend allows any origin. Public configuration must provide the exact HTTPS frontend origin(s); never leave it blank.
- **Frontend API URL:** `VITE_API_URL` is compiled into the static build. Vite's development proxy does not exist in the production bundle. A hosted frontend must be built with the correct API URL.
- **Secrets:** the backend does not load `.env` files itself. Set environment variables in the process/host. Do not commit credentials. LinkedIn credentials saved through Settings live in user SQLite settings and are not application-encrypted.
- **Authentication:** passwords are PBKDF2-HMAC-SHA256 hashed; bearer sessions persist in the central SQLite database with a seven-day expiry and renewal. Failed login/recovery attempts have account-scoped limits. There is no trusted proxy/IP-based throttling.
- **First administrator:** first-account bootstrap grants admin privileges. Create/secure that account in a controlled setup before public exposure. `LEADGEN_ADMIN_USER` only promotes an existing account when no admin exists.
- **API errors:** some SQLite errors are returned with internal database details. Sanitize client responses and retain appropriate server-side diagnostics before public use.

## Render and persistence review

`render.yaml` describes one Rust Docker web service and one Vite static site. It is configuration only; no service has been provisioned by this task.

The backend stores the registry and hashed per-user databases in the directory containing `DATABASE_PATH`. The Blueprint's `/app/data` directory is ephemeral unless a persistent disk is attached. Without durable storage, restart/redeploy can erase the SQLite files. Provision and test a mounted disk before storing accounts or other data.

The database contains sensitive profile, resume, application, password-hash, session, recovery, and potentially OAuth data. SQLite WAL/SHM files must also remain on the same durable volume. Define encrypted-volume, access, backup, restore, retention, and incident-response policies. A single local SQLite file is not a horizontal multi-instance store. Multiple backend instances may also run duplicate background discovery workers.

## Required work before a public deployment

1. Restrict CORS and test the exact hosted origins; reject empty production configuration.
2. Provide durable storage and rehearse backup/restore with copies; verify WAL/SHM handling.
3. Sanitize internal errors and review logs for secrets or personal data.
4. Review data-at-rest protection and retention for resume/profile/OAuth/recovery data.
5. Add trusted proxy-aware/IP limits, secure first-admin bootstrap, and operational monitoring.
6. Prevent duplicate scheduler work if more than one backend process can run.
7. Verify provider terms, request behavior, rate limits, and error handling before enabling any live source.
8. Perform staging/deployment, cross-browser, security, and load tests using synthetic accounts first.

## Academic local run

Use the isolated temporary-database commands in [SETUP.md](SETUP.md). No deployment, commit, push, or migration is part of the Milestone 5 work.
