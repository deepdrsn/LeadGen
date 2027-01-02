# Local Setup and Safe Demonstration

LeadGen is a Rust/Axum backend and React/Vite frontend. Use fictional data for demonstrations. The backend performs schema initialization and compatibility work at startup; never point it at an existing local database unless you have reviewed and approved that operation.

## Prerequisites

- Rust stable toolchain and Cargo.
- Node.js 20+ and npm.
- PowerShell on Windows (use `npm.cmd` where PowerShell blocks `npm.ps1`).

## Start the backend with a fresh disposable database

In PowerShell terminal 1:

```powershell
Set-Location D:\LeadGen\backend
$demoRoot = Join-Path $env:TEMP ("LeadGen-demo-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $demoRoot | Out-Null
$env:DATABASE_PATH = Join-Path $demoRoot "registry.sqlite"
$env:BIND = "127.0.0.1:8080"
$env:CORS_ORIGIN = "http://127.0.0.1:5173"
cargo run
```

The backend creates the registry and hashed per-user databases under that new temporary directory. The explicit `BIND` keeps this demo on loopback. Keep the terminal open.

## Start the frontend

In PowerShell terminal 2:

```powershell
Set-Location D:\LeadGen\frontend
npm.cmd ci
$env:VITE_API_URL = ""
$env:VITE_API_PROXY_TARGET = "http://127.0.0.1:8080"
npm.cmd run dev
```

Open `http://127.0.0.1:5173`. The Vite development server proxies API calls to the backend. Register a fictional account; the first account in a fresh registry is assigned the administrator role.

To start a separate clean demo, generate a new `$demoRoot`; do not reuse an existing project database path. No migration or destructive cleanup command is needed to run tests.

## Configuration notes

- `DATABASE_PATH`: central registry path; hashed user files are created beside it. Default is `leadgen.db` relative to the backend working directory.
- `BIND`: listen address and port; it overrides `PORT`. The application otherwise uses `PORT`, then `0.0.0.0:8080`.
- `CORS_ORIGIN`: comma-separated allowed origins. If absent or blank, the backend allows any origin; set an explicit value outside local same-origin proxy development.
- `LEADGEN_ADMIN_USER`: promotes an existing matching account only if no admin exists; it does not disable first-account bootstrap or override an existing admin.
- LinkedIn credentials configured in Settings are stored in the account's SQLite settings. Treat those database files as sensitive.
- `.env.example` is a reference template, not loaded automatically by the Rust process. Vite reads its own frontend environment/configuration.

Do not put real passwords, recovery keys, OAuth secrets, API keys, or personal resumes in the repository or test data.

## Checks

Run each command from its project directory:

```powershell
Set-Location D:\LeadGen\backend
cargo check
cargo test

Set-Location D:\LeadGen\frontend
npm.cmd test
npm.cmd run build

Set-Location D:\LeadGen
git diff --check
```

Backend tests use isolated temporary databases. Do not start the backend without explicitly setting a disposable `DATABASE_PATH` when you are unsure what the default path would open.

## Data and migration safety

Current schema initialization is repeatable on fresh databases. Compatibility code remains for older local development databases, including per-user file naming and additive schema changes. The application-history upgrade may backfill `application_events`. For any real existing data, make verified backups and rehearse on copies first; startup against an existing database is not part of this setup guide.
