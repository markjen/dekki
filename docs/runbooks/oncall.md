# On-call runbook

How alerts reach on-call and what to do when one fires (#101). The
alerts and dashboard are declared in
`infra/modules/observability` and instantiated per environment by
`infra/envs/<env>/observability.tf` (the billing budget lives in
the operator-only root, `infra/operator/`); this runbook is the
human side of that wiring.

## Routing

- **Channel:** email, to the address in `observability_alert_email`
  for the environment. The module creates one Google Monitoring
  notification channel (`Dekki <env> alerts`) and attaches it to
  every alert policy — but only when the variable is set. **Empty
  means alerts have no recipient**: the policies still exist and
  still fire in Cloud Monitoring, but nobody is paged. Before an
  environment goes live, confirm the variable is set (never commit
  a real value; pass it with `-var` or a tfvars file — see
  `infra/README.md`).
- **Billing budget:** one per project, notifying at 50/90/100% of
  current spend. Budget alerts go to the same billing notification
  setup as the project, not to the alert email above.

## The five alerts

All thresholds are placeholders tuned from staging traffic, not
measured figures (defaults in
`infra/modules/observability/variables.tf`).

| Alert | Fires when | First check |
| --- | --- | --- |
| RPC errors | More than 10 RPC errors in 5 minutes (default) | Cloud Logging: `jsonPayload.event="rpc"` with `code != ok`; the operations dashboard ("Dekki `<env>` — operations") shows the error breakdown by method. |
| CreateSession errors | First qualifying error in 5 minutes (default threshold 0; `invalid_argument` excluded, #587) | Cloud Logging: `jsonPayload.event="rpc"`, `method="CreateSession"`, `code` neither `ok` nor `invalid_argument`. A user who cannot create a table for a service-side reason. |
| RPC p95 latency | RPC p95 above 2000 ms over 10 minutes (default) | Compare with the Cloud Run request-latency panel on the same dashboard; a service-side p95 far above the Cloud Run p95 points at Firestore commit latency (see the cost metrics in `docs/architecture.md`). |
| Invite-lockout spikes | More than 5 lockouts in 10 minutes (default) | In Cloud Logging, filter for `jsonPayload.event="invite_lockout"` in the affected environment. Compare the `code` and `ip` scopes and look for repeated bucket hashes. |
| Uptime-check failures | A public host is down | Check the uptime-check panel and the Cloud Run service before touching DNS (#53). Uptime checks are off by default (`observability_enable_uptime_checks = false`) until play., api. and the info site answer (#53/#61). |

## Reading the logs

The service emits one JSON line per RPC (`event="rpc"`, `method`,
`code`, `latency_ms`, hashed `table`), one per filed report
(`event="report_filed"`), one per started hand
(`event="hand_started"`), one per code or IP lockout that starts
(`event="invite_lockout"`), one per store commit attempt
(`event="store_commit"`, hashed `table`, `outcome`, `latency_ms` —
its successful-commit p95 is the commit-latency series), and one
per authorized member view (`event="table_liveness"`, hashed
`table`, lifecycle `phase` — the idle/playing liveness series).
Successful `GetSession` rpc lines also feed the active-wait poll
p95 (`dekki_poll_latency_ms`). On lockout events, `scope` is `code` or `ip`,
and `bucket` is a truncated hash of the rate-limit bucket key. Filter
in Cloud Logging on `jsonPayload.event`. Table IDs appear only as
truncated hashes.
Every string field value is scrubbed centrally in the emit path
(nested values included, reserved `severity`/`event` fields
dropped) of cards, invite codes, bearer <redacted> and JWTs
(`crates/service/src/logging.rs`); the redaction test in CI
(`crates/service/tests/redaction.rs`) runs a hand and greps the
emitted logs and crash payloads for card and code patterns. That
includes `report_filed`'s `reported_name`: a name that looks like a
card face or an invite code shows as a redaction marker in the log
line, so read the real name from the report document in Firestore
when acting on a report. Client crashes are scrubbed the same way
before they reach the sink
(`app/lib/core/crash_reporting.dart`); until the Crashlytics backend
lands (see #101) they only log locally and never leave the device.

Failures that need a human are `ERROR`-severity lines in the
ReportedErrorEvent shape (`@type`, `serviceContext`, scrubbed
`message`) that Cloud Error Reporting ingests from Cloud Logging and
groups there — check Error Reporting first, then filter Cloud
Logging on `severity>=ERROR` or the event: `event="panic"` (the
panic hook's scrubbed location + payload), `event="fatal"` (a fatal
startup/run error; the process then exits non-zero).
`event="panic"` carries a `backtrace` field when `RUST_BACKTRACE=1`
is set on the service, else a `backtrace_hint` naming that variable.
A panicked blocking worker adds one `WARNING`
`event="blocking_worker_failed"` with `reason="panic"` naming the
worker category — the hook's `panic` line is the single reported
error for that panic, so Error Reporting counts it once. A cancelled
blocking worker is the same warning with `reason="cancelled"` — an
expected shutdown path, not an error.
