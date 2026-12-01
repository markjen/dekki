# Sandbox

> **Planned, not live.** The sandbox endpoint does not exist yet
> (issue #106, depends on #93, #53 and #39). This page documents what
> it will be, so third-party developers know what to expect — and what
> to use in the meantime.

## What it will be

`sandbox.dekki.games` (or `api.sandbox.`) runs the current release in
the `dekki-sandbox` project (GCP project `1058726932536`), with:

- its own Firestore database and its own Identity Platform tenant —
  sandbox accounts, tables and chips are entirely separate from
  production;
- tight per-principal and per-IP quotas;
- tables auto-archived after inactivity, and a periodic reset that
  wipes sandbox state;
- no production data, ever.

It will be defined in `infra/envs/sandbox` and deployed by the same pipeline
as staging and production. The starter-client examples (#96) will run
against it in a scheduled CI job, so the sandbox doubles as the
public-API smoke test.

## Limits (planned)

| Limit | Value |
| --- | --- |
| Quotas | Tight per-principal and per-IP quotas (exact numbers to be set when the environment lands) |
| Table lifetime | Auto-archived after inactivity |
| State lifetime | Periodic reset; do not store anything in the sandbox you need to keep |
| Data | No production data; sandbox tables, members and chips are not portable to production |

The exact quota numbers and the reset schedule will be written here
when #106 lands; until then, treat any number you see elsewhere as
unconfirmed.

## What to use until then

Run the server locally — it is the same code, with the test verifier
instead of Identity Platform:

```sh
cargo build --locked -p dekki-service --features test-principal
DEKKI_AUTH_MODE=test target/debug/dekki-server
```

Then follow the [quick start](README.md#quick-start) with a test token
(`test:alice`). The local server keeps state in memory and forgets it on
restart, which is the same shape as the sandbox's periodic reset, only
faster.

## When the sandbox lands

- Sign up (or sign in anonymously) with the sandbox project's Identity
  Platform tenant — a sandbox token does not authenticate against
  production, and vice versa; see
  [authentication](authentication.md).
- Point the starter clients at `https://sandbox.dekki.games` instead of
  the local server. No code changes are needed: the RPCs, the Connect
  mapping, the error model and the idempotency rules are identical.
- Expect tables to disappear: build your client to re-create a table
  and re-join from a saved join code rather than assuming a sandbox
  table persists.
