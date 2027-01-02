# LeadGen

LeadGen is an academic career-opportunity discovery and application-management prototype. It lets a candidate maintain a profile, review extracted resume details, save opportunities, view explainable profile-fit signals, prepare editable application drafts, and track applications and clients.

**Current scope:** local academic demonstration with synthetic data. The project has not been deployed or evaluated with real job seekers. Automatic discovery depends on external public feeds and was not live-verified during the end-to-end test. A score is a heuristic, not a probability of employment.

## What is implemented

- Username/password registration, login, logout, recovery-key flow, and role-gated admin user management.
- Per-user SQLite data files for leads, clients, applications, resumes, and preferences.
- PDF/DOCX extraction with review and confirmation before profile merge.
- Manual opportunity import and a scheduled worker limited to selected public-feed/API sources.
- Fit-score explanations, editable application templates, lead/client workflows, and application event history.
- Follow-up scheduling and due filtering.

See [FEATURE_STATUS.md](FEATURE_STATUS.md) for what was tested, partially verified, or not verified.

## Technology

- Backend: Rust, Axum, Tokio, rusqlite/SQLite.
- Frontend: React 18, TypeScript, Vite, Tailwind CSS.
- Tests: Rust unit/router tests; Vitest and Testing Library.

## Run a safe local demonstration

Use the isolated temporary-database instructions in [SETUP.md](SETUP.md). Do not point the backend at a pre-existing SQLite file unless it has been backed up and you have explicitly approved database migration. The backend defaults to `leadgen.db` in its working directory and performs initialization/upgrades at startup.

## Validation

```powershell
Set-Location D:\LeadGen\backend
cargo check
cargo test

Set-Location D:\LeadGen\frontend
npm.cmd ci
npm.cmd test
npm.cmd run build

Set-Location D:\LeadGen
git diff --check
```

## Documentation

- [Setup and isolated local run](SETUP.md)
- [Architecture](ARCHITECTURE.md)
- [Current status and test evidence](PROJECT_STATUS.md)
- [Feature verification matrix](FEATURE_STATUS.md)
- [Academic project guide](ACADEMIC_PROJECT_GUIDE.md)
- [Deployment readiness assessment](DEPLOY.md)
- [Developer handoff](DEVELOPER_HANDOFF.md)

No public deployment is configured as a completed or production-ready service. Review [DEPLOY.md](DEPLOY.md) before considering hosting.
