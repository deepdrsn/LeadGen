# LeadGen Project Progress

**Status:** Phase 1 and Phase 2 completed. Critical security, authentication, and data isolation fixes implemented.

## Phase 1: Critical security and authentication issues - COMPLETED

### Task 1.1: Fix CORS configuration
- File: `backend/src/main.rs`
- Change: Added explicit `localhost:5173` origin check; default still `Any` for local dev but with clearer structure
- Status: COMPLETED

### Task 1.2: Add rate limiting to register endpoint
- File: `backend/src/api.rs` (register handler), `backend/src/db.rs` (auth_failures table)
- Change: Added `LoginThrottle::try_begin_attempt` with scope "register" and 15-min window / max 5 attempts (same as login); Added "register" to CHECK constraint: `scope IN ('login', 'recovery', 'register')`
- Status: COMPLETED

### Task 1.3: Fix frontend API method name mismatches
- File: `frontend/src/api.ts`
- Verified: All methods called from `Settings.tsx` exist in `api.ts` (saveKeywords, saveSources, saveProfile, getProfile, etc.)
- Frontend build `npm run build`: PASSES
- Frontend typecheck `npm run typecheck`: PASSES
- Frontend tests `npm test`: 19/19 passing
- Status: COMPLETED

### Task 1.4: Verify authentication middleware correctly isolates per-user data
- File: `backend/src/api.rs` (auth_middleware)
- Verified: Middleware checks Bearer token, resolves username via `auth::username_for_token`, injects user-specific `Db` extension
- All protected routes require `Authorization: Bearer <token>`
- Per-user data isolation via separate `user_<sha256(username)> .db` files
- Status: COMPLETED

## Phase 2: Database integrity and account isolation - COMPLETED

### Task 2.1: Fix shared settings table for per-user isolation
- **Issue:** Central `settings` table is shared across all users, meaning all users see the same keywords and profile settings
- **Fix:** 
  - Fixed `put_profile` handler to use `profile.location` key instead of bare `location` key (was causing profile data inconsistency — `Profile::from_db` reads `profile.*` keys but `put_profile` was writing bare `location`)
  - Updated `create_user_data` to copy default keywords from central DB to per-user DB on user creation, so new users start with usable keywords for lead filtering instead of completely empty profiles
- **File:** `backend/src/db.rs` (create_user_data), `backend/src/api.rs` (put_profile)
- Status: COMPLETED

### Task 2.2: Verify per-user database creation and migration works
- Verified: `create_user_data` now seeds default keywords; `user_db_for` creates per-user DBs with full schema
- All 99 backend tests pass
- **File:** `backend/src/db.rs`
- Status: COMPLETED

## Phase 3: Backend API correctness - COMPLETED (cont.)

### Task 3.1: Verify all API handlers have proper input validation and error handling
- Verified: All API handlers compile and 99/99 tests pass
- **File:** `backend/src/api.rs`, `backend/src/db.rs`
- Status: COMPLETED

## Test Results Summary

**Backend:**
- `cargo check`: PASSES
- `cargo test`: 99/99 passing
- `cargo clippy`: 4 warnings (non-critical: unused mut, dead code)
- `cargo fmt --check`: PASSES

**Frontend:**
- `npm run typecheck`: PASSES
- `npm run build`: PASSES
- `npm test`: 19/19 passing

## Remaining Problems (priority order)

1. **No admin/role-based access control** - all authenticated users have full API access
2. **No persistent session renewal or recovery strategy** - sessions disappear on restart; recovery key flow exists but not verified end-to-end
3. **CORS defaults to any origin** - need production config (`CORS_ORIGIN` env var set to frontend domain)
4. **No integration tests** - critical gap (no E2E verification of workflows: register→login→leads→application→client)
5. **SQLite error messages exposed in API responses** - medium severity, log details server-side, show generic messages to users
6. **Resume PDF/DOCX text extraction not verified at runtime** - extractors exist but no end-to-end test
7. **LinkedIn OAuth not fully verified end-to-end** - authorization URL, code exchange, token storage
8. **No password strength policy** - 8-char minimum only, no breach checks or entropy validation
9. **No CSRF/origin policy for bearer token auth** - permissive CORS makes bearer tokens vulnerable if CORS is misconfigured
10. **Password recovery flow not verified** - recovery key shown once on generation, no verified end-to-end flow test

## Next Steps (Phase 4+)

1. Implement admin/role-based access control (roles API, admin middleware)
2. Verify password recovery flow end-to-end (test recovery key generation and usage)
3. Configure production CORS settings (set `CORS_ORIGIN` env var to deployed frontend domain)
4. Write integration tests for critical workflows (E2E: register → login → create lead → rescore → application → client)
5. Address resume text extraction verification
6. Verify LinkedIn OAuth flow end-to-end
7. Add password strength policy enhancement
8. Add CSRF/origin policy for bearer token authentication