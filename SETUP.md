# SETUP

This app is built to be safe and legal: no account/password scraping or automated fetching from services that are manual-import only. It discovers opportunities through supported public feeds/APIs and supports manual URL imports.

## Run the app

```bash
# Backend (Rust + Axum) — port 8080
cd backend
cargo run

# Frontend (React + Vite) — port 5173
cd frontend
npm install
npm run dev
```

Open http://localhost:5173.

## Multi-user authentication

LeadGen supports multiple accounts. Each account has its **own isolated data** (leads, clients, applications, profile, settings) stored in a separate database file. On first launch you'll see the login screen — switch to **Create an account**, pick a username + password, and you're in. The first account is the one-time administrator bootstrap; later registrations receive the normal user role. Perform the first registration in a trusted setup window before exposing a new instance.

Passwords are **never stored in plaintext** — they're hashed with PBKDF2-HMAC-SHA256 (random salt). Opaque session tokens are stored in the central SQLite database with a seven-day TTL and survive server restarts. A successful password change or recovery invalidates previous sessions and issues a replacement session to the current flow.

What changed for existing installs:

- The old single-user `APP_PASSWORD`/first-run `Setup` flow is replaced by accounts. Register at **Create an account**, then log in.
- The main database (`leadgen.db` by default, configurable with `DATABASE_PATH`) holds the account registry, persistent sessions, roles, and authentication rate-limit records.
- Per-user data files use opaque SHA-256-based names, such as `user_<hash>.db`, beside the main database. On startup, LeadGen copies uniquely mapped legacy `user_<username>.db` files to the new names, verifies them, and retains the original files. Startup stops for manual review if registered accounts share a legacy filename; the data is not automatically split or overwritten.
- Data created before the multi-user change in the old single-user database does **not** automatically carry into an account.

Generate and store a single-use recovery key from **Settings** before you need it. Failed login and recovery attempts are limited to 10 per account in a rolling 15-minute window; counters persist in SQLite. This is account-based throttling, not per-IP protection.

If no administrator account is available, set `LEADGEN_ADMIN_USER` to the username of an existing account and restart the backend. It is promoted only when the database has no administrator; it does not override an existing admin. Do not expose a new instance before completing the first-account bootstrap.

## Sources and why

| Source | Method | Notes |
|--------|--------|-------|
| **Indeed** | Public RSS feed | Built from your keywords. |
| **Remotive** | Public API | Remote-work listings. |
| **We Work Remotely** | Public RSS feed | Remote-work listings. |
| **RemoteOK** | Public API | Remote-work listings. |
| **Upwork / Fiverr / Freelancer** | Manual import | Use **Import URL**; the app does not fetch these search pages. |
| **LinkedIn / Facebook / other sites** | Manual import | Paste a listing URL; the app does not automatically scrape the site. |

The **Import URL** button on the Leads page and `POST /leads/import` let you save any job/gig/link as a lead, then score it and generate outreach against your profile.

## Connect LinkedIn (official OAuth)

1. Go to [LinkedIn Developer Portal](https://www.linkedin.com/developers/apps) → **Create app**.
2. Add the **Sign In with LinkedIn** product (and **Share on LinkedIn** if you want posting later).
3. Under **Auth → Redirect URLs**, add your app's redirect URI, e.g.:
   - `http://localhost:5173/linkedin/callback` (Vite dev)
4. Copy the **Client ID** and **Client Secret**.
5. In the app: **Settings → LinkedIn connection**, paste both, keep the redirect URI, and **Save app settings**.
6. Click **Continue with LinkedIn** — a popup opens the official authorize screen. After you approve, LinkedIn redirects with a code; paste the callback result if auto-exchange doesn't complete, or confirm via **LinkedIn connection** status.

Your Client Secret is stored in SQLite and never logged. LinkedIn OAuth is a separate profile connection; it is not an automated opportunity-discovery source.

> Keep the Client Secret out of the git repo. Do not commit `.env` or the database with real tokens to GitHub.

## Profile for scoring & outreach

Fill **Settings → My profile**:
- **Skills** (comma-separated) drive the fit score (higher overlap = higher lead score, 0–100).
- **Location / Remote** and **Availability** affect location-fit.
- **Name, Email, LinkedIn, GitHub, Portfolio, Bio** are inserted into auto-drafted outreach (proposal / LinkedIn message / email).

Saving your profile automatically recalculates opportunity scores and refreshes the high-fit queue. **Rescore** on the Leads page remains available for a manual refresh.

## Application tracking

On any lead, click **Track application** to add it to the Applications page, then move it through:
`saved → applied → replied → interviewed → offered → hired` — with follow-up logging, next-step scheduling, and notes.

## Discover & auto-apply

- **Discover → auto-discovery**: toggle it on and the backend polls enabled public feeds/APIs on a schedule (default every 30 min), scores new opportunities against your profile, and queues high-fit active listings. Supported automatic sources are Indeed RSS, Remotive API, We Work Remotely RSS, and RemoteOK API. Upwork, Fiverr, Freelancer, LinkedIn, and other listings are manual-import only; the app does not fetch their search pages.
- **Apply kit**: each queued lead's **Apply** button builds your proposal, LinkedIn message, and email from your profile, plus the real job link — a review-and-confirm flow you submit yourself.
- **Follow-up due**: lists applications with an overdue parseable date/time or no follow-up for four days. Use an ISO/SQLite date-time for the scheduled date; arbitrary reminder text is not treated as a due time.

## Tests

```bash
cd backend && cargo test
cd frontend && npm test
cd frontend && npm run build
```

## Windows normal development (port 8080)

```cmd
cd /d "C:\path\to\LeadGen\backend"
set PORT=
set BIND=0.0.0.0:8080
set DATABASE_PATH=leadgen.db
cargo run
```

In another CMD window:

```cmd
cd /d "C:\path\to\LeadGen\frontend"
set VITE_API_URL=
npm run dev
```

Open `http://127.0.0.1:5173`. The Vite proxy in `frontend/vite.config.ts` targets `http://127.0.0.1:8080`.

Check health:

```cmd
curl.exe -i http://127.0.0.1:8080/health
```

## Isolated Windows testing (temporary database and port 8081)

This mode is for disposable verification only. It must not point to the existing local database.

```cmd
cd /d "C:\path\to\LeadGen\backend"
set BIND=127.0.0.1:8081
set DATABASE_PATH=%TEMP%\LeadGen-isolated.db
cargo run
```

In another CMD window:

```cmd
cd /d "C:\path\to\LeadGen\frontend"
set VITE_API_URL=http://127.0.0.1:8081
npm run dev -- --port 5174 --strictPort
```

Open `http://127.0.0.1:5174`. After testing, delete only the isolated temporary database and its `-wal`/`-shm` side files.

The application migration for `application_events` has not been applied to the existing local database. Back up the central and per-user SQLite files and review migration behavior before starting the current backend against the existing database.
