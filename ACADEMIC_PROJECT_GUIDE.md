# LeadGen Academic Project Guide

**Project title:** An Intelligent Career Opportunity Discovery, Recommendation and Management System
**Project:** LeadGen
**Academic use:** BCA 8th-semester project support document
**Evidence boundary:** This guide describes the current implementation and verified synthetic tests. It does not claim real-world recommendation accuracy, guaranteed hiring outcomes, or live provider reliability.

## 1. Project overview and objectives

LeadGen is a web application prototype intended to help a candidate organize a job-search workflow. A user maintains a professional profile, reviews information extracted from a resume, discovers or imports opportunities, sees a profile-fit explanation, prepares editable application text, tracks applications and follow-ups, and manages client records.

The objectives are to:

1. Keep a candidate's opportunity and application records in one workspace.
2. Provide an explainable, deterministic profile-fit heuristic rather than an unexplained rank.
3. Keep resume extraction under user review before profile merge.
4. Support manual opportunity entry and a limited allowlist of public feeds/APIs.
5. Record application status and follow-up history without automatically submitting applications.

## 2. Problem statement and proposed solution

Candidates may manage profile details, job links, resumes, application status, and reminders in separate files or services. This makes it difficult to compare an opportunity with a candidate profile and to remember the next action.

LeadGen proposes a single-user workspace per account. It stores candidate and opportunity data, computes a transparent fit score from configured profile/listing signals, gives a breakdown of matched/partial/missing skills and other factors, and records the application workflow. It is an organizational aid; it cannot establish that a listing is open, guarantee a match, or predict that an employer will hire a candidate.

## 3. Requirements

### Functional requirements

- Register, log in, log out, and recover an account with a single-use recovery key.
- Enforce account-specific data access and role-protected administrator operations.
- Edit profile details and discovery preferences.
- Upload supported PDF/DOCX resumes, inspect extracted fields, confirm them, and explicitly merge them into the profile.
- Import an opportunity manually and view/edit supported details.
- Optionally discover from the allowlisted public RSS/API sources when the account enables scheduled discovery.
- Score and explain profile fit.
- Generate an editable application draft from available profile/listing facts; let the user copy and submit it independently.
- Track applications, statuses, events, follow-up dates, clients, and lead conversion.

### Non-functional requirements and current boundaries

- Per-account business data isolation: implemented and tested with synthetic accounts.
- Repeatable fresh SQLite initialization: implemented and tested using disposable databases.
- Resume upload limits and review gate: implemented; representative synthetic PDF/DOCX paths tested.
- Responsive interface: checked in Chromium at desktop, tablet, and mobile widths; other browsers unverified.
- Data durability, at-rest encryption, availability, production performance, and public deployment: not established.
- Recommendation quality: no real-world accuracy requirement can be claimed from the synthetic fixture.

## 4. Architecture and technology stack

```text
React/TypeScript browser
        | JSON/multipart API; Bearer session
        v
Rust/Axum backend
  |-- account/session registry SQLite
  |-- isolated per-user SQLite databases
  |-- profile, resume, matching, application and admin routes
  |-- optional scheduled discovery worker
  `-- allowlisted public RSS/APIs; manual URL import
```

- **Backend:** Rust, Axum, Tokio, rusqlite with bundled SQLite, serde.
- **Frontend:** React 18, TypeScript, Vite, Tailwind CSS, React Router.
- **Resume handling:** PDF text extraction and DOCX archive/XML extraction with input limits and a review workflow.
- **Automated testing:** Rust unit/router tests; Vitest and Testing Library.

See [ARCHITECTURE.md](ARCHITECTURE.md) for module and data-flow detail.

## 5. Recommendation algorithm

The production algorithm is `WeightedExplainableMatcher` in `backend/src/matching.rs`. It normalizes known skill aliases and compares candidate skills with skills inferred from opportunity metadata/text. A required skill can be classified as matched, partially transferable, or missing; partial contributes half credit to the skill ratio. When no identifiable opportunity skills exist, a limited text fallback is used.

The score is bounded to 0–100 and is a sum of heuristic factors:

- **Skills:** up to 75 points when optional preferences/experimental factors are absent; the allocated skill maximum is reduced when other factors are enabled.
- **Location/remote fit:** up to 15 points.
- **Posting recency:** up to 10 points for an opportunity posted within 14 days.
- **Configured employment/category preferences:** up to 10 points when configured.
- **Experience/education:** an opt-in experimental path only; excluded from normal production scoring.

The returned explanation includes matched, partial, and missing skills and applicable factor reasons. `KeywordBaselineMatcher` and `HybridSemanticMatcher` exist for comparison/evaluation; they are not the production auto-queue matcher. The score is not a probability, quality guarantee, or hiring recommendation validated on real outcomes.

## 6. Database design overview

The central SQLite registry stores account identity, password hashes, roles, persistent sessions, and authentication-failure records. Each account's business data is held in its own hashed-filename SQLite database in the registry's directory.

Per-user data includes:

- `leads` and `clients`;
- `settings` for profile and discovery preferences;
- `resumes`;
- `applications` and `application_events`;
- opportunity freshness/verification metadata and duplicate-review records.

Foreign keys, indexes, repeatable schema initialization, and history behavior have automated test coverage on fresh/disposable databases. The `application_events` compatibility backfill creates one current-state event for an old application; it cannot recover unknown historical transitions. Existing local databases were not opened or migrated for this project milestone.

## 7. Security and authentication overview

- Passwords are PBKDF2-HMAC-SHA256 hashed; bearer session tokens are opaque and stored in the central SQLite database with expiry/renewal behavior.
- Login and recovery attempts use account-scoped persistent throttling.
- Auth middleware maps a valid session to the user's separate database; admin endpoints verify role and protect the final administrator.
- Recovery keys are single-use; users must store them securely outside the application.
- SQLite data and provider credentials stored through user settings are not application-encrypted at rest.
- The backend allows any CORS origin if `CORS_ORIGIN` is absent or blank. Public deployment must set exact origins.
- Some database errors include internal detail in HTTP responses; this requires hardening before public exposure.

The application is suitable for a controlled local demonstration with fictional data, not for unreviewed public use.

## 8. Testing methodology and results

### Method

1. Run backend checks and automated tests using their disposable test databases.
2. Run frontend component tests and a TypeScript/production build.
3. Exercise the browser/API workflow with synthetic accounts and a disposable SQLite database.
4. Test validation failures, account isolation, fresh account registration after deletion, resume review, and responsive layout.
5. Do not contact live opportunity providers or use real personal information in the test journey.

### Results

Latest command results are listed in [PROJECT_STATUS.md](PROJECT_STATUS.md). The verified browser journey covered registration/login, profile/preferences, synthetic PDF/DOCX extraction and review, manual import, score explanation, editable drafts, application updates/history, follow-ups, clients/conversion, recovery, isolation, admin authorization, deletion/re-registration, and logout.

Milestone 5 regression checks additionally verified `NPR 1000` displays without an incorrect USD prefix in Discover and Leads. A synthetic resume-review dialog opened and its close button worked at a narrow viewport after moving the shared modal to a portal.

Limits: browser automation used Chromium only; no live feed was requested; no deployed environment, production data, real users, or load test was used.

## 9. Limitations and future enhancements

- Validate recommendation quality using a larger, independently reviewed and documented dataset before publishing accuracy claims or changing weights.
- Evaluate live provider access only after reviewing each source's terms, rate limits, and permitted access; add reliability monitoring only if appropriate.
- Test more resume layouts and communicate extraction uncertainty.
- Harden CORS defaults, client-facing errors, trusted proxy/IP throttling, secret handling, data-at-rest protection, backups, and multi-instance worker behavior before deployment.
- Test additional browsers, deployment persistence, recovery procedures, and representative load.
- Keep external application submission and paid AI integrations out of scope unless separately reviewed and approved.

## 10. Suggested diagrams and screenshots for the final report

Suggested artifacts to create from the actual application:

1. System context/container architecture diagram: browser, API, registry DB, per-user DBs, and permitted external feeds.
2. ER diagram showing account registry boundaries and per-user lead/client/application/event relations.
3. Registration/login and authorization sequence diagram.
4. Resume upload → extraction → review → confirmation → profile merge flow.
5. Recommendation pipeline diagram, including factors and explanation output.
6. Application lifecycle and follow-up/event-history flow.
7. Screenshots of registration/login, profile/preferences, resume review, Discover score explanation, editable draft disclaimer, Applications history, Clients conversion, and admin user management.

Use synthetic accounts/listings in screenshots. Do not include passwords, recovery keys, tokens, real resumes, or real personal contact information.

## 11. Suggested final demonstration sequence

1. Register a fictional account and show the authenticated workspace.
2. Edit a synthetic profile and discovery preferences.
3. Upload a prepared synthetic PDF or DOCX, inspect extracted data, confirm it, and merge it.
4. Manually import a fictional listing; explain that no general page scraping is implied.
5. Show score factors and matched/partial/missing skill explanation.
6. Open an application draft, edit it, and point out that it is not automatically submitted.
7. Track the opportunity, change application status, schedule/log a follow-up, and show event history.
8. Convert a lead to a client and show the Clients list.
9. Briefly show admin role controls and explain per-user isolation.
10. Finish with limitations: synthetic evaluation, unverified live source reliability, no production deployment, and required hosting safeguards.

## References

No academic or external references are asserted by this guide. For the final report, consult and cite the official project/library documentation and any research papers actually used; record author, title, version/date, URL or DOI, and access date from the sources themselves. Do not cite this guide as evidence of external research or measured recommendation accuracy.
