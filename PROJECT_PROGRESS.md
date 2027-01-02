# LeadGen Project Progress

This file is the current milestone summary. It supersedes earlier task lists that described unimplemented or broken features before the final completion work.

## Completed milestones

### Milestone 1 — Security and database safety

- Per-user SQLite connection lifecycle and account deletion/re-registration safeguards implemented.
- Regression test covers deletion followed by same-username registration.
- User isolation, role checks, and application event/legacy initialization covered by tests.
- No existing database was migrated as part of the milestone.

### Milestone 2 — Database initialization

- Fresh registry and user databases initialize repeatably from the current schema.
- Schema relationships, constraints, indexes, and `application_events` initialization have disposable-database coverage.
- Account registration and application status/event history are covered by backend tests.
- Legacy compatibility remains only for supported local development data; no new migration framework was introduced.

### Milestone 3 — Missing user workflows

- Connected editable application assistance and password recovery to the UI.
- Scheduled discovery honors enabled automated-source preferences and polling intervals.
- Client conversion, supported opportunity metadata, freshness display, and follow-up validation were completed.

### Milestone 4 — Integrated end-to-end verification

- Completed the synthetic-account journey through registration, profile, PDF/DOCX review, opportunity import, recommendations, drafts, applications, follow-ups, clients, recovery, authorization, deletion/re-registration, and logout.
- Fixed the missing Leads-to-client conversion action and a tablet responsive-breakpoint issue.
- Verified responsive routes at desktop/tablet/mobile widths in Chromium; did not contact live opportunity providers.

### Milestone 5 — Readiness and academic documentation

- Corrected currency display for explicit currency strings and added tests.
- Portaled shared modals out of app stacking contexts and verified resume-review close behavior in a narrow browser viewport.
- Updated active documentation and added the academic project guide.
- Reviewed deployment configuration; no deployment was performed.

## Evidence and boundaries

The current test suite verifies implementation behavior, not external provider reliability, hiring outcomes, production security, or recommendation quality on real data. The evaluation fixture is synthetic. Browser evidence is from Chromium and disposable SQLite data.

Current checked commands: `cargo check`, `cargo test`, `npm.cmd test`, `npm.cmd run build`, and `git diff --check`. Exact counts are recorded in [PROJECT_STATUS.md](PROJECT_STATUS.md).

## Open work before public deployment

1. Require a non-empty exact `CORS_ORIGIN` and validate production origin configuration.
2. Provide durable SQLite storage and backup/restore rehearsal; do not run multiple worker instances without coordination.
3. Sanitize database/internal error responses and review logging/privacy.
4. Add trusted proxy-aware/IP rate limits in addition to account-scoped throttling.
5. Review storage protection for profile, resume, OAuth, and recovery data.
6. Run a deployment rehearsal, provider policy review, and broader cross-browser/load checks.
7. Expand independently reviewed recommendation labels before making accuracy claims.

Do not use a local pre-existing SQLite file for tests. See [SETUP.md](SETUP.md).
