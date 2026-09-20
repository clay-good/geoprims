# September 20, 2026 deployment state

The source-built early release is deployed only at the noindex preview URL, `https://geoprims-preview.hi-6b2.workers.dev/`. The public `geoprims.com` site is not deployed yet. The report Worker is deployed with `REPORTS_ENABLED=false`; the custom domain has no public DNS until the site is deployed.

## Verified today

| Check | Result |
|---|---|
| Rust and Wasm build | Passed: 12 modules from pinned Rust 1.98.0 and Binaryen 132 |
| Catalog build | Passed: 75 stable operations, 95 experimental operations |
| Web build | Passed: 291 pages, 159 indexable, CSP and security headers, 6.51 MB compressed offline release |
| Web tests | 311 passed |
| Core tests | Passed locally; the full JavaScript suite passed with 172 tests and 1 platform skip after selecting the Rust toolchain |
| Preview HTTP | 200, noindex, CSP, HSTS, no cookie, and expected cache headers |
| D1 | Remote migration applied; report tables present |
| Turnstile | Managed widget scoped to `geoprims.com`, no pre-clearance; secrets stored only in Cloudflare |
| Report Worker | Deployed on `/api/reports*` with daily cron, logging off, and kill switch off |
| Cloudflare rate rule | Active: exact `/api/reports` path, IP counted, 10 requests per 10 seconds, 10-second block; Bot Fight Mode off |

## Before public deployment

1. Deploy static assets from `apps/web/` with `wrangler deploy --config wrangler.production.jsonc`. This creates the `geoprims.com` custom domain and DNS. The report route is more specific and should take precedence; confirm with live probes.
2. Verify the home page, a stable tool, an experimental tool, `/api/reports/config`, headers, redirects, and service worker on the public domain. Send one real report after enabling the Worker, confirm one D1 row, then repeat the same report and confirm deduplication. Keep the report switch off if any step fails.

## Formal launch gates still open

This is an **early release**. The Phase 1 bar in [the launch plan](../../openspec/changes/plan-launch-and-value-proof/design.md) is not met: practitioner sign-offs, usability and mobile field tests, 8 journeys, 25 explainers, legal and privacy sign-offs, search-console verification, and an MCP package release are outstanding. The site labels experimental tools and unreviewed work honestly. Do not mark the formal launch tasks complete until their stated evidence exists.

The September 20 readability pass fixed joined text around inline links and labels across the built pages, added a build check for the recurring spacing error, and wired search suggestions on the 404 page. The site remains an early release candidate. Before opening the public domain, complete the report round trip with the Worker enabled, the legal and privacy review, and the practitioner and usability checks required by the launch plan. The remaining journeys, explainers, and MCP distribution are still required for the planned Phase 1 launch. New calculators are not the priority.
