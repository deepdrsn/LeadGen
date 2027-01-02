# LeadGen Feature Status

Status definitions: **Implemented** means the code path exists; **Tested** means the specified behavior was exercised by automated or browser/API verification; **Partial** means only a bounded path was verified; **Unverified** means evidence is absent. These labels do not imply production readiness.

| Feature | Status | Evidence and limits |
|---|---|---|
| Registration, login, logout | Implemented; tested | Synthetic browser journey, session invalidation, validation errors. |
| Password recovery | Implemented; tested | Recovery UI/API and one-time-key reuse rejection tested with fictional account data. |
| Admin users and roles | Implemented; tested | Admin UI, role changes, deletion, last-admin protection, non-admin 403. |
| Per-user data isolation | Implemented; tested | Separate user databases and two-account browser/API checks. |
| Profile and discovery preferences | Implemented; tested | Profile, keywords, source preferences and interval settings persisted in the browser flow. |
| PDF/DOCX resume extraction | Implemented; tested on synthetic files | Review/confirmation/merge tested. Varied real documents, scanned PDFs, and extraction accuracy are not verified. |
| Manual opportunity import | Implemented; tested | URL validation, listing edit, and local synthetic listing display. Import stores user-provided listing details; it is not a general page scraper. |
| Automated discovery | Implemented; partially verified | Worker checks enabled state, interval, and source allowlist. Only Indeed RSS, Remotive, We Work Remotely RSS, and RemoteOK are permitted automated sources. Live provider availability and live parsing were not tested. |
| Freshness and verification labels | Implemented; tested as metadata/UI | Labels represent stored expiry/check/verification metadata; they do not prove an external listing is currently available. |
| Weighted recommendation | Implemented; synthetic-tested | Deterministic 0–100 heuristic with matched/partial/missing-skill and other factor explanations. No real-world accuracy claim is supported. |
| Evaluation matchers | Implemented for evaluation | Keyword baseline and TF-IDF hybrid are evaluation utilities; weighted explainable matcher is used for production scoring. Test fixture is small/synthetic. |
| Application assistance | Implemented; tested | Editable, copyable templates use available profile/listing facts. User must review and submit independently; no automatic submission. |
| Application tracking/history | Implemented; tested | Creation, status changes, follow-up scheduling, due filtering and history persistence tested. Legacy applications receive a current-state seed event; past transitions cannot be recovered. |
| Client CRUD and conversion | Implemented; tested | UI CRUD and lead conversion to client; converted lead status is updated. |
| Currency formatting | Implemented; regression-tested | Explicit codes/symbols are preserved; bare amounts are formatted using the stored currency or USD default. |
| Resume review modal | Implemented; browser-checked | Portal avoids the app topbar stacking context; narrow viewport close action tested. |
| LinkedIn OAuth | Present but unverified | OAuth routes/configuration exist; external identity-provider flow was not exercised. Not required for core local demo. |
| Optional AI-compatible helper | Not part of verified user workflow | Helper/configuration exists in source but no current verified UI/API workflow uses it. No external AI service was called. |
| Public deployment | Unverified/not ready | No deployment or production security/load test was performed; see [DEPLOY.md](DEPLOY.md). |

## Deliberately absent / future enhancements

- Automatic external application submission.
- Paid AI services as a required dependency.
- Real-world recommendation evaluation or claims of hiring success.
- Provider uptime guarantees or live verification of each listing.
- Production-grade notification, multi-instance worker coordination, and large-scale analytics.
