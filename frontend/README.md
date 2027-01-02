# LeadGen Frontend

React 18 and TypeScript user interface built with Vite and Tailwind CSS.

## Local development

Follow the root [SETUP.md](../SETUP.md) to start Vite with a backend proxy and a disposable SQLite database. Vite listens on `127.0.0.1:5173`; `VITE_API_PROXY_TARGET` can override its development proxy target. `VITE_API_URL` sets the API base URL and is compiled into the frontend build.

## Pages

- Login, registration, and password recovery.
- Dashboard and Discover opportunities.
- Leads, clients, and lead conversion.
- Applications and follow-ups.
- Profile, resume review, preferences, and account recovery settings.
- Administrator user and role management.

Application drafts are editable templates. The user reviews and submits through the original listing; the frontend does not submit applications externally.

## Commands

```powershell
npm.cmd ci
npm.cmd test
npm.cmd run build
npm.cmd run dev
```
