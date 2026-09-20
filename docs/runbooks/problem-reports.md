# Problem reports: launch and triage

The report button is on every tool, but the Worker starts with `REPORTS_ENABLED=false`. Keep it paused until the checks below pass. No report is accepted by the site unless the visitor previews it and presses Send.

## Cloudflare setup

1. In the Cloudflare account for `geoprims.com`, create a D1 database named `geoprims-reports`. Put its returned ID in `worker/wrangler.jsonc` in place of `REPLACE_WITH_D1_ID`.
2. Apply `worker/migrations/0001_problem_reports.sql` with `wrangler d1 migrations apply geoprims-reports --remote`. Keep the migration in source control.
3. Create a Turnstile widget limited to `geoprims.com`. Use no pre-clearance. Set `TURNSTILE_SITEKEY` and `TURNSTILE_SECRET` as Worker secrets with `wrangler secret put`; generate a separate random `REPORTER_KEY_SECRET` and set it the same way. Do not put any key in the repository.
4. Deploy from `worker/` with `wrangler deploy`. Confirm the route is only `geoprims.com/api/reports*`, the cron exists, and observability and request logging are off.
5. Add the Free plan's one zone rate rule: match path `/api/reports`, count by IP, block after 10 requests per 10 seconds for 10 seconds. Keep the rule scoped to that POST endpoint when the plan's rule fields permit; on Free, path matching is the available filter. The Worker also limits daily attempts and accepted reports. Keep Bot Fight Mode, Super Bot Fight Mode, and cookie-setting challenges off on site pages, as required by the privacy and no-cookie contract.
6. With `REPORTS_ENABLED=false`, confirm `GET /api/reports/config` returns 503 and the dialog says reporting is paused. Enable the switch only after the next checks.

## Release checks

- Open a tool and confirm no Turnstile request occurs before clicking Report a problem. Open it and inspect the exact preview, including private-field omission and the include toggle.
- Send a test report with a production Turnstile token. Confirm one row appears in D1. Send the same report again and confirm the response remains `202` and the row count does not increase.
- Test an offline copy, an invalid origin, an oversized request, a bad token, and a burst over the edge limit. Confirm no response sets a cookie. Confirm the Worker does not log request bodies or client addresses.
- Turn the switch off again. Confirm the dialog offers the GitHub issue form, then restore it only when ready for public reports.

## Daily triage

Use `wrangler d1 execute geoprims-reports --remote --command` with the read-only queries below. Never paste a report's inputs, outputs, or note into a public issue without reviewing them first.

```sql
SELECT status, COUNT(*) AS reports FROM problem_reports GROUP BY status ORDER BY status;
SELECT id, created_at, tool_id, kind, status FROM problem_reports WHERE status IN ('open','triaged','confirmed') ORDER BY created_at LIMIT 100;
SELECT tool_id, COUNT(*) AS reports FROM problem_reports WHERE status IN ('open','triaged','confirmed') GROUP BY tool_id ORDER BY reports DESC LIMIT 20;
```

Triage new reports within 7 days. For a confirmed calculation defect, record an independent primary source, add a regression vector, bump the tool version, and show the correction on the tool page and changelog. Keep the monthly quality summary grounded in confirmed statuses. The daily cron removes resolved reports after 180 days and abuse counters after 14 days.

The source of truth for the data contract and retention is `openspec/changes/add-problem-reporting/`; do not raise Worker caps or change report fields without changing the contract and tests.
