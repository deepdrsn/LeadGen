# LeadGen UI/UX and Performance Audit

## Audit scope

Reviewed the React/Vite frontend, shared components, routes, authentication shell, major pages, and the Rust/Axum SQLite backend entry points. The existing application has route-level lazy loading and per-user SQLite databases already.

## Existing UI problems

- The global stylesheet combined several unrelated palettes and automatic dark-mode rules, causing inconsistent contrast and application-wide visual changes.
- The sidebar and login used an indigo/fuchsia style that did not carry consistently to the rest of the product.
- Several pages used duplicated page wrappers, oversized spacing, and different page-header patterns.
- Placeholder text and form controls had inconsistent contrast.
- Typos and stale utility class names created invisible hover/heading styles.
- Leads and Settings contained fake or mismatched controls labelled "coming soon".
- Dashboard copy behavior used clipboard reading instead of copying a summary.
- Discover actions did not use the existing scrape, import, and application APIs.
- Table-heavy views could scroll without a consistent responsive shell.

## Root causes of visibility problems

- Competing design tokens were mixed in `index.css`.
- `prefers-color-scheme: dark` automatically changed dashboard text and background variables even though most page components were light-only.
- Form and modal styles relied on page-specific low-contrast Tailwind classes.
- Placeholder text was set below readable contrast in several login and settings controls.
- Invalid utility names such as `white-lilat`, `text-font-bold`, and `sunge low` were never compiled.
- No single page-header, content-width, table, or surface convention existed.

## Affected areas

- Global CSS: `frontend/src/index.css`
- Application shell: `frontend/src/components/Layout.tsx`
- Dashboard: `frontend/src/pages/Dashboard.tsx`
- Leads: `frontend/src/pages/Leads.tsx`
- Discover: `frontend/src/pages/Discover.tsx`
- Settings: `frontend/src/pages/Settings.tsx`
- Shared controls: `frontend/src/components/Button.tsx`, `Modal.tsx`, `Badge.tsx`, `StatCard.tsx`

## Implemented fixes

- Replaced the competing palette and dark-mode overrides with a single semantic light theme.
- Added consistent application background, surface, text, border, and page-header tokens.
- Added a mobile-safe table shell and reduced-motion support.
- Standardized Dashboard, Leads, Discover, and Settings page headers.
- Fixed stale utility class names and corrected page-specific text classes.
- Made the Leads search input debounce API requests by 300 ms.
- Replaced the Leads URL clipboard placeholder with a real import dialog and existing `/leads/import` API.
- Wired Discover scraping to `/scrape`, application tracking to `/applications`, and URL navigation to `/leads`.
- Replaced the Dashboard "copy stats" read action with a real written summary.
- Added a real Settings profile editor backed by `GET/PUT /profile`.
- Kept authentication, route lazy loading, existing 0-100 scoring, and all backend APIs unchanged.

## Performance findings

### Frontend

- Route-level lazy loading was already in place and is retained.
- The initial route still loads the shared React application and router in one chunk; route chunks are already separate.
- Lead filtering previously depended on filter state directly, so every keystroke could trigger a request. It now waits 300 ms.
- No evidence supported adding a state library or replacing the existing lightweight stack.
- Large components and external API calls should remain measured before further splitting.

### Backend

- SQLite user databases are cached and already use WAL, foreign keys, a 5-second busy timeout, and lead indexes.
- Lead listing already applies a server limit and has status/source/score indexes.
- No backend query was changed without a measured bottleneck. The implementation did not rewrite database architecture or terminate the running backend.

## Measurements

Measured in the existing Windows development environment:

| Metric | Before | After |
|---|---:|---:|
| Frontend production build | 6.30 s | 6.67 s |
| Compiled CSS asset | 70.45 kB | 51.88 kB |
| Frontend tests | 19/19 passing | 19/19 passing |
| Backend tests | 64/64 passing | 64/64 passing |
| Rust `cargo check` | Passing baseline | Passing |

The build time is slightly higher and no speed claim is made. The CSS asset was reduced by 18.57 kB (26.4%) by removing the competing palette stylesheet. Visual browser testing was not available in this session, so viewport screenshots and live timing measurements remain follow-up work.

## Remaining limitations

- Settings still does not include every profile field normalized by the backend, and profile editing should be expanded if the product requires every field.
- The application has not yet been browser-tested at all requested viewport sizes in this session.
- Live API timing, dashboard load timing, and opportunity-list timing require a running backend plus representative data.
- Source scraping and external availability remain dependent on third-party behavior and network conditions.
