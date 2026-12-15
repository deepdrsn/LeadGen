# LeadGen Frontend

React dashboard for discovering opportunities, managing leads and clients, and tracking applications.

## Stack

- **React 18** + **TypeScript** (strict)
- **Vite 6**
- **Tailwind CSS v4**
- **react-router-dom** v6

## Run

```bash
npm install
npm run dev      # http://localhost:5173, proxies API to :8080
```

## Scripts

| Script | Description |
|--------|-------------|
| `npm run dev` | Dev server with API proxy |
| `npm run build` | Typecheck + production build |
| `npm run typecheck` | TypeScript only |
| `npm run test` | Run unit/component tests (Vitest) |
| `npm run test:watch` | Run tests in watch mode |
| `npm run preview` | Preview production build |

## Environment

| Variable | Default | Description |
|----------|---------|-------------|
| `VITE_API_URL` | `""` (proxy) | Backend base URL |

## Pages

- **Dashboard** — stats cards, charts, scrape trigger
- **Leads** — pipeline table with filters, notes, convert-to-client
- **Discover** — opportunity queue and tailored application kits
- **Applications** — application status and follow-up tracking
- **Clients** — client CRM table
- **Settings** — scrape keywords + enabled sources

## Key files

- `src/api.ts` — typed REST client
