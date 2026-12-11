# Dekki observability module (#101)

Dashboards, log-based metrics, alerts, billing budgets and uptime
checks for one environment. It only observes: the Cloud Run table
service, Firestore and the public hosts.

## What it creates

| File | Resources |
| --- | --- |
| `metrics.tf` | Log-based metrics over the service's structured JSON logs: `dekki_rpc_total`, `dekki_rpc_errors`, `dekki_create_session_errors`, `dekki_rpc_latency_ms` (distribution), `dekki_hands_started`, `dekki_invite_lockouts`, `dekki_commit_latency_ms` (distribution, successful commits only), `dekki_table_liveness_idle` and `dekki_table_liveness_playing` (authorized table views by lifecycle phase). |
| `dashboards.tf` | One operations dashboard: RPC rate/errors, latency p95, Firestore reads/writes, hands started and invite lockouts, table liveness by phase, plus a text tile with the cost-metric formulas. |
| `alerts.tf` | Email notification channel (only when `alert_email` is set) and alert policies for RPC errors, CreateSession errors, RPC p95 latency, invite-lockout spikes and uptime-check failures. The policies over log-based metrics wait on an 11-minute `time_sleep` after the metrics (#594): a freshly created metric can take up to 10 minutes to become visible to the Monitoring API, and the wait only re-runs when a metric is (re)created. |
| `budgets.tf` | One billing budget for the project (50/90/100% of current spend). |
| `uptime.tf` | Uptime checks for play., api. and the info site — only when `enable_uptime_checks` is true. |

## Placeholders (fill from staging, do not quote as measured)

- `monthly_budget_usd` (default 100): the budget amount is a
  placeholder until staging traffic produces a measured figure.
- Alert thresholds (`rpc_error_threshold`, `rpc_latency_p95_ms`,
  `invite_lockout_threshold`): tune from staging traffic.
- Dollars per 1,000 hands and cost per idle table-hour are computed
  from the dashboard series, not stored anywhere: see
  `docs/architecture.md` cost metrics.

## Enabling

Set in the environment root (`infra/envs/<env>/observability.tf`):

- `billing_account_id` — required, no default (like the bootstrap root).
- `alert_email` — required before alerts have a recipient.
- `enable_uptime_checks = true` — only once play., api. and the info
  site answer (#53/#61).
