# Compatibility and changelog

## Policy

Dekki's public API is `dekki.card.v1`, published as a protobuf module.
Compatibility is enforced by `buf breaking` against the last release,
and by the rules below.

### Before the first public release tag

There is no public release tag yet (`v*` or `api/v*`, tracked in #33).
Until the first one exists:

- Breaking schema changes are allowed **only** when explicitly
  documented with a `proto-break` note in the PR body.
- `scripts/ci-checks.py` runs `buf breaking` against the merge base
  and reports findings as **advisory warnings** — it does not fail the
  build.
- Deleted field tags and enum values should still be reserved (see the
  #168 precedent below); the reservation is what makes a later
  compatibility check meaningful.

### After the first public release tag

Once the first public release tag exists:

- `buf breaking` becomes a **required** CI check.
- Deleted field tags and enum values **must** be reserved, never reused.
- New fields must be optional or repeated, or carry a safe default; new
  enum values must not change the meaning of existing ones.
- A new rules version (for example `hearts` v2) is a new
  `rules_version` string with its own settings and its own rules doc —
  old versions keep working for existing runs and replays.

### What never breaks within a version

- Field numbers and names, enum numbers and names.
- The Connect unary mapping (`POST /dekki.card.v1.CardTableService/<Method>`).
- The `ErrorInfo` detail shape (`reason`, `domain`, `metadata`).
- ProtoJSON encoding of 64-bit integers as strings.
- Request-ID idempotency and the 24-hour receipt retention.
- Cursor monotonicity and the reset-snapshot contract.

## Buf lint comment rules

Every RPC, service, message, field, oneof, enum and enum value in the
proto must carry a doc comment. `api/buf.yaml` enables the rules:

```yaml
lint:
  use:
    - STANDARD
    - COMMENT_ENUM
    - COMMENT_ENUM_VALUE
    - COMMENT_FIELD
    - COMMENT_MESSAGE
    - COMMENT_ONEOF
    - COMMENT_RPC
    - COMMENT_SERVICE
```

`buf lint api` runs in CI (`scripts/ci-checks.py`, `protobuf-lint`
check). The four files other workers own — `table.proto`,
`history.proto`, `account.proto`, `big_two.proto` — are temporarily
exempt from the comment rules only, via `ignore_only` in
`api/buf.yaml`; `STANDARD` still applies to them. Their comments are a
follow-up to #105: remove each path from `ignore_only` when its file is
fully commented, and delete `ignore_only` entirely once it is empty.
At that point every RPC and message in the module has both a doc comment
and a section in [reference](reference.md).

Comment-only changes do not alter the wire: comments are source info,
and the checked-in descriptor
(`crates/proto/schema/dekki.card.v1.bin`, built with
`--exclude-source-info`) is byte-identical before and after a
comment-only edit. The generated bindings do carry the comments (as doc
comments in the Rust, Dart and TypeScript output), so they are
regenerated in the same PR — `buf generate api`, then `dart format
app/lib/api/gen clients/dart/lib/src/gen` — and CI fails if they are
stale.

## Changelog

### Unreleased (this PR, #105)

- `docs/api/` is added: the developer documentation the architecture
  promises — overview and quick start, authentication, HTTP mapping,
  errors, idempotency and retries, cursors and snapshots, permissions,
  invites, per-version game rules, compatibility, sandbox, and a
  complete reference.
- `buf lint` comment rules (`COMMENT_ENUM`, `COMMENT_ENUM_VALUE`,
  `COMMENT_FIELD`, `COMMENT_MESSAGE`, `COMMENT_ONEOF`, `COMMENT_RPC`,
  `COMMENT_SERVICE`) are enabled in `api/buf.yaml`, with a documented
  temporary `ignore_only` for `table.proto`, `history.proto`,
  `account.proto` and `big_two.proto`.
- Doc comments added to every RPC, message, field, oneof, enum and enum
  value in `common.proto`, `commands.proto`, `euchre.proto`,
  `hearts.proto`, `holdem.proto`, `service.proto` and
  `nearby/v1/envelope.proto` (249 lint findings fixed).
- **Follow-up (not in this PR):** doc comments for `table.proto`
  (96 findings), `history.proto` (106), `account.proto` (32) and
  `big_two.proto` (14) — 248 findings in files other workers own — and
  removing their `ignore_only` entries. The reference page already
  documents those messages; only the proto comments are outstanding.

### Earlier (pre-release, documented for context)

- **#168 — generic turn actions retired.** `TurnCommand` carried
  generic turn actions in tags 2–11 (`play_cards`, `pass_cards`,
  `pass_turn`, `choose_trump`, `discard`, `check`, `call`, `wager_to`,
  `fold`, `all_in`). Each game now sends its turn action through its
  own per-game slot (`hearts`, `hold_em`, `big_two`, `euchre`), so
  there is exactly one way to send each action. The tags and names are
  reserved and must never be reused. Pre-release break, before the
  first public tag (#121).
- **Interop fixture.** `GetRuleCatalog` serves a fixed fixture (one
  Hold'em entry, `rules_version` `interop-v1`) until the game modules
  land (#76–#79) and the catalog switches to production.
