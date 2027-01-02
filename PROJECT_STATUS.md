# LeadGen Project Status

**Snapshot:** 2027-01-02
**Project state:** milestones 1–4 completed; milestone 5 documentation/readiness work completed in this worktree. Not deployed. Changes remain uncommitted.

## Implementation status

| Area | Status |
|---|---|
| Authentication, session lifecycle, recovery | Implemented; synthetic UI/API flows tested. |
| Per-account data isolation | Implemented; backend and two-account browser/API checks passed. |
| Profile and preferences | Implemented; save/reload tested. |
| PDF/DOCX resume extraction and review | Implemented; representative synthetic PDF and DOCX uploads, review, confirmation, and profile merge tested. Extraction quality across varied real documents is not established. |
| Opportunity discovery | Manual import tested. Scheduled discovery honors account source preferences and polling interval in code/tests; live provider reliability was not tested. |
| Recommendations | Deterministic weighted heuristic with explanations; synthetic opportunity scoring tested. Real-world accuracy is unverified. |
| Application drafts | Editable profile/listing-based templates tested; external applications are never submitted automatically. |
| Applications and follow-ups | Creation, status changes, event history, scheduling, and due filtering tested. |
| Client management | CRUD and lead conversion tested. |
| Admin | User list, role controls, deletion, last-admin protection, and authorization tested. |
| Currency display | Explicit currencies such as `NPR 1000` now remain intact; bare amounts use their stored/default currency. Regression tests and browser checks added. |
| Resume-review modal | Modal is now portaled outside the app stacking context; responsive browser close-button check passed. |

## Validation evidence

Latest Milestone 5 validation:

- `cargo check` — passed.
- `cargo test` — 111 passed, 0 failed.
- `npm.cmd test` — 37 passed.
- `npm.cmd run build` — passed.
- `git diff --check` — passed; Git may report line-ending conversion warnings for existing Rust files.
- Browser verification used a disposable SQLite database and fictional data. The earlier full journey covered registration through account deletion/re-registration. Milestone 5 also verified `NPR 1000` in Discover and Leads and closed the resume-review modal at a narrow viewport.

Compiler warnings are non-fatal and include existing unused/dead-code warnings. Browser verification was Chromium-only. No live external source was contacted.

## Database state and safety

The application uses a central account/session registry database and separate hashed per-user SQLite databases. Startup initializes schema and runs retained compatibility steps; `application_events` is part of the current per-user schema and older databases are backfilled with a single current-state event per application, not reconstructed historical transitions.

Milestone tests used disposable databases only. Existing local databases were not opened, modified, migrated, or deleted. Do not start the backend with an existing database until its owner has approved the migration and a backup/rehearsal plan.

## Deployment readiness

Suitable for a controlled local academic demonstration with synthetic data. **Not ready for public deployment** without persistent storage, explicit restrictive CORS configuration, reviewed secret handling, safer API error responses, trusted-network rate limiting, backup/restore procedures, single-worker scheduling policy, and a deployment rehearsal.

See [DEPLOY.md](DEPLOY.md) for the concrete review and blockers.

## Remaining limitations

- No evidence of real-world recommendation accuracy or successful hiring outcomes.
- Provider uptime, policy compliance details, and live feed parsing were not verified.
- Resume extraction is not guaranteed for scans, unusual layouts, or all PDF/DOCX variants.
- SQLite data and stored integration credentials are not application-encrypted at rest.
- The default backend CORS behavior allows any origin when `CORS_ORIGIN` is absent or blank.
- Some backend error responses include database error details.
- No production deployment, load test, or cross-browser test was performed.
