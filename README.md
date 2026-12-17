# LeadGen

All-in-one opportunity discovery and application management: freelance gigs + full-time jobs, lead fit-scoring, auto-drafted outreach, client management, and application tracking. Uses public sources, LinkedIn OAuth, and manual import — never account/password scraping.

## Architecture

```
backend/     Rust + Axum            REST API, SQLite, multi-source scrapers, scoring + outreach
frontend/    React + Vite + Tailwind  Dashboard, discovery, and application pipeline
```

## Getting started

### Backend

```bash
cd backend
cargo run          # starts on :8080, creates leadgen.db
```

### Frontend

```bash
cd frontend
npm install
npm run dev        # starts on :5173, proxies API to :8080
```

## Auth

The app supports multiple accounts. Each registered user's data (leads, clients, applications, profile, settings) is fully isolated in its own database file — accounts never share data. Register with a username + password via `/register`, then log in to get a token (7-day session). All business endpoints require `Authorization: Bearer <token>`. Passwords are stored hashed with PBKDF2-HMAC-SHA256. See `SETUP.md`.

## API endpoints

Public (no auth):

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check |
| GET | `/auth/status` | Auth status (`authenticated`, `username`) |
| POST | `/register` | Create a new account (username + password) → returns session token |
| POST | `/login` | Log in (username + password) → returns session token |
| POST | `/auth/logout` | Invalidate current session |

Protected (require `Authorization: Bearer <token>`):

| Method | Path | Description |
|--------|------|-------------|
| GET | `/stats` | Dashboard stats |
| GET/POST | `/leads` | List / create leads |
| POST | `/leads/import` | Import a job/gig from a pasted URL |
| POST | `/leads/rescore` | Re-score all leads against your profile |
| GET | `/leads/queue` | High-fit auto-queue (discovery) |
| GET | `/leads/:id` | Get a lead |
| DELETE | `/leads/:id` | Delete a lead |
| PATCH | `/leads/:id/status` | Update lead status |
| PATCH | `/leads/:id/notes` | Update lead notes |
| GET | `/leads/:id/outreach` | Generate auto-drafted outreach |
| GET | `/leads/:id/apply` | One-click tailored application kit (review-and-confirm) |
| POST | `/leads/:id/to-client` | Convert lead to client |
| GET/POST | `/clients` | List / create clients |
| GET/PUT/DELETE | `/clients/:id` | CRUD a client |
| GET/PUT | `/settings/keywords` | Manage scrape keywords |
| GET/PUT | `/settings/sources` | Manage enabled sources |
| POST | `/scrape` | Run scrape now |
| GET/PUT | `/profile` | Your profile used for scoring + outreach |
| GET/POST | `/applications` | List / add tracked applications |
| GET | `/applications/due` | Applications due for a follow-up |
| PATCH/DELETE | `/applications/:id` | Update / delete an application |
| GET/PUT | `/settings/linkedin` | LinkedIn OAuth app config |
| GET | `/linkedin/auth-url` | Build LinkedIn OAuth authorize URL |
| POST | `/linkedin/callback` | Exchange LinkedIn auth code |
| GET | `/linkedin/status` | LinkedIn connection status |

## Job-hunt pipeline

1. **Gather** — run a scrape (Indeed RSS is reliable; Upwork/Fiverr/Freelancer block bots, so use import or manual) or paste any job/URL into **Import URL**.
2. **Score** — fill **Settings → My profile** (skills and location) and hit **Rescore** on the Leads page. Scores are deterministic: skill overlap contributes up to 75 points, location up to 15, and postings from the last 14 days up to 10. Only profile fit contributes to the score; listing completeness and budget do not.
3. **Outreach** — open any lead and **Generate outreach** to get a copy-paste proposal, LinkedIn message, and email drafted from your profile.
4. **Track** — on any lead, **Track application** promotes it into the Applications page where you move it through saved → applied → replied → interviewed → offered → hired, with follow-up nudges and notes.
5. **Manage clients** — convert won leads to client records and maintain client details separately from the application pipeline.

See `SETUP.md` for LinkedIn OAuth app creation and source notes.

## Discover & auto-apply

The **Discover** page is the hiring accelerator:

1. **Auto-discovery** — enable it in Settings/Discover and the backend polls Indeed on a schedule (default 30 min, min 10), auto-imports new jobs, and scores each against your profile. Anything scoring at/above your threshold lands in the high-fit queue automatically.
2. **One-click tailored application kit** — every queued lead has an **Apply** button that builds your proposal, LinkedIn message, and email pre-drafted from your profile, plus the real job URL. This is a **review-and-confirm** flow: you copy the copy, open the real application on the source site, and submit yourself. Nothing is auto-submitted — that keeps every source's terms safe and your accounts protected.
3. **Follow-up due** — the Follow-up tab lists any application that's gone quiet (or whose scheduled follow-up is past) so you always know whom to nudge today, plus a one-tap **Log follow-up** and the thread's original link.

Realistic expectation: this maximizes the number of tailored applications you can send, but no tool can guarantee a hire in any fixed time — hiring decisions are outside an app's control.

## Tech stack

- **Backend**: Rust, Axum 0.7, rusqlite (bundled SQLite), reqwest, rss
- **Frontend**: React 18, TypeScript, Vite 6, Tailwind CSS v4, react-router-dom v6

## UI and performance notes

- The frontend uses one semantic light theme for consistent text, surfaces, borders, and form contrast.
- Major routes use existing lazy loading and smaller route chunks.
- Lead search is debounced before querying the API.
- See `UI_UX_PERFORMANCE_AUDIT.md` for the implementation audit and measured build/test results.
