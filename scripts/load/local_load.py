#!/usr/bin/env python3
"""Local synthetic-load harness for Dekki tables (#123, local slice).

Drives many concurrent Hearts tables plus one hot table against a
locally-run `dekki-server` in test-auth mode, using the same Connect
unary HTTP mapping as the CLI (#85): POST
/dekki.card.v1.CardTableService/<Method> with ProtoJSON bodies, the
`connect-protocol-version: 1` header, and a `test:<subject>` bearer
token. Each table seats four bot principals; bots play the first legal
action (the CLI's `auto` policy: pass the first eligible cards, then
play the first eligible card), so a hand is 4 passes + 52 plays.

The hot table additionally runs one poller thread per seat issuing
GetSession at a fixed interval while its hands play, so every seat is
active against the same table at once — the local stand-in for the
polling contention #123 measures on staging.

Two further opt-in phases run after the tables finish (both off by
default, each with its own Stats so expected contention conflicts do
not pollute the main error rate):

- Same-table write contention (--contention-threads N
  --contention-rounds R): one seated table with a hand started; each
  round, N threads are barrier-synchronized and submit the same legal
  command for the acting seat against the same expected state version
  (distinct request ids, so this is racing duplicate attempts, not an
  idempotent retry). Reports winners (exactly one per round is the
  healthy outcome), conflict/error counts by code, and attempt
  latency percentiles.
- Idle-table polling (--idle-tables T --idle-duration-s S
  --idle-poll-ms M [--idle-pollers-per-table P]): T created-but-idle
  tables are polled with GetSession for S seconds; reports total
  requests, per-table rate, extrapolated requests per idle
  table-hour, latency percentiles, and errors. The per-table-hour
  figure already includes all P pollers (every poller reads as the
  table owner, modeling P seats' request volume); at the default
  P=1, multiply it by the number of seats that would poll an idle
  table in production.

This slice is local only: the endpoint must be loopback unless
--allow-remote is passed explicitly, no credentials beyond test
principals are used, and nothing here measures Firestore, Cloud Run,
or cost. Those staging measurements remain open pending #118; see
docs/perf/launch-load.md.

Typical run (build the server once, then let the harness spawn it):

    cargo build --release --locked -p dekki-service \
        --features test-principal --bin dekki-server
    python3 scripts/load/local_load.py \
        --server-bin target/release/dekki-server \
        --tables 16 --hands-per-table 2 --hot-hands 4

Or point --endpoint at an already-running local test server
(DEKKI_AUTH_MODE=test, DEKKI_STORE=memory or sqlite:<path>).

Output is a human summary plus, with --json, one JSON object with the
full configuration, per-method latency percentiles (ms), command
(ApplyCommand) latency, error counts/rates, hands completed,
throughput, and the contention/idle phase reports (null when off).
Exit status is nonzero when any table fails to complete its hands,
the overall error rate exceeds --max-error-rate, a contention round
does not produce exactly one winner, or idle polling errors.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import statistics
import subprocess
import sys
import threading
import time
import http.client
import urllib.error
import urllib.parse
import urllib.request
import uuid
from collections import Counter, defaultdict

SERVICE = "/dekki.card.v1.CardTableService"
SEATS = 4
MOVES_PER_HAND = 56  # 4 passes, then 13 tricks of 4 cards


def percentile(values: list[float], pct: float) -> float | None:
    """Nearest-rank percentile; None for an empty sample."""
    if not values:
        return None
    ordered = sorted(values)
    rank = max(1, math.ceil(pct / 100.0 * len(ordered)))
    return ordered[rank - 1]


def summarize(values: list[float]) -> dict:
    """Count/mean/p50/p95/p99/max for a latency sample (ms)."""
    if not values:
        return {"count": 0}
    return {
        "count": len(values),
        "mean_ms": round(statistics.fmean(values), 3),
        "p50_ms": round(percentile(values, 50), 3),
        "p95_ms": round(percentile(values, 95), 3),
        "p99_ms": round(percentile(values, 99), 3),
        "max_ms": round(max(values), 3),
    }


def tally_contention(outcomes: list[str | None]) -> dict:
    """Tally one round (or a flattened run) of contention attempts.

    An outcome is None for the attempt the server accepted (a winner)
    or the error code string for a rejected attempt.
    """
    winners = sum(1 for outcome in outcomes if outcome is None)
    errors = Counter(o for o in outcomes if o is not None)
    return {
        "attempts": len(outcomes),
        "winners": winners,
        "rejected": len(outcomes) - winners,
        "errors_by_code": dict(sorted(errors.items())),
    }


def contention_report(
    rounds: list[list[str | None]],
    latencies_ms: list[float],
    threads: int,
) -> dict:
    """Summary of a contention probe from per-round outcomes."""
    flat = [outcome for round_ in rounds for outcome in round_]
    tally = tally_contention(flat)
    return {
        "threads": threads,
        "rounds": len(rounds),
        **tally,
        "rounds_with_exactly_one_winner": sum(
            1
            for round_ in rounds
            if sum(1 for o in round_ if o is None) == 1
        ),
        "attempt_latency": summarize(latencies_ms),
    }


def extrapolate_per_table_hour(
    total_requests: int, tables: int, duration_s: float
) -> float | None:
    """Requests per idle table-hour implied by a measured poll phase."""
    if tables <= 0 or duration_s <= 0:
        return None
    return round(total_requests / tables * 3600.0 / duration_s, 3)


def idle_report(
    total_requests: int,
    errors: int,
    tables: int,
    pollers_per_table: int,
    duration_s: float,
    latencies_ms: list[float],
) -> dict:
    """Summary of an idle-table polling phase."""
    per_table_rate = (
        round(total_requests / tables / duration_s, 6)
        if tables > 0 and duration_s > 0
        else None
    )
    return {
        "tables": tables,
        "pollers_per_table": pollers_per_table,
        "duration_s": round(duration_s, 3),
        "total_requests": total_requests,
        "errors": errors,
        "error_rate": round(errors / total_requests, 6)
        if total_requests
        else 0.0,
        "requests_per_table_per_s": per_table_rate,
        "requests_per_idle_table_hour": extrapolate_per_table_hour(
            total_requests, tables, duration_s
        ),
        "latency": summarize(latencies_ms),
    }


class Stats:
    """Thread-safe per-method latency and error accounting."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self.latencies: dict[str, list[float]] = defaultdict(list)
        self.errors: Counter = Counter()  # (method, code) -> count
        self.calls: Counter = Counter()

    def record(self, method: str, elapsed_ms: float, error: str | None) -> None:
        with self._lock:
            self.calls[method] += 1
            self.latencies[method].append(elapsed_ms)
            if error is not None:
                self.errors[(method, error)] += 1

    def report(self) -> dict:
        with self._lock:
            methods = {}
            for method in sorted(self.calls):
                entry = summarize(self.latencies[method])
                errs = sum(
                    count
                    for (m, _), count in self.errors.items()
                    if m == method
                )
                entry["errors"] = errs
                entry["error_rate"] = round(errs / self.calls[method], 6)
                methods[method] = entry
            total_calls = sum(self.calls.values())
            total_errors = sum(self.errors.values())
            return {
                "methods": methods,
                "total_calls": total_calls,
                "total_errors": total_errors,
                "error_rate": round(total_errors / total_calls, 6)
                if total_calls
                else 0.0,
                "errors_by_code": {
                    f"{method}:{code}": count
                    for (method, code), count in sorted(self.errors.items())
                },
            }


class RpcError(Exception):
    def __init__(self, method: str, code: str, message: str) -> None:
        super().__init__(f"{method}: {code}: {message}")
        self.method = method
        self.code = code


class Client:
    """One principal against one endpoint; records into shared Stats."""

    def __init__(self, endpoint: str, token: str, stats: Stats, timeout: float):
        self.endpoint = endpoint.rstrip("/")
        self.token = token
        self.stats = stats
        self.timeout = timeout
        # One keep-alive connection per client, as the app reuses its
        # connection; a Client is used by a single thread (hot-table
        # pollers get their own Client per seat).
        parsed = urllib.parse.urlparse(self.endpoint)
        self._host = parsed.hostname or "127.0.0.1"
        self._port = parsed.port or (443 if parsed.scheme == "https" else 80)
        self._https = parsed.scheme == "https"
        self._conn: http.client.HTTPConnection | None = None

    def _connection(self) -> http.client.HTTPConnection:
        if self._conn is None:
            cls = (
                http.client.HTTPSConnection
                if self._https
                else http.client.HTTPConnection
            )
            self._conn = cls(self._host, self._port, timeout=self.timeout)
        return self._conn

    def call(self, method: str, body: dict) -> dict:
        started = time.perf_counter()
        try:
            conn = self._connection()
            conn.request(
                "POST",
                f"{SERVICE}/{method}",
                body=json.dumps(body).encode(),
                headers={
                    "content-type": "application/json",
                    "connect-protocol-version": "1",
                    "authorization": f"Bearer {self.token}",
                },
            )
            resp = conn.getresponse()
            raw = resp.read()
        except (http.client.HTTPException, TimeoutError, OSError) as err:
            self._conn = None  # force a fresh connection next call
            self.stats.record(
                method, (time.perf_counter() - started) * 1000, "transport"
            )
            raise RpcError(method, "transport", str(err)) from err
        elapsed = (time.perf_counter() - started) * 1000
        if resp.status >= 400:
            try:
                detail = json.loads(raw or b"{}")
            except json.JSONDecodeError:
                detail = {}
            code = detail.get("code", f"http_{resp.status}")
            self.stats.record(method, elapsed, code)
            raise RpcError(method, code, detail.get("message", ""))
        self.stats.record(method, elapsed, None)
        return json.loads(raw or b"{}")

    def session(self, session_id: str) -> dict:
        return self.call("GetSession", {"sessionId": session_id})["session"]

    def apply(self, view: dict, command: dict) -> dict:
        return self.call(
            "ApplyCommand",
            {
                "sessionId": view["sessionId"],
                "requestId": str(uuid.uuid4()),
                # ProtoJSON carries uint64 as a string; echo it back as-is.
                "expectedStateVersion": str(view.get("stateVersion", "0")),
                "authorityEpoch": str(view.get("authorityEpoch", "0")),
                "expectedTurnToken": "0",
                **command,
            },
        )


def auto_command(view: dict) -> dict | None:
    """The CLI `auto` Hearts move for the viewer, or None if not acting."""
    hand = view.get("activeHand")
    if not hand or hand.get("actingMemberId") != view.get("viewerMemberId"):
        return None
    for legal in hand.get("legalActions", []):
        if "passCards" in legal:
            selection = legal["passCards"]
            count = max(1, int(selection.get("minCards", 1)))
            cards = selection.get("eligibleCards", [])[:count]
            return {
                "act": {
                    "handId": hand["handId"],
                    "hearts": {"passCards": {"cards": cards}},
                }
            }
        if "playCards" in legal:
            cards = legal["playCards"].get("eligibleCards", [])
            if not cards:
                return None
            return {
                "act": {
                    "handId": hand["handId"],
                    "hearts": {"playCard": cards[0]},
                }
            }
    return None


def play_hand(
    clients: list[Client],
    by_member: dict[str, Client],
    session_id: str,
    deadline: float,
) -> int:
    """Play one hand to completion; returns the number of moves applied.

    The owner view names the acting member; only that seat then reads
    its own view (legal actions are per-viewer) and applies its move.
    """
    moves = 0
    while moves < MOVES_PER_HAND:
        if time.monotonic() > deadline:
            raise TimeoutError(
                f"hand on {session_id} stalled at {moves} moves"
            )
        owner_view = clients[0].session(session_id)
        acting = (owner_view.get("activeHand") or {}).get("actingMemberId")
        client = by_member.get(acting or "")
        if client is None:
            raise RuntimeError(
                f"no seat could act on {session_id} after {moves} moves"
            )
        view = owner_view if client is clients[0] else client.session(session_id)
        command = auto_command(view)
        if command is None:
            raise RuntimeError(
                f"acting seat had no legal move on {session_id} "
                f"after {moves} moves"
            )
        client.apply(view, command)
        moves += 1
    return moves


def create_seated_table(
    endpoint: str, stats: Stats, label: str, timeout: float
) -> tuple[list[Client], dict[str, Client], str]:
    """Create one Hearts table with four seated bots.

    Returns (clients by seat, clients by member id, session id).
    """
    clients = [
        Client(endpoint, f"test:load-{label}-{seat}", stats, timeout)
        for seat in range(SEATS)
    ]
    created = clients[0].call(
        "CreateSession",
        {
            "requestId": str(uuid.uuid4()),
            "title": f"load {label}",
            "displayName": f"{label}-0",
        },
    )
    session_id = created["session"]["sessionId"]
    join_code = created["joinCode"]
    for seat in range(1, SEATS):
        clients[seat].call(
            "JoinSession",
            {
                "requestId": str(uuid.uuid4()),
                "joinCode": join_code,
                "displayName": f"{label}-{seat}",
            },
        )
    view = clients[0].session(session_id)
    view = apply_and_refresh(
        clients[0],
        view,
        {"selectGame": {"game": "GAME_HEARTS", "rulesVersion": "1"}},
    )
    # The owner holds seat 1; seat the guests (member ids are join order).
    members = sorted(
        (m["memberId"] for m in view.get("members", [])),
        key=lambda member_id: int(member_id),
    )
    for seat_number, member_id in enumerate(members[1:], start=2):
        view = apply_and_refresh(
            clients[0],
            view,
            {"setSeat": {"memberId": member_id, "seatNumber": seat_number}},
        )

    by_member = {
        client.session(session_id)["viewerMemberId"]: client
        for client in clients
    }
    return clients, by_member, session_id


def run_table(
    endpoint: str,
    stats: Stats,
    label: str,
    hands: int,
    timeout: float,
    deadline_s: float,
    poll_interval_s: float | None,
) -> dict:
    """Create one table, seat four bots, play `hands` Hearts hands.

    With poll_interval_s set (the hot table), one poller per seat reads
    the session continuously while hands play.
    """
    clients, by_member, session_id = create_seated_table(
        endpoint, stats, label, timeout
    )
    stop_polling = threading.Event()
    pollers = []
    if poll_interval_s is not None:
        for seat in range(SEATS):
            poller_client = Client(
                endpoint, f"test:load-{label}-{seat}", stats, timeout
            )
            poller = threading.Thread(
                target=poll_seat,
                args=(poller_client, session_id, poll_interval_s,
                      stop_polling),
                daemon=True,
            )
            poller.start()
            pollers.append(poller)
    moves = 0
    try:
        for _ in range(hands):
            view = clients[0].session(session_id)
            apply_and_refresh(clients[0], view, {"startHand": {}})
            moves += play_hand(
                clients, by_member, session_id,
                time.monotonic() + deadline_s,
            )
            # A finished hand still occupies the table until the leader
            # settles it with endHand; only then can the next hand start.
            view = clients[0].session(session_id)
            apply_and_refresh(clients[0], view, {"endHand": {}})
    finally:
        stop_polling.set()
        for poller in pollers:
            poller.join(timeout=5)
    return {"label": label, "session_id": session_id, "hands": hands,
            "moves": moves}


def apply_and_refresh(client: Client, view: dict, command: dict) -> dict:
    client.apply(view, command)
    return client.session(view["sessionId"])


def poll_seat(
    client: Client,
    session_id: str,
    interval_s: float,
    stop: threading.Event,
) -> None:
    while not stop.is_set():
        try:
            client.session(session_id)
        except RpcError:
            pass  # already counted in Stats; keep polling
        stop.wait(interval_s)


def run_contention(
    endpoint: str, threads: int, rounds: int, timeout: float
) -> dict:
    """Race duplicate ApplyCommand attempts against one state version.

    Each round reads the acting seat's view once, then releases
    `threads` barrier-synchronized attempts carrying that same view
    (same expected state version and authority epoch, same legal
    command, distinct request ids) as the acting principal. Exactly
    one attempt per round should win; the rest should be rejected as
    conflicts. Uses its own Stats so the expected rejections do not
    count against the main run's error rate. A fresh hand is started
    whenever the current one runs out of moves (56 per hand).
    """
    stats = Stats()
    clients, by_member, session_id = create_seated_table(
        endpoint, stats, "contention", timeout
    )
    view = clients[0].session(session_id)
    apply_and_refresh(clients[0], view, {"startHand": {}})
    moves_in_hand = 0
    round_outcomes: list[list[str | None]] = []
    latencies: list[float] = []
    for _ in range(rounds):
        if moves_in_hand >= MOVES_PER_HAND:
            view = clients[0].session(session_id)
            apply_and_refresh(clients[0], view, {"endHand": {}})
            view = clients[0].session(session_id)
            apply_and_refresh(clients[0], view, {"startHand": {}})
            moves_in_hand = 0
        owner_view = clients[0].session(session_id)
        acting = (owner_view.get("activeHand") or {}).get("actingMemberId")
        actor = by_member.get(acting or "")
        if actor is None:
            raise RuntimeError("contention: no seat could act")
        actor_view = (
            owner_view if actor is clients[0]
            else actor.session(session_id)
        )
        command = auto_command(actor_view)
        if command is None:
            raise RuntimeError("contention: acting seat had no legal move")
        barrier = threading.Barrier(threads)
        # Sentinel, not None: a thread that dies before applying must
        # not be tallied as a winner (None means the server accepted).
        outcomes: list[str | None] = ["not_run"] * threads
        attempt_ms: list[float] = [0.0] * threads

        def attempt(index: int) -> None:
            # Own connection per thread, same principal as the actor.
            client = Client(endpoint, actor.token, stats, timeout)
            started = time.perf_counter()
            try:
                barrier.wait(timeout=30)
                # Time the attempt, not the barrier wait: threads that
                # arrive early would otherwise report inflated latency.
                started = time.perf_counter()
                client.apply(actor_view, command)
                outcomes[index] = None
            except RpcError as err:
                outcomes[index] = err.code
            except Exception as err:  # barrier timeout etc.
                outcomes[index] = f"harness:{type(err).__name__}"
            attempt_ms[index] = (time.perf_counter() - started) * 1000

        racers = [
            threading.Thread(target=attempt, args=(i,))
            for i in range(threads)
        ]
        for racer in racers:
            racer.start()
        for racer in racers:
            racer.join(timeout=60)
        if any(racer.is_alive() for racer in racers):
            raise RuntimeError("contention: attempt thread did not finish")
        round_outcomes.append(outcomes)
        latencies.extend(attempt_ms)
        moves_in_hand += sum(1 for o in outcomes if o is None)
    report = contention_report(round_outcomes, latencies, threads)
    report["session_id"] = session_id
    return report


def run_idle(
    endpoint: str,
    tables: int,
    pollers_per_table: int,
    interval_s: float,
    duration_s: float,
    timeout: float,
) -> dict:
    """Poll created-but-idle tables with GetSession for a fixed window.

    Setup (CreateSession) is excluded from the measured window; only
    poll requests count toward the per-table rate and the idle
    table-hour extrapolation.
    """
    setup_stats = Stats()
    session_ids = []
    for n in range(tables):
        owner = Client(
            endpoint, f"test:load-idle-{n}-0", setup_stats, timeout
        )
        created = owner.call(
            "CreateSession",
            {
                "requestId": str(uuid.uuid4()),
                "title": f"load idle-{n}",
                "displayName": f"idle-{n}-0",
            },
        )
        session_ids.append(created["session"]["sessionId"])
    stats = Stats()
    stop = threading.Event()
    pollers = []
    for n, session_id in enumerate(session_ids):
        for p in range(pollers_per_table):
            client = Client(
                endpoint, f"test:load-idle-{n}-0", stats, timeout
            )
            poller = threading.Thread(
                target=poll_seat,
                args=(client, session_id, interval_s, stop),
                daemon=True,
            )
            pollers.append(poller)
    started = time.monotonic()
    for poller in pollers:
        poller.start()
    time.sleep(duration_s)
    stop.set()
    for poller in pollers:
        poller.join(timeout=5)
    elapsed = time.monotonic() - started
    measured = stats.report()
    return idle_report(
        total_requests=measured["total_calls"],
        errors=measured["total_errors"],
        tables=tables,
        pollers_per_table=pollers_per_table,
        duration_s=elapsed,
        latencies_ms=list(stats.latencies.get("GetSession", [])),
    )


def is_loopback(endpoint: str) -> bool:
    host = urllib.parse.urlparse(endpoint).hostname or ""
    return host in {"127.0.0.1", "localhost", "::1"}


def wait_healthy(endpoint: str, proc: subprocess.Popen, timeout_s: float) -> None:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(
                f"server exited early with status {proc.returncode}"
            )
        try:
            with urllib.request.urlopen(
                f"{endpoint}/healthz", timeout=2
            ) as resp:
                if resp.status == 200:
                    return
        except (urllib.error.URLError, OSError):
            time.sleep(0.1)
    raise TimeoutError(f"server at {endpoint} not healthy in {timeout_s}s")


def spawn_server(binary: str, port: int, store: str) -> subprocess.Popen:
    env = {
        **os.environ,
        "DEKKI_AUTH_MODE": "test",
        "DEKKI_STORE": store,
        "DEKKI_INTEROP_ADDR": f"127.0.0.1:{port}",
    }
    return subprocess.Popen(
        [binary], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--endpoint", default="http://127.0.0.1:8080")
    parser.add_argument(
        "--server-bin",
        help="spawn this dekki-server (test auth) instead of using a "
        "running server; --endpoint's port is used for the bind",
    )
    parser.add_argument(
        "--store",
        default="memory",
        help="DEKKI_STORE for a spawned server (memory, sqlite:<path>)",
    )
    parser.add_argument("--tables", type=int, default=16)
    parser.add_argument("--hands-per-table", type=int, default=2)
    parser.add_argument("--hot-hands", type=int, default=4)
    parser.add_argument(
        "--hot-poll-ms",
        type=int,
        default=50,
        help="per-seat GetSession poll interval on the hot table",
    )
    parser.add_argument(
        "--contention-threads",
        type=int,
        default=0,
        help="opt-in same-table write-contention probe: threads racing "
        "duplicate ApplyCommand attempts per round (0 = off)",
    )
    parser.add_argument(
        "--contention-rounds",
        type=int,
        default=10,
        help="contention rounds when --contention-threads > 0",
    )
    parser.add_argument(
        "--idle-tables",
        type=int,
        default=0,
        help="opt-in idle-table polling phase: idle tables to poll "
        "(0 = off)",
    )
    parser.add_argument(
        "--idle-poll-ms",
        type=int,
        default=1000,
        help="GetSession poll interval per idle-table poller",
    )
    parser.add_argument(
        "--idle-duration-s",
        type=float,
        default=10.0,
        help="idle polling window, seconds",
    )
    parser.add_argument(
        "--idle-pollers-per-table",
        type=int,
        default=1,
        help="pollers per idle table, all reading as the table owner "
        "(e.g. 4 to model four seats' polling volume)",
    )
    parser.add_argument("--timeout", type=float, default=10.0,
                        help="per-request timeout, seconds")
    parser.add_argument("--hand-deadline", type=float, default=120.0,
                        help="per-hand completion deadline, seconds")
    parser.add_argument("--max-error-rate", type=float, default=0.0)
    parser.add_argument(
        "--allow-remote",
        action="store_true",
        help="permit a non-loopback endpoint (never for staging "
        "measurements from this local slice; see docs/perf/launch-load.md)",
    )
    parser.add_argument("--json", action="store_true",
                        help="print the full result as one JSON object")
    args = parser.parse_args(argv)

    if not is_loopback(args.endpoint) and not args.allow_remote:
        parser.error(
            f"endpoint {args.endpoint} is not loopback; this harness is "
            "local-only without --allow-remote"
        )
    if args.tables < 0 or args.hands_per_table < 1 or args.hot_hands < 0:
        parser.error("tables/hot-hands must be >= 0, hands-per-table >= 1")
    if args.contention_threads == 1 or args.contention_threads < 0 or (
        args.contention_threads and args.contention_rounds < 1
    ):
        parser.error(
            "contention-threads must be 0 (off) or >= 2, and "
            "contention-rounds >= 1 when the probe is enabled"
        )
    if args.idle_tables < 0 or (
        args.idle_tables
        and (
            args.idle_poll_ms < 1
            or args.idle_duration_s <= 0
            or args.idle_pollers_per_table < 1
        )
    ):
        parser.error(
            "idle-tables must be >= 0; idle poll interval, duration, "
            "and pollers-per-table must be positive when enabled"
        )

    proc = None
    if args.server_bin:
        port = urllib.parse.urlparse(args.endpoint).port or 8080
        proc = spawn_server(args.server_bin, port, args.store)
        try:
            wait_healthy(args.endpoint, proc, timeout_s=30)
        except Exception:
            proc.terminate()
            raise

    stats = Stats()
    results: list[dict] = []
    failures: list[str] = []
    lock = threading.Lock()

    def worker(label: str, hands: int, poll_ms: int | None) -> None:
        try:
            result = run_table(
                args.endpoint,
                stats,
                label,
                hands,
                args.timeout,
                args.hand_deadline,
                poll_ms / 1000.0 if poll_ms else None,
            )
            with lock:
                results.append(result)
        except Exception as err:  # counted in Stats when it was an RPC
            with lock:
                failures.append(f"{label}: {err}")

    threads = [
        threading.Thread(
            target=worker, args=(f"table-{n}", args.hands_per_table, None)
        )
        for n in range(args.tables)
    ]
    if args.hot_hands:
        threads.append(
            threading.Thread(
                target=worker, args=("hot", args.hot_hands, args.hot_poll_ms)
            )
        )
    contention = None
    idle = None
    started = time.monotonic()
    elapsed = 0.0
    try:
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        # Throughput is over the table phase only; the opt-in phases
        # below have their own durations and must not dilute it.
        elapsed = time.monotonic() - started
        # Opt-in phases run after the tables so their measurements are
        # not contending with the table load (and vice versa).
        if args.contention_threads:
            try:
                contention = run_contention(
                    args.endpoint,
                    args.contention_threads,
                    args.contention_rounds,
                    args.timeout,
                )
                if (
                    contention["rounds_with_exactly_one_winner"]
                    != contention["rounds"]
                ):
                    failures.append(
                        "contention: "
                        f"{contention['winners']} winners over "
                        f"{contention['rounds']} rounds (expected "
                        "exactly one per round)"
                    )
            except Exception as err:
                failures.append(f"contention: {err}")
        if args.idle_tables:
            try:
                idle = run_idle(
                    args.endpoint,
                    args.idle_tables,
                    args.idle_pollers_per_table,
                    args.idle_poll_ms / 1000.0,
                    args.idle_duration_s,
                    args.timeout,
                )
                if idle["errors"]:
                    failures.append(
                        f"idle: {idle['errors']} poll errors over "
                        f"{idle['total_requests']} requests"
                    )
            except Exception as err:
                failures.append(f"idle: {err}")
    finally:
        if not elapsed:
            elapsed = time.monotonic() - started
        if proc is not None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()

    report = stats.report()
    hands_done = sum(r["hands"] for r in results)
    moves_done = sum(r["moves"] for r in results)
    summary = {
        "config": {
            "endpoint": args.endpoint,
            "spawned_server": bool(args.server_bin),
            "store": args.store if args.server_bin else "external",
            "tables": args.tables,
            "hands_per_table": args.hands_per_table,
            "hot_hands": args.hot_hands,
            "hot_poll_ms": args.hot_poll_ms,
            "seats_per_table": SEATS,
            "contention_threads": args.contention_threads,
            "contention_rounds": args.contention_rounds
            if args.contention_threads
            else None,
            "idle_tables": args.idle_tables,
            "idle_poll_ms": args.idle_poll_ms if args.idle_tables else None,
            "idle_duration_s": args.idle_duration_s
            if args.idle_tables
            else None,
            "idle_pollers_per_table": args.idle_pollers_per_table
            if args.idle_tables
            else None,
        },
        "contention": contention,
        "idle": idle,
        "elapsed_s": round(elapsed, 3),
        "tables_completed": len(results),
        "tables_failed": args.tables + bool(args.hot_hands) - len(results),
        "failures": failures,
        "hands_completed": hands_done,
        "moves_applied": moves_done,
        "hands_per_s": round(hands_done / elapsed, 3) if elapsed else None,
        "commands_per_s": round(
            report["methods"].get("ApplyCommand", {}).get("count", 0)
            / elapsed,
            3,
        )
        if elapsed
        else None,
        **report,
    }
    if args.json:
        print(json.dumps(summary, indent=2, sort_keys=True))
    else:
        command = report["methods"].get("ApplyCommand", {})
        print(
            f"tables {len(results)}/{args.tables + bool(args.hot_hands)} "
            f"hands {hands_done} moves {moves_done} "
            f"in {elapsed:.2f}s ({summary['hands_per_s']} hands/s)"
        )
        print(
            f"ApplyCommand n={command.get('count', 0)} "
            f"p50={command.get('p50_ms')}ms p95={command.get('p95_ms')}ms "
            f"p99={command.get('p99_ms')}ms max={command.get('max_ms')}ms"
        )
        print(
            f"errors {report['total_errors']}/{report['total_calls']} "
            f"({report['error_rate']:.4%}) {report['errors_by_code']}"
        )
        if contention is not None:
            lat = contention["attempt_latency"]
            print(
                f"contention {contention['threads']} threads x "
                f"{contention['rounds']} rounds: "
                f"{contention['winners']} winners, "
                f"{contention['rejected']} rejected "
                f"{contention['errors_by_code']}; attempt "
                f"p50={lat.get('p50_ms')}ms p95={lat.get('p95_ms')}ms "
                f"p99={lat.get('p99_ms')}ms max={lat.get('max_ms')}ms"
            )
        if idle is not None:
            lat = idle["latency"]
            print(
                f"idle {idle['tables']} tables x "
                f"{idle['pollers_per_table']} poller(s) for "
                f"{idle['duration_s']}s: {idle['total_requests']} "
                f"requests, {idle['requests_per_table_per_s']}/table/s, "
                f"{idle['requests_per_idle_table_hour']} "
                f"requests/idle-table-hour, errors {idle['errors']}; "
                f"GetSession p50={lat.get('p50_ms')}ms "
                f"p95={lat.get('p95_ms')}ms p99={lat.get('p99_ms')}ms"
            )
        for failure in failures:
            print(f"FAILED {failure}", file=sys.stderr)
    if failures or report["error_rate"] > args.max_error_rate:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
