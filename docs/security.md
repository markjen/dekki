# Security review and threat model

Issue [#122](https://github.com/markjen/dekki/issues/122) (epic #34). This document
records the threat model and the results of the review done on 2026-11-30
against `origin/main` at `8f66b5a`. Every claim below was checked against the
code or configuration named beside it; where a protection is missing or
could not be verified, it is recorded as a finding, not as a pass.

Scope of this review: the threat model, the verification of the protections
that exist, the dependency/secret scanning wired into CI, and the
authorization test matrix. It is a code-and-configuration review, not a
live penetration test. The optional external review and the staging
penetration pass stay open as the human remainder (see
[Remainder](#remainder)).

## System under review

Dekki is a persistent, invite-only card table: a Rust table service behind a
Connect unary API, a Flutter client (web, Android, iOS), a local-host mode
over LAN/Nearby, and Google Cloud infrastructure (Cloud Run, Firestore,
Cloud KMS, Cloud Tasks, Secret Manager, Terraform).

State at review time, because it changes what "verified" means:

- The service is **not yet deployed**: `infra/modules/app/main.tf` still
  deploys a hello-image skeleton, and the deploy pipeline is issue #93.
  Nothing below has been proven against a live service; the staging
  verification is issue #118.
- `JoinSession` / `ResolveInvite` are live (#73): `CreateSession` mints a
  real code, `ResolveInvite` answers the title for a live code, and
  `JoinSession` admits a second member. Authorization findings below
  still cover the owner/stranger boundary; member-vs-host distinctions
  between two joined players are now exercisable (F-06).
- Game flow (`act`, hand views) has not landed (#73 slice). No stored event
  carries hidden cards yet.

## Assets

| Asset | Where it lives | Who must never see it |
| --- | --- | --- |
| Invite codes (40-bit) | HMAC index + envelope-encrypted code (`crates/invite`) | Anyone who is not invited; never in logs |
| Deck order + per-hand salt | Restricted audit storage only (`docs/privacy-data.md`) | All players and all logs; only the salted commitment may be published |
| Identity Platform ID tokens, local reconnect credentials | Client memory / secure storage (planned) | Anyone else; never in logs or link records |
| Host P-256 private key | Local host device | Anyone but the host |
| KMS keys (HMAC, envelope, audit) | Cloud KMS, `dekki-prod` / `dekki-staging` | Anyone but the runtime service account |
| Firestore table state, event log, receipts | Firestore via the runtime service account | Non-members |
| Terraform state / plan artifacts | Operator only | Anyone outside the operator set |

## Actors and trust boundaries

- **Guest / stranger**: authenticated (Identity Platform anonymous) but not
  a member of a table. Must get `PERMISSION_DENIED`, never data.
- **Member / host**: a table member; the host additionally drives chip
  adjustments, seating and removal. The host is trusted with the complete
  deck in local mode (`docs/architecture.md`).
- **Cloud runtime**: the `dekki-runtime-<env>` service account. It holds all
  data access; callers hold none.
- **Local host**: a player's device acting as authority for its own tables.
  Its P-256 key is the root of trust for its tables; clients pin the key
  fingerprint at pairing.
- **CI / deploy identities**: GitHub Actions via Workload Identity Federation.
  Plan identities read; apply identities write; the two are separated by WIF
  conditions (see [Infrastructure](#infrastructure)).
- **Operator**: project Owner / the human who can read audit storage. The
  broadest access in the system; deliberately narrow in number, not in scope.

The service trusts Identity Platform tokens and Cloud Tasks OIDC tokens, and
nothing else, at the edge. The local host trusts its own key and the pairing
fingerprint. Clients trust the service only through TLS + the token they
present; the web client additionally trusts the single CORS origin the
service allows.

## Review results

### Invites — brute force against the rate limits

Verified in `crates/invite/src/limits.rs`, `admission.rs`, `index.rs`,
`code.rs`:

- Codes are 8-character Crockford, **40 bits of entropy** from the caller's
  cryptographic random source (`InviteCode::from_entropy`). The space is
  ~2^40.
- Lookup is by **HMAC tag**, never by comparing a presented code against a
  stored code, so there is no code-comparison timing channel to exploit.
  `Debug` on codes, envelopes, tags and URLs is redacted, and a dedicated
  test asserts no log line can carry a code or invite URL
  (`crates/invite/src/lib.rs`, `logs_never_carry_codes_or_invite_urls`).
- Failed guesses are charged to **two rolling buckets**: 10 failures per
  rolling hour per code, 50 per rolling hour per client IP, then a 1-hour
  lockout (`CODE_FAILURE_LIMIT`, `IP_FAILURE_LIMIT`). Buckets persist with
  the head commit, are re-loaded fresh for every attempt, and a lockout is
  checked before the code, so a valid code presented during a lockout is
  refused, not admitted.
- A counted failure still presents as `INVITE_INACTIVE`: a guesser is never
  told the guess was charged. Rotated or expired codes (90-day lifetime,
  epoch re-checked at commit) are dead and charge nothing.
- At the limits, brute force is infeasible: 10 guesses/hour/code against a
  2^40 space, and 50 guesses/hour/IP across all codes.

Findings:

- **F-01 (closed, #73): the limits are live.** `ResolveInvite` and
  `JoinSession` are wired in `crates/service/src/http/mod.rs` and the
  per-code (10/hour) and per-IP (50/hour) buckets decide every guess,
  with a one-hour lockout and an alert after the lockout write commits.
- **F-02 (closed, #73): the IP comes from the transport.** `JoinSession`
  reads the client IP as the last entry of `X-Forwarded-For` — the entry
  Cloud Run appends, so it is the connecting IP as seen by Cloud Run.
  A client can only prepend entries, never forge or remove the trailing
  one, so a spoofed leading entry cannot pick a fresh bucket per guess.
  Covered by `join_session_uses_the_last_forwarded_ip` in
  `crates/service/tests/service.rs`.
- **F-03 (accepted risk, note):** the IP bucket is shared by everyone
  behind one NAT/outbound IP, so a lockout can collateral-block innocent
  players on a shared network. The per-code bucket still protects the
  code itself. No change proposed; revisit if lockout reports arrive.

### Authorization — checked on every read and command

Verified in `crates/service/src/http/mod.rs`, `service.rs`,
`history/mod.rs`, `crates/auth/src/*`, `crates/table/src/*`:

- **Authenticate first, on every route.** The `unary` helper verifies the
  `Authorization: Bearer` token before decoding the call; the catalog
  route is the deliberate exception (public rules catalog, no data).
  `GetRuleCatalog` needs no credential by design.
- **Token verification is strict.** Identity Platform tokens must be RS256
  (algorithm pinned, never `none`), with `aud` = project ID,
  `iss = https://securetoken.google.com/<project>`, and `exp`/`iat`/
  `auth_time` checked against the injected clock with a bounded skew
  (`crates/auth/src/identity_platform.rs`). Local reconnect credentials
  are ES256 JWTs with `aud = dekki-local` and
  `iss = dekki-host:<fingerprint>` (`crates/auth/src/local.rs`). Cloud
  Tasks timer callbacks verify RS256 OIDC tokens with issuer
  `accounts.google.com`, audience = the callback URL, and `email` exactly
  the timer-invoker service account
  (`crates/service/src/timer_gcp.rs`).
- **The test verifier cannot reach production.** `TestVerifier` accepts
  any well-formed `test:` token, but only behind the `test-principal`
  cargo feature; `dekki-server` selects it only when
  `DEKKI_AUTH_MODE=test` *and* the binary was built with that feature,
  and the `Dockerfile` builds with no `--features` flag, so the deployed
  image cannot select test mode.
- **Membership is enforced in the machine and in every read.**
  `apply_command` goes through `dekki_store::execute` against
  `TableMachine`; non-members are refused with `NotMember` before anything
  commits (`crates/store/src/contract.rs`,
  `crates/table/src/lifecycle/membership.rs`). `get_session`,
  `read_events` and the `view()` helper refuse non-members. History reads
  (`ListHands`, `GetHand`, `ListChipEntries`) verify membership first via
  `history_member`.
- **Host-only operations refuse non-hosts.** Chip adjustments return
  `PermissionDenied` for non-hosts
  (`crates/table/src/chips/mod.rs`). Member removal is owner-only: a
  non-owner, or the owner removing themself, gets `PermissionDenied`
  (landed PR #225, re-checked in `docs/privacy-data.md`).
- **Retired members keep history access.** History reads accept any member
  the table ever had — active, leaving or retired — because a retired
  member keeps access to the history they took part in (#70). Live views
  and event reads still require an *active* member.
- **The matrix is tested.** `crates/service/tests/authz_matrix.rs`
  asserts the role × RPC matrix over the real router (see
  [Authorization matrix](#authorization-matrix)) and runs in CI as part of
  `cargo test`.

Findings:

- **F-04 (resolved, #86): retired history is scoped to the hand.**
  Hand starts record their seated participants in the log, and a
  retired member's `ListHands`/`GetHand` cover only hands whose
  recorded participants include them; a scoped-out hand reads as
  unknown. Hands whose log rows predate participant recording stay
  table-scoped, because non-participation cannot be proved from the
  log. Active and leaving members stay unscoped — they can watch the
  table live.
- **F-05 (resolved, #86): `ListMySessions` is caller-scoped.** It scans
  only the caller's own `{issuer}/{subject}/` prefix of the account table
  index and checks each entry against the table's head. An entry the head
  does not back (a missing table, or a membership that never knew the
  caller) is skipped, so a stale or forged index entry reveals nothing.
  There is no session ID in the request, so a stranger gets an empty
  list, never another account's tables.
- **F-06 (accepted limitation): member-vs-host is not exercisable yet.**
  A second member can now join (`JoinSession`, #73), so the matrix can
  gain a plain-member column — but it has not been re-extended yet, and
  until it is, the matrix cannot distinguish a plain member from the host.

### Hidden cards — leakage through views, logs, crash reports, timing, errors

Verified in `crates/service/src/service.rs`, `history/mod.rs`,
`crates/table/src/projection.rs`, `crates/invite/src/*`:

- **Views carry no hidden cards.** `SessionView.active_hand` is always
  `None` today; the machine owns hand state and no hand view is emitted.
- **Replays are deny-by-default.** `GetHand` projects through a whitelist
  of event kinds and never constructs card faces; no stored event carries
  hidden cards today, so folded and burn cards cannot appear in a replay.
  The visibility function in #55 replaces the whitelist when it lands.
- **Logs never carry secrets.** `log_rpc` logs method, outcome and latency
  with the table ID as a truncated SHA-256 hash; tokens, codes and cards
  are never logged. `log_report` likewise hashes the session and reporter.
  `InviteCode`, envelopes, tags and URLs redact in `Debug`. There is no
  logging of request bodies anywhere in the service.
- **Timing:** invite lookup is by HMAC tag (no comparison timing); failed
  guesses are indistinguishable from inactive codes. Rate-limited attempts
  *are* distinguishable (`ERROR_REASON_RATE_LIMITED`) — accepted, since a
  lockout has to be signalled to the legitimate player who triggered it.
- **Error messages** carry the Connect code, an `ErrorInfo` reason and, for
  stale versions, the current version — all values the caller needs to
  retry. `ServiceError::Unavailable` embeds the store's message string,
  and `IndexConflict` names the index; neither carries secrets, but the
  store message is the one place backend detail can reach the wire.

Findings / unverified:

- **F-07 (open): the shuffle commitment is computed but not published.**
  `rules-core` computes a salted `SHA-256(tag ‖ salt ‖ canonical deck)`
  commitment (`crates/rules-core/src/commitment.rs`) and the salt's
  `Debug` is redacted, but `event_view` sends
  `shuffle_commitment: vec![]` on `HandStarted`, and the `DeckShuffled`
  record (order + salt) exists only as audit-storage intent. Until the
  commitment is published on the wire, clients cannot verify a deck after
  the fact. Tracked for the game-flow slice (#73).
- **F-08 (unverified): crash reporting.** No crash-reporting integration
  was found in the service or the app, so there is nothing to verify —
  but also nothing preventing a future integration from capturing request
  bodies or tokens. Any crash-reporting addition must scrub tokens, codes
  and cards before it lands; this review cannot pass what does not exist.
- **F-09 (note): `log_report` prints the reporter's free-text `detail`**
  to stdout. Detail is reporter-supplied and bounded (500 chars), but it
  is the one log line that carries user text; operators should treat the
  report log as user data, not as telemetry.

### Integrity — command replay and request-ID abuse; deck commitment; audit storage

Verified in `crates/service/src/service.rs`, `crates/store/src/contract.rs`:

- **Request IDs are UUIDs, scoped per table and principal.** Receipts are
  keyed by `(table, principal, request_id)`; a retry returns the original
  receipt, and the same request ID on another table or from another
  principal does not replay. `CreateSession` derives the session ID from
  `SHA-256("dekki:create-session:v1" ‖ creator ‖ request_id)`, so a create
  retry returns the same session instead of a duplicate.
- **The command digest covers the command only.** `command_digest`
  re-encodes the request with only the command `oneof` set, so a replay
  with a different expected version or session ID still matches the
  original receipt — the receipt, not the caller's version fields, decides.
  This is deliberate: the receipt is the idempotency record.
- **Commits are atomic.** Head, events and receipt land in one conditional
  write under the table's single writer (`dekki_store::execute`); a
  refused commit writes nothing.
- **Deck commitment** — see F-07 above. The commitment scheme itself
  (salted SHA-256 over length-prefixed canonical deck bytes) is sound;
  publication and audit use are not yet wired.
- **Audit storage access** (`infra/modules/app/main.tf`): the audit bucket
  has uniform bucket-level access, public-access prevention enforced and
  versioning on. The runtime identity holds only
  `roles/storage.objectCreator` — it can write audit records and cannot
  read them back. Reads are via the project Owner.

Findings:

- **F-10 (open, #97/#101): audit reads go through the project Owner.**
  There is no dedicated audit-reader role; the only way to read audit
  records is the broadest identity in the project. A dedicated reader is
  a later issue; do not widen anything else in the meantime.
- **F-11 (open, #44): no retention policy on the audit bucket.**
  Erasure behaviour is set by the data policy before beta; a retention
  lock would conflict with it, so the bucket deliberately has none today.
  The data policy must land before beta or audit records accumulate
  without an erasure story.

### Infrastructure — KMS, IAM, CI/CD supply chain

Verified in `infra/modules/app/main.tf`, `infra/bootstrap/main.tf`,
`infra/operator/main.tf`, `.github/workflows/*`:

- **KMS.** Three keys: `invite_hmac` (MAC — Cloud KMS forbids rotation
  schedules on MAC keys, so none is set; lookups resolve against the
  current and previous key versions), `invite_code_envelope` and
  `audit_envelope` (90-day rotation, `7776000s`). The runtime service
  account is the only holder: `signerVerifier` on the HMAC key,
  `cryptoKeyEncrypterDecrypter` on the two envelope keys.
- **IAM least privilege.** The runtime identity `dekki-runtime-<env>`
  holds resource-level grants only, except the three write-only telemetry
  roles (`logging.logWriter`, `monitoring.metricWriter`,
  `cloudtrace.agent`) at project level. The Firestore database grant is
  *not* in the app module — there is no database-level IAM policy — so it
  lives in the operator-only root with an IAM condition on the database
  resource name (#196). Secrets are delivered from Secret Manager, never
  in Git, plan output or Terraform state.
- **WIF, no long-lived keys.** GitHub Actions authenticate via Workload
  Identity Federation. The plan provider's attribute condition requires
  repository + `ref == refs/heads/main` + workflow `terraform-plan.yml`;
  the apply provider additionally requires the GitHub environment.
  `terraform-plan.yml` carries a negative test that attempts to
  impersonate the apply identity and must fail. No workflow uses a
  long-lived GCP key.
- **CI supply chain.** Every `uses:` in every workflow is pinned to a
  full commit SHA with a version comment (checkout, setup-java,
  flutter-action, setup-terraform, google-github-actions/auth,
  upload-artifact, android-emulator-runner, actions/cache). PR workflows
  run without cloud credentials on purpose; credentialed plans run only
  from `main` inside a protected environment, and plan artifacts are kept
  one day and never printed to the log. The `Dockerfile` builds from the
  pinned Rust toolchain in `rust-toolchain.toml`.
- **Dependency and secret scanning in CI** (`.github/workflows/security.yml`,
  added by this review): pinned `cargo-audit` 0.23.0, pinned `cargo-deny`
  0.22.2 (also in `rust.yml`), `gitleaks` 8.30.1, `osv-scanner` 2.7.1 over
  `app/pubspec.lock`, and `flutter pub outdated`. Results at review time:
  `cargo deny check` passes; `cargo audit` passes with the one accepted
  ignore below; OSV scan of the Flutter lockfile is clean; `flutter pub
  outdated` findings are in [Flutter dependencies](#flutter-dependencies).

Findings:

- **F-12 (open): no GitHub secret scanning / push protection verified.**
  No `gitleaks` config or secret-scanning workflow existed before this
  review; `security.yml` now scans each PR, but repository-level GitHub
  secret scanning and push protection are settings, not code, and were
  not verified here. Enable both in the repo settings; they are the
  backstop for a secret that reaches a branch. The first local
  `gitleaks git` run found 3 hits, all the same jwt.io debugger example
  token in #101's redaction-test fixtures (subject "1234567890", signed
  with the documented example secret) — a false positive, allowlisted by
  exact value in `.gitleaks.toml` with its justification. No real
  credential was found in history.
- **F-13 (accepted): `rsa` RUSTSEC-2023-0071 (Marvin timing, medium).**
  Dev-only: `rsa` generates a throwaway RS256 key in tests for
  `dekki-auth` and `dekki-service`; production verification uses
  `jsonwebtoken` + `ring`. Ignored in both `deny.toml` and
  `.cargo/audit.toml` with the reason recorded; the `bans.deny` entry
  keeps `rsa` out of every other crate's graph. Remove the ignores when
  the test key generation moves off `rsa` (#59, #94).
- **F-14 (open, no fix available): `chrono` 0.4.45 unmaintained
  (RUSTSEC-2026-0543).** Reached only transitively via `serde_with` from
  the `google-cloud-*` crates (KMS/Firestore clients, `gcp` feature); no
  direct `chrono` dependency exists and the advisory has no fixed upgrade.
  `cargo audit` reports it as an allowed warning. Watch for a `chrono`
  successor or for the `google-cloud-*` crates dropping the dependency;
  do not silence it by adding it to the ignore list without a decision.

### Local — pairing MITM and host key handling

Verified in `crates/auth/src/local.rs`, `docs/nearby-envelope.md`,
`api/dekki/nearby/v1/envelope.proto`:

- **Host identity is a long-lived ECDSA P-256 key; the fingerprint is the
  trust anchor.** The fingerprint is the lowercase hex SHA-256 of the raw
  public key, shown in the pairing QR and compared during pairing. The
  pairing layer must authenticate the host key against the expected
  fingerprint *before* the envelope accepts any credentials or table
  traffic; the fingerprint comes from the paired key, never from a
  peer-supplied envelope field. If pairing fails or the fingerprint
  changes, the connection closes and the player pairs again.
- **Reconnect credentials** are ES256 JWTs (`iss = dekki-host:<fp>`,
  `aud = dekki-local`, `sub` = local principal, `exp` from a TTL) and are
  verified against the pinned host key only.
- **Pairing threat model (#295).** The local code is shared with every
  player (it is in the QR payload), so it proves only that the client
  was shown the code — it must not let one player act as another. The
  pair endpoint therefore mints the subject itself (a fresh random
  128-bit value per pairing) and ignores any subject the client sends;
  the operator CLI, which holds the data directory, is the only path
  that takes a chosen subject. Wrong-code guessing is throttled per
  source IP (10 failures in a rolling hour locks that source for an
  hour), with a global ceiling of 100 failures in a rolling hour
  locking pairing for everyone for an hour, so one device on the LAN
  cannot lock pairing out for the rest. There is no revocation for a
  leaked 30-day credential short of rotating the host key (delete
  `host-key.der` and restart; every client must re-pair).
- **Envelope bounds** (spec): 64 KiB frames, 1 MiB reassembled payload
  limit, one incomplete logical message per direction, nonconsecutive
  chunks / changed correlation IDs / oversize declarations rejected, and
  the connection closes on malformed framing. Neither peer includes
  credentials or private game data in envelope diagnostics.

Findings:

- **F-15 (open, #103): pairing is specified, not implemented.** The
  pairing flow (QR with endpoint and fingerprint, short authentication
  string, pinned TLS in Dart) is issue #103 and has no implementation in
  the app or host crates yet; `LocalHostVerifier` /
  `LocalCredentialIssuer` exist only as a library. No MITM protection can
  be claimed until #103 lands and is reviewed against this section.
- **F-16 (open): no secure storage in the app.** `local.rs` says the
  client "keeps it [the reconnect credential] in secure storage", but the
  app has no `flutter_secure_storage` dependency — only
  `shared_preferences`, which is unencrypted on both platforms — and no
  token storage exists at all yet (the app currently calls only the
  public `GetRuleCatalog`). Before any credential is persisted, add
  platform secure storage (Keychain / EncryptedSharedPreferences) and
  record it here; do not store tokens in `shared_preferences`.
- **F-17 (unverified): host key storage and rotation.** Where the host's
  P-256 private key is stored on device, how it is protected, and what
  happens on key rotation (every paired client pins the old fingerprint)
  are not specified anywhere found. Specify them in #103.

### Clients — web CSP/XSS, mobile secure storage

Verified in `app/web/index.html`, `crates/service/src/http/mod.rs`,
`app/pubspec.yaml`:

- **CORS is narrow.** The service allows one explicitly configured browser
  origin, `POST` only, and only the `Authorization`, `Content-Type` and
  `Connect-Protocol-Version` headers. Body limits are 64 KiB for service
  routes and 1 KiB for the catalog route.
- **Flutter web renders through the canvas**, which bounds the classic
  DOM-XSS surface, and the app has no `dart:js` interop or `innerHtml`
  usage found — but that is defence by framework default, not a control.

Findings:

- **F-18 (open): no Content-Security-Policy anywhere.** `app/web/index.html`
  is the stock Flutter template with no CSP meta tag, and the service
  sets no security headers. Until the web app is hosted, there is no
  header to set — but the hosting step (#61) must ship a CSP (and
  `X-Content-Type-Options`, `Referrer-Policy`) with the site, and this
  document must record the policy. A CSP cannot be bolted on after
  launch without breaking the app if it loads anything unexpected, so
  decide it with the hosting work, not after.
- **F-19 (open): mobile secure storage — see F-16.** Same finding from
  the client side: no secure storage dependency, no token storage yet.
- **F-20 (note): Identity Platform is anonymous sign-in only for now**
  (`infra/modules/app/main.tf`). A guest can create, join and play with
  no account. That is the intended MVP posture, but it means account
  recovery, abuse attribution and banning all rest on the anonymous
  identity — record the decision when account linking lands (#66).

### Edge protection — Cloud Armor / API gateway in front of Cloud Run

Verified in `infra/modules/app/main.tf`:

- Cloud Run ingress is `INGRESS_TRAFFIC_ALL` with a public invoker
  binding (`table_public_invoker`): anyone on the internet can reach the
  service, and authentication is entirely at the application layer. There
  is **no Cloud Armor policy and no API gateway** in front of it.
- What the edge does today instead: TLS from Cloud Run, app-layer Bearer
  auth on every RPC, 64 KiB body limits, invite rate limits (when wired),
  and no unauthenticated data RPCs.

Recommendation (not a pass, not a launch blocker for the current
skeleton): **evaluate Cloud Armor before the first real deployment (#93)
or at the latest before beta**, for two things Cloud Run does not give
you — edge rate limiting / L3–L7 DDoS absorption keyed on more than the
invite buckets, and a WAF for the JSON/proto surface. An API gateway is
not recommended: the Connect unary API is already a narrow, versioned
surface with per-route auth, and a gateway would add a hop and a second
auth story without removing any threat. Revisit the gateway question only
if a second public surface (e.g. a webhooks or admin API) appears. Record
the Cloud Armor decision in this document when it is made.

## Authorization matrix

Roles: **Owner** (creator, also host until #60 lands), **Stranger**
(authenticated, not a member), **Unauthenticated** (no credential),
**Retired** (a member who left; history reads only). Enforced by
`crates/service/tests/authz_matrix.rs` over the real router, except the
Retired column: the owner cannot leave their own table (`leave` refuses
the owner), so the matrix cannot retire the owner. A second member can
join over HTTP now (`JoinSession`, #73) and leave to become retired,
but the matrix does not exercise that path yet. The Retired column is
asserted one layer down, by the service-layer unit test
`retired_member_keeps_history_access_but_not_live_access` in
`crates/service/src/history/mod.rs`, which joins and retires a guest
directly against the machine. The HTTP matrix pins the rule it can
reach instead: the owner's `LeaveSession` is refused with 403.

| RPC | Owner | Stranger | Unauthenticated | Retired* |
| --- | --- | --- | --- | --- |
| CreateSession | 200 | 200 (own session) | 401 | 200 (own session) |
| GetSession | 200 | 403 | 401 | 403 (live view needs an active member) |
| ApplyCommand | 200 | 403 | 401 | 403 |
| ReadEvents | 200 | 403 | 401 | 403 |
| ReportName | 200 | 403 | 401 | 403 |
| BlockMember / UnblockMember | 400 (no second member in the matrix; 200 in service tests) | 403 | 401 | 403 |
| ListHands | 200 | 403 | 401 | 200 |
| GetHand | 200 / 404 unknown hand | 403 | 401 | 200 / 404 unknown hand |
| ListChipEntries | 200 | 403 | 401 | 200 |
| ListMySessions | 200 (own tables) | 200 (empty: none of theirs) | 401 | 200 (history-only) |
| ResolveInvite / JoinSession | 200 resolve / 409 join (already a member) | 200 (live code) | 401 | 200 resolve / 200 join (fresh invite, new member ID) |
| GetRuleCatalog | 200 (public, no auth by design) | 200 | 200 | 200 |

\* Retired column: service-layer unit test, not the HTTP matrix (see
above).

Notes: `GetHand` returns 404 for an unknown hand *after* the membership
check, so a stranger still gets 403, never a hand-existence oracle.
`CreateSession` is intentionally open to any authenticated principal —
creating a session creates an empty table owned by the caller, not access
to anyone else's. The member-vs-host column is missing: a second member
can exist now (#73), but the matrix has not been re-extended yet (F-06).

## Dependency scanning

Run on 2026-11-30 at this review (see
`.github/workflows/security.yml` for the CI form):

- `cargo deny check` (0.22.2): **pass** — advisories, bans, licenses,
  sources all ok. `deny.toml` already existed; this review verified it
  and added the matching `cargo audit` ignore.
- `cargo audit` (0.23.0): **pass with one allowed warning** — the `rsa`
  ignore (F-13) is now in `.cargo/audit.toml`; the `chrono` unmaintained
  warning (F-14) is reported but does not fail the check.
- `osv-scanner` 2.7.1 over `app/pubspec.lock` (95 packages): **no issues
  found**.
- `flutter pub outdated`: see [Flutter dependencies](#flutter-dependencies).

## Flutter dependencies

`flutter pub outdated` on 2026-11-30 (Flutter 3.50.0):

| Package | Current | Resolvable | Notes |
| --- | --- | --- | --- |
| material_ui | 1.11.1 | 1.12.0 | Minor; NOT upgraded — 1.12.0 changes rendering (goldens fail at 45-73% diff); revisit separately |
| cupertino_icons | 1.0.9 | 2.0.0 | Major; needs a deliberate upgrade, not bundled here |
| protobuf | 3.1.0 | 6.1.0 | Major; generated Dart bindings are produced against protobuf 3.x — upgrading needs a bindings regeneration and compatibility check, not bundled here |
| vector_math, web, cross_file, material_color_utilities, qr, test_api | — | patch/minor | Transitive; picked up by `flutter pub upgrade` where the constraints allow |

Upgrades are recorded here rather than silently bundled: the two majors
change generated-code compatibility (protobuf) and the icon font
(cupertino_icons) and deserve their own change with a full
`flutter test` + build run.

## Findings index

| ID | Severity | Status | Summary |
| --- | --- | --- | --- |
| F-01 | High | Closed (#73) | Invite rate limits live — per-code and per-IP buckets with lockouts |
| F-02 | High | Closed (#73) | Client IP is the last `X-Forwarded-For` entry, appended by Cloud Run |
| F-03 | Low | Accepted risk | Shared-NAT IP lockout can collateral-block players |
| F-04 | Medium | Open (#55/#70) | History scoped to table, not hand |
| F-05 | Low | Resolved (#86) | `ListMySessions` is caller-scoped and verified against each head |
| F-06 | Medium | Open | Member-vs-host not yet in the matrix — a second member can join now (#73), re-extension still to do |
| F-07 | Medium | Open (#73) | Shuffle commitment computed but not published on the wire |
| F-08 | Medium | Unverified | Crash reporting: nothing wired; scrub rules must land with any integration |
| F-09 | Low | Note | `log_report` prints reporter free text |
| F-10 | Medium | Open (#97/#101) | Audit reads only via project Owner — no dedicated reader role |
| F-11 | Medium | Open (#44) | No audit-bucket retention policy; data policy must land before beta |
| F-12 | Medium | Open | GitHub secret scanning / push protection not verified — enable in repo settings; `gitleaks git` clean except the allowlisted jwt.io example token (`.gitleaks.toml`) |
| F-13 | Medium | Accepted | `rsa` RUSTSEC-2023-0071, dev-only, ignored in deny + audit configs |
| F-14 | Low | Open, no fix | `chrono` unmaintained (RUSTSEC-2026-0543), transitive only |
| F-15 | High | Open (#103) | Pairing specified, not implemented — no MITM claim yet |
| F-16 | High | Open | No secure storage in the app; never store tokens in `shared_preferences` |
| F-17 | Medium | Unverified | Host key storage / rotation unspecified |
| F-18 | Medium | Open (#61) | No CSP or security headers; decide with web hosting |
| F-19 | High | Open | Mobile secure storage — same as F-16 |
| F-20 | Low | Note | Anonymous sign-in only; abuse attribution rests on the anonymous identity |

Severity here means exposure if exploited, not likelihood: several Highs
are "not yet implemented", which is the correct state before launch, not a
vulnerability in shipped code.

## Remainder

Not done by this review, in order:

1. **Optional external review** (the `needs-human` flag on #122): an
   outside reviewer for this threat model and the code it cites.
2. **Staging penetration pass** (acceptance criterion): internal or
   external, once the service is deployed to staging (#93, #118); file
   findings and fix high/critical ones before launch.
3. **Cloud Armor decision** (see [Edge protection](#edge-protection)):
   evaluate before the first real deployment or before beta.
4. **JoinSession wiring** (F-01, F-02, #73): done — the endpoint is
   wired, the client IP is the last `X-Forwarded-For` entry, and the
   rate limits are covered by service and HTTP tests; re-verify live
   on staging (#118).
5. **Pairing implementation** (F-15, F-16, F-17, #103): QR/fingerprint/
   short-auth-string/pinned TLS, secure storage, host key handling.
6. **CSP with web hosting** (F-18, #61) and **deck-commitment publication**
   (F-07, #73).
7. **Dedicated audit reader + data policy** (F-10, F-11, #97/#101, #44)
   before beta.
8. **GitHub secret scanning / push protection** (F-12) in repo settings.
9. **Dependency majors** (protobuf 6.x, cupertino_icons 2.x) as their own
   change; **chrono** watch (F-14).
