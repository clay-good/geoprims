# worker

The one piece of server code in geoprims: a Cloudflare Worker bound to `/api/reports*` that receives problem reports into a D1 database (add-problem-reporting). It performs no calculation, keeps request logging off, and stores no address.

| Path | What |
|---|---|
| `src/index.mjs` | Routes: `GET /api/reports/config`, `POST /api/reports`; the daily cleanup |
| `src/report.mjs` | Strict validation, the daily dedupe key, and the keyed reporter hash |
| `src/catalog-tools.json` | Tool ids and versions from the site's catalog build (`node worker/scripts/prepare.mjs`) |
| `migrations/` | D1 migrations; `0001` is generated from `data/report-limits.json` by `tools/codegen/d1-migration.mjs` |
| `wrangler.jsonc` | Route, D1 binding, cron, logging off, and the kill switch (`REPORTS_ENABLED`) |
| `test/` | Tests on Node's built-in SQLite through a D1-shaped shim, so the real migration's CHECKs and batches run |

Every acceptable request gets the same `202 {"ok": true}`, whether stored, duplicate, over quota, or invalid; only non-JSON or oversized bodies get `400`, and other methods `405`.

For account setup, the Free plan rate rule, release checks, and daily triage, follow [the problem-report runbook](../docs/runbooks/problem-reports.md). The Worker remains paused until that checklist passes and `REPORTS_ENABLED` is set to `"true"`.
