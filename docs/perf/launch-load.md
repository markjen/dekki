# Launch load testing (#123)

Status: **local slice only.** The harness and a local baseline exist;
the staging measurements that #123's acceptance criteria require —
Firestore contention and error rates, p95 command commit and
active-wait latency on staging, dollars per 1,000 hands and per idle
table-hour, tuned polling intervals, Cloud Run max instances and
concurrency, billing budgets, and the streaming decision — **remain
open pending #118** (and the staging environment it gates). No poll
config or Terraform cap changes are made here: there is no measured
staging data to tune against yet. This issue stays open.

## Harness

[`scripts/load/local_load.py`](../../scripts/load/local_load.py)
(stdlib-only Python 3) drives synthetic load over the same Connect
unary HTTP mapping as the CLI (#85): `POST
/dekki.card.v1.CardTableService/<Method>` with ProtoJSON bodies and
`test:<subject>` bearer tokens against a locally-run `dekki-server`
in test-auth mode. It refuses a non-loopback endpoint unless
`--allow-remote` is passed explicitly, and uses no credentials beyond
test principals.

Workload:

- `--tables` concurrent tables (one thread each), four bot seats per
  table, joined through the real invite-code `JoinSession` path.
- Each table plays `--hands-per-table` Hearts hands; bots take the
  first legal action (the CLI `auto` policy), so a hand is 4 passes +
  52 plays, settled with `endHand` before the next hand starts.
- One additional **hot table** plays `--hot-hands` hands while one
  poller thread per seat issues `GetSession` every `--hot-poll-ms`,
  so every seat is active against the same table at once — the local
  stand-in for polling contention.
- The driver reads the owner view to find the acting seat, then that
  seat reads its own view and applies its move, so `GetSession` counts
  include driver discovery reads, not only client-style polling.
- Each bot reuses one keep-alive HTTP connection, as the app does.
- Opt-in **same-table write-contention probe**
  (`--contention-threads N --contention-rounds R`, N ≥ 2): after the
  tables finish, one seated table with a hand started; each round, N
  barrier-synchronized threads submit the same legal command for the
  acting seat against the same expected state version (distinct
  request ids — racing duplicate attempts, not an idempotent retry).
  Reports winners (exactly one per round is the healthy outcome),
  rejections by error code, and attempt latency percentiles. The
  probe keeps its own stats, so the expected conflict rejections do
  not pollute the main error rate.
- Opt-in **idle-table polling phase**
  (`--idle-tables T --idle-duration-s S --idle-poll-ms M
  [--idle-pollers-per-table P]`): T created-but-idle tables are
  polled with `GetSession` for S seconds (setup excluded from the
  measured window); reports total requests, per-table rate,
  extrapolated requests per idle table-hour, latency percentiles, and
  errors. The per-table-hour figure already includes all P pollers
  (every poller reads as the table owner, modeling P seats' request
  volume); at the default P=1, multiply it by the number of seats
  that would poll an idle table in production.

Output is a human summary, or with `--json` one object carrying the
configuration, per-method latency percentiles, `ApplyCommand`
(command) latency, error counts and rates by method and code, hands
completed, throughput, and the contention/idle phase reports (null
when off). Exit status is nonzero when any table fails to finish its
hands, the error rate exceeds `--max-error-rate` (default 0), a
contention round does not produce exactly one winner, or idle
polling errors. The unit tests run in CI
(`python3 -m unittest discover -s scripts/load -v`).

The existing #109 benches measure per-hand engine/store costs in
process; this harness is the first end-to-end HTTP load driver and
reuses the CLI's wire protocol and bot policy rather than the bench
fixtures. Command/reconnect latency under the integration harness
(#98) is still not covered.

## Local baseline run

Recorded 2026-12-11 on the development VM (Linux x86_64, 4 vCPUs
visible, Python 3.12.3), server built from `main` at `2a23fb4`:

```sh
cargo build --release --locked -p dekki-service \
    --features test-principal --bin dekki-server
python3 scripts/load/local_load.py \
    --server-bin target/release/dekki-server \
    --endpoint http://127.0.0.1:18099 \
    --tables 16 --hands-per-table 2 --hot-hands 4 --json
# durable-store variant: add --store sqlite:/tmp/load-sqlite.db
```

Configuration: 16 concurrent tables × 2 hands + 1 hot table × 4 hands
with per-seat polling every 50 ms; 17 tables, 36 hands, 2,016 moves,
2,156 `ApplyCommand` calls (moves plus setup/start/settle commands).
The driver and the server share the same CPU-throttled host, so these
latencies are a harness/host ceiling, **not** a server capacity
measurement — they prove the workload completes end to end and give a
same-host regression baseline only.

| Store | Elapsed | Hands/s | Commands/s | ApplyCommand p50 | ApplyCommand p95 | ApplyCommand p99 | Errors |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `memory` | 2.47 s | 14.6 | 874 | 4.16 ms | 32.31 ms | 38.88 ms | 0 / 6,198 |
| `sqlite:<path>` | 3.64 s | 9.9 | 592 | 5.64 ms | 46.83 ms | 53.55 ms | 0 / 6,221 |

Per-method detail (memory run): `GetSession` n=3,974, p50 4.20 ms,
p95 32.75 ms; `CreateSession` n=17, p95 11.88 ms; `JoinSession` n=51,
p95 17.00 ms. A repeat memory run reproduced the headline numbers
(2.46 s, ApplyCommand p95 32.39 ms, 0 errors), so the baseline is
stable on this host. The SQLite run shows the durable local store
costing roughly a third of throughput versus memory at this scale;
neither number says anything about Firestore.

## What remains for #123

Pending #118 and a staging environment, in order:

1. Run the same many-tables + hot-table shape against staging
   (region and configuration recorded here), with real client polling
   intervals, and record p95 command commit latency, active-wait p95,
   and Firestore contention/error rates.
2. Derive dollars per 1,000 hands and per idle table-hour and update
   the cost model in `docs/architecture.md` with measured numbers.
3. Tune client poll config (`app/lib/api/`) against the latency
   budget and set Cloud Run max instances/concurrency
   (`infra/modules/app/`) from the measured contention, not before.
4. Confirm billing budgets and record the streaming decision
   (add streaming only if the measurements justify it).
