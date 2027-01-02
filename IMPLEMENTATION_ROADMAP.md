# LeadGen Implementation Roadmap

## Completed

| Milestone | Outcome |
|---|---|
| 1. Security and database safety | Per-user connection eviction/deletion safety, same-username re-registration regression, authorization/isolation review, safe event/legacy migration coverage. |
| 2. Database initialization | Repeatable fresh registry/user schemas and application event history validated with disposable databases. |
| 3. User workflows | Application assistance, password recovery, scheduled-source preferences, conversion, opportunity metadata/freshness, and follow-up paths integrated. |
| 4. End-to-end verification | Synthetic browser/API journey tested; Leads conversion UI and responsive Discover overflow fixed. |
| 5. Readiness and academic documentation | Currency formatter and modal stacking fixes, focused regression tests, active docs reconciled, academic guide prepared. |

## Next priorities

These are recommendations for a future approved stage, not committed scope:

1. **Deployment security:** restrict CORS by default for hosted configuration; sanitize internal database errors; review secret and personal-data storage; add trusted proxy-aware request limits.
2. **Durability:** attach persistent storage, define backup/restore/retention, and test recovery from a copy. Do not migrate a local database without explicit approval.
3. **Worker coordination:** avoid duplicate background discovery when running more than one backend instance, or document and enforce a single instance.
4. **Provider reliability:** review source terms, test public feed behavior in an approved environment, and report provider failures accurately.
5. **Recommendation evidence:** enlarge and independently review a labelled dataset; publish reproducible metrics and limits before changing weights or claiming accuracy.
6. **Resume quality:** test varied document layouts, malformed files, and scanned PDFs; communicate extraction uncertainty.
7. **Compatibility and operations:** test additional browsers, deployment configuration, logs, backups, and representative load.

Keep the current Rust/Axum, SQLite, and React/TypeScript stack unless separately approved. No paid service or major feature is required for the academic demo.

## Completion evidence

Current evidence and the exact checked command results are listed in [PROJECT_STATUS.md](PROJECT_STATUS.md). Feature-level verification boundaries are in [FEATURE_STATUS.md](FEATURE_STATUS.md).
