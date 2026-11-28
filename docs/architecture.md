# Dekki architecture and implementation plan

Build a persistent, invite-only card table that plays multiple games over time. Use Cloud Run and Firestore for online tables, and run the same Rust game core on a local host for offline tables. A versioned public protobuf API lets Flutter and third-party clients use either deployment. Chips are integer play chips scoped to a table. A table stays under its original cloud or local authority for its lifetime.

## Table, game, and hand

| Entity | Lifetime and responsibilities |
| --- | --- |
| Table session | Stable opaque ID, owner, members, seats, optional active invite, table-scoped stacks, settings, and monotonic state version and event cursor. Outlives individual games and hands. |
| Invitation | Random, case-insensitive, eight-character Crockford Base32 code formatted as `ABCD-EFGH`. A share sheet sends an HTTPS link that opens the app or web join screen. The code can stay active for months and the host can rotate it. |
| Member | Stable table identity linked to a guest or account principal. Seat numbers are mutable, and a member on the rail may watch where permitted. Actions, history, and chips identify the member rather than the seat. |
| Game run | One selection of a game and immutable versioned rules. Keeps game scores, team setup, dealer rotation and variant options across its hands. Selecting a different game or resetting a run takes place between hands. |
| Hand | Pins the game run, rules version, seat and team assignments, and starting stacks. Owns cards, turns, contributions, results, and an audit segment. |
| Chip ledger | Append-only stack changes with member, session, optional hand, reason, amount and resulting balance. System posts contributions, refunds and awards. Host-controlled grants, corrections and removals are allowed between hands. |
| View and history | Role- and membership-scoped projections. Accounts list their joined tables, authorized hand replays and their own chip ledger. Local tables remain available on their authority device. |

The code is an admission credential. Joining creates membership and never confers host privileges or access to an existing member's seat. The eight Crockford Base32 characters carry 40 bits of entropy, so online guessing is the threat model and the rate limit is load-bearing: at most 10 failed guesses per code per rolling hour, and at most 50 failed guesses per client IP per rolling hour across all codes. Exceeding either limit locks the affected code (or IP) for one hour and raises an alert. Codes expire 90 days after creation unless rotated sooner, and rotation invalidates the old code immediately. Normalize the code, and reserve a unique HMAC index for each active code, keyed with a dedicated Cloud KMS key. Keep the recoverable code encrypted under a separate KMS key with envelope encryption for authorized sharing. Both keys rotate at least annually, and only the table-service identity may use them. Exclude codes and invite URLs from logs and analytics. Joiners during a hand observe and may take a seat for the next hand. Archived tables retain authorized history. Restoring a table re-enables play with a fresh invite.

## Portable backend

`rules-core` is a deterministic Rust library. A versioned game module supplies deck composition, initial deal, legal actions, reducer, scoring, and visibility rules. The application passes in randomness, current time, and authenticated authority. The reducer produces a new state and typed events or a domain error. Treat card faces as identifiers for these single-deck games and use separate internal IDs if a variant later adds duplicates. A private deck cursor manages draw order. Cards move between named zones such as stock, burn, private hand, board, trick, kitty, and discard.

```mermaid
flowchart LR
  UI["Flutter or third-party client"] --> API["Public protobuf over HTTPS"]
  API --> Cloud["Rust table service on Cloud Run"]
  API --> LAN["Rust local daemon with SQLite"]
  Cloud --> Core["Shared Rust rules and ledger core"]
  LAN --> Core
  Cloud --> DB["Regional Firestore"]
  Cloud --> Auth["Identity Platform"]
  Mobile["Native Nearby transport"] --> Host["Rust core embedded in host app"]
  Host --> Core
```

Ship a Linux container and a standalone daemon for desktop or home servers. The desktop and embedded adapters use SQLite transactions and a durable event log. Define service interfaces for transactional storage, identity verification, entropy, clock, and timer scheduling. Compile the core for native mobile interop through a narrow C ABI. Keep protobuf serialization, database adapters, and vendor SDKs at the boundary. Firestore and SQLite must pass the same command, cursor, and crash/retry contract tests.

| Game | First supported ruleset and model implications |
| --- | --- |
| Texas Hold’em | No-limit tournament-style hand mechanics with table stacks, blinds, four betting streets, burn and community cards, showdown, side pots, and fold wins. Model full and short raises, action reopening, all-in runout, uncalled returns, ties and odd chips. |
| Hearts | Four seats, pass rotation of left, right, across, hold, following suit, hearts-breaking and first-trick restrictions, point accumulation and shooting the moon. Pin the scoring variant. |
| Big Two | Four seats, 52 cards, opening card, passes, legal singles, pairs, triples and five-card combinations, round reset and finishing order. Pin suit ordering and combination precedence. |
| Euchre | Four seats in fixed opposite teams, 24 cards, kitty and upcard, two trump-selection rounds, dealer discard, left bower, going alone and team scoring. Pin dealer-stick behavior. |

Hold’em uses checked integer arithmetic with a published amount ceiling and a lower table maximum. `WagerTo` always means cumulative commitment on the current street. The server gives the exact call amount, legal raise range and all-in option. Stack funds move to hand escrow on commitment. Contribution levels determine main and side pots. Folded chips count toward their pot but folded players lose eligibility. Return uncalled excess, then settle each pot atomically, awarding odd chips in fixed clockwise order from the seat left of the button. Preserve stacks when switching to a score-only game and reuse them when poker resumes. Game scores have their own history.

## Commands, synchronization, and audit

Every successful mutation commits against one table revision. A transaction checks membership, seat/turn, role, expected version and authority epoch, then writes the head, events and deduplication receipt together. Check the request ID before the expected version so a retry after a lost response can recover the committed receipt. Scope the ID to the authenticated principal and operation or table, bind it to a canonical payload digest, and reject key reuse with different input. Authenticated authorization still gates returned views. After a documented receipt-retention window, require clients to reconcile expired requests and submit a new intent with a fresh ID. Create and join have separate principal-scoped receipts and unique table or membership constraints. Transaction retries reuse pre-generated IDs, time inputs and entropy. Do not send notifications or trigger other side effects inside retry callbacks.

A reconnect fetches a filtered snapshot then resumes reading after its cursor. Ordered events may be delivered more than once. Clients apply each cursor once. Hidden events project to redacted records or advance the cursor without a visible payload. A cursor older than the hot log gets a fresh authorized snapshot. A stale write returns a conflict so the client can fetch current legal actions. System timeout actions use stable IDs and the `expected_turn_token` in `ApplyCommandRequest` (0 when no turn-token check applies). Turn tokens are per-hand sequence numbers starting at 1, so a real turn token is never 0. Cloud Tasks can deliver deadlines once timers become a release requirement. Late and duplicate timer deliveries follow the same transaction rules.

Domain errors are returned as gRPC status codes; clients key on the code until a structured `ErrorInfo` detail is added during the private alpha. `INVALID_ARGUMENT` covers malformed commands, illegal card selections and wagers outside the legal range. `FAILED_PRECONDITION` covers actions that are not legal in the current phase or turn. `NOT_FOUND` covers unknown sessions, hands and members. `PERMISSION_DENIED` covers non-members and non-host actions. `ABORTED` covers version conflicts and transaction contention — the client refetches and retries with the same request ID. `ALREADY_EXISTS` covers request-ID reuse with a different payload. `UNAUTHENTICATED` covers missing or expired credentials.

Persist an internal `DeckShuffled` record with the exact ordered deck, `CardMoved` records with card, source, destination and order, and typed events for passes, plays, blind payments, wagers, chip changes, reveals and settlement. The shuffle is an unbiased Fisher–Yates shuffle driven by the OS CSPRNG. A per-hand salted commitment over canonical deck bytes is recorded before any deal. Keep the order and salt in restricted audit storage. The commitment can support a controlled later audit when the disclosure policy permits it. A local host is trusted with the complete deck. A commitment fixes one order but does not establish unbiased choice by that host.

Build participant replays using the same authorization and visibility function as live views. The default release exposes the viewer's own dealt cards, public plays, board and rule-authorized showdown cards. Folded cards, burns and undealt order remain restricted when a hand ends. Membership alone cannot reveal other private data. Preserve rule versions for deterministic replay. Compare replay output against snapshot state in CI. Keep private values out of structured logs, crash traces, exports and analytics. Document retention and erasure behavior for audit records, membership references and user projections before beta.

## Google Cloud

Use a single regional Firestore Standard database and colocated Cloud Run service to start. Configure Cloud Run for request-based billing and zero minimum instances. Serve unary snapshot, command and cursor-based event reads. Poll only while a table is visible, with tighter intervals while waiting for opponents, a slower lobby cadence, and jitter on retry. Prefer a compact table head read on an empty poll and enforce page bounds. At scale, first measure reads, request duration and latency. Add active-play streaming only if it improves cost or responsiveness for the observed workload. A stream must reconnect by cursor and work across instances. Cloud Run WebSockets count toward request duration and keep an instance active. [Cloud Run billing](https://docs.cloud.google.com/run/docs/configuring/billing-settings) · [Cloud Run WebSockets](https://docs.cloud.google.com/run/docs/triggering/websockets)

| Storage area | Contents and access |
| --- | --- |
| Tables and heads | Metadata, current authorization state, compact in-progress snapshot, state version and event cursor. One transactional head per table serializes moves while unrelated tables scale independently. |
| Per-table events and receipts | Ordered bounded event batches, internal audit payloads and deduplication receipts. Index the cursor used for reads. Exempt large payloads and fields unused in queries from indexing. |
| Hand and chip history | Per-hand summaries and events plus chip ledger entries keyed by table/member. Publish projections at hand settlement or advance them through a cursor-tracked idempotent worker when retention or volume justifies it. |
| Account table index | Per-user membership references, latest activity and recent resumable tables. Verify table membership on every read. |
| Invite index | Keyed by the normalized code HMAC and updated transactionally with the table invite. |

Route all Firestore operations through the backend service account. Isolate audit access with least-privilege operational roles and use application envelope encryption for the complete deck and salt where audit access must be operationally separate. Use bounded event pages and capped table-head size. Test transaction contention and p95 commit latency against real Firestore before rollout. Use random IDs for globally written documents where possible and keep the ordered query within a table. Apply TTL only to transient receipts and equivalent ephemeral data. Archive completed replay pages to Cloud Storage when retention volume warrants it, keeping a hand index in Firestore. [Firestore contention](https://docs.cloud.google.com/firestore/native/docs/transaction-data-contention) · [Firestore indexing guidance](https://docs.cloud.google.com/firestore/native/docs/best-practices)

Track dollars per 1,000 completed hands, cost per idle table-hour and active wait p95. For an example workload, 1,000 fifteen-minute hands with four foreground clients polling every two seconds create about 1.8 million polls before backoff. Thirty commands per hand, with a head, receipt and event-batch write each, add roughly 90,000 writes before projections. Estimate billed Firestore reads including empty polls, document writes, Cloud Run request CPU and memory, egress and identity MAUs using regional rates. Tune lobby and foreground intervals against the latency budget. Use capped Cloud Run instance counts, dashboards and billing budgets. [Firestore pricing](https://cloud.google.com/firestore/pricing) · [Cloud Run pricing](https://cloud.google.com/run/pricing) · [Identity Platform pricing](https://cloud.google.com/identity-platform/pricing)

Identity Platform issues anonymous and signed-in credentials. A guest can create, join and play. Link a new credential to the guest principal so account upgrade preserves membership. When the credential belongs to an existing account, prove control of both identities in a dedicated linking flow. Transfer the guest's memberships idempotently, hold conflicting pairs for explicit resolution, and keep established member and ledger IDs. Third-party clients get documented issuer/audience details and an onboarding path. Use app links for entry and prove Android, iOS and web sign-in and resume in the first transport spike. [Firebase account linking](https://firebase.google.com/docs/auth/web/account-linking)

## Local Wi-Fi and nearby devices

A device-hosted table has one authoritative host and persists there in SQLite. Start with native clients on the same Wi-Fi network or host hotspot. Advertise through mDNS/DNS-SD and provide a QR fallback carrying the endpoint and host public-key fingerprint. The UI displays a local code for matching discovered hosts. Pair using the authenticated fingerprint from the QR or a verified short authentication string from the key exchange. The local code by itself does not authenticate the host or resolve its address across the internet. State stays encrypted in transit. Retain the local principal and reconnect credential in secure device storage.

Prototype Android/iOS Nearby Connections next. It uses Bluetooth and Wi-Fi beneath a transport API. Carry the same protobuf requests, responses and cursor semantics in a versioned framed envelope. Use Flutter platform channels for discovery, permissions, verification and transport. Test mixed platforms on physical devices, including access point client isolation, hotspot discovery, permission denial and foreground/background transitions. Offer web clients cloud play by default. Local web support depends on a browser-trusted origin and secure endpoint setup. [Nearby Connections](https://developers.google.com/nearby/connections/overview) · [iOS setup](https://developers.google.com/nearby/connections/swift/get-started) · [Flutter platform channels](https://docs.flutter.dev/platform-integration/platform-channels)

When a local host disconnects, freeze the table and retain committed history. Reconnecting to the same host restores from the durable log. Phase one has no automatic host election. An optional later signed import can attach local history to a cloud account with provenance, and stay distinct from authoritative cloud results and chip balances. Live migration, if introduced, requires a modeled fence and a single-writer transfer protocol before release.

## Public protobuf contract

The [v1 draft](../api/dekki/card/v1/card_table.proto) defines discovery of rules, session setup, authorized views, typed player and host commands, cursor reads, and paginated history. Pagination is bounded: `page_size` defaults to 50 and clamps at 100, and `ReadEvents` `limit` defaults to 100 and clamps at 500. Extend it during the private alpha with additional game-specific phase prompts, more precise private move events, structured domain errors and guest-account migration. Use integral chip fields and document ProtoJSON 64-bit number encoding. Specify invite errors, request-ID retention, member and owner permissions, cursor reset, compatibility policy, and per-version game rules.

Implement protobuf over a documented browser-compatible unary HTTP mapping, with binary and ProtoJSON support and an interoperability test across Dart and TypeScript. Native clients may share the same HTTP mapping. Local adapters can expose it as HTTPS or carry the same request and response messages in the Nearby envelope. Publish the `dekki.card.v1` module in a public Buf Schema Registry and tagged public repository on release. Include an explicit schema license, working join and play examples, Dart and TypeScript starter clients, changelog, authentication guide and sandbox endpoint. Add `buf lint` and breaking checks against the last release. Reserve deleted field tags and enum values. [Buf Schema Registry](https://buf.build/docs/ecosystem/) · [Buf compatibility checks](https://buf.build/docs/breaking/usage/)

## Verification strategy

Use TLA+ and TLC for the system state machines and adversarial interleavings. Start from the seven bounded models in [spec](../spec). Table behaviour is split across four of them, each using two seats and abstract rules where applicable: TableLifecycle checks membership, invitation rotation, guest linkage, archive/restore, game selection and host availability, with the event log abstracted to its length; ChipLedger checks chip conservation and wager receipts across repeated hands; CardHandling checks deck order, card conservation, hand-pinning of the game and private projection with a tiny deck; and a slim CardTable model keeps one hand's draw-and-bet interaction as the integration check for the cross-cutting lifecycle property (a settled draw-and-bet hand needs a seventh op; Settle itself never reads the deck, so that combination adds no coverage). The protocol model checks atomic command receipts, stable retries, version races, restart persistence and monotonic cursors. The game flow model checks phase ordering and eventual hand completion under weak fairness using abstract turn steps. The pot model enumerates contribution, fold, rank and dealer-button combinations for three seats. It checks layer and total balance conservation, payout eligibility and tied shares.

| Model to extend | Release properties |
| --- | --- |
| Sessions, identity and invites | Stale codes fail, unauthorized joins and role changes have no effect, account linkage preserves membership and resolves conflicts without duplicating balances, retired members follow the history policy. |
| Command and store protocol | Any duplicate payload has one effect, competing commands cannot both commit from one version, lost responses replay, recovery never exposes partial commits, and pages and snapshots resume without gaps. |
| Shuffle, visibility and audit | Valid permutation, ordered draws, unique card ownership across zones, replay equivalence, and two-trace noninterference for unauthorized cards modulo allowed observations. Model the CSPRNG as a trusted entropy source. |
| Four rules modules | Correct turn and phase progression, enabled actions and completion under stated fairness. Add per-game legality, scoring and tie edge cases with small exhaustive models and concrete rule vectors. |
| Chips and betting | Conservation, no negatives or overflow, side-pot eligibility, exact tie/odd-chip settlement, refunds, fold wins and no double settlement. |
| Local, cloud and recovery | One authoritative writer, paused local play during host outage, reconnect to committed state and no progress guarantees without a reachable authority. Model optional authority transfer before enabling it. |

Use **Rust + Verus** for the pure executable functions where proof obligations are concrete. Start with checked stack updates, card movement conservation, pot decomposition and payout arithmetic. Keep verified modules free of I/O and external dependencies. Use ordinary Rust for transport and persistence, and validate these adapters against the state model with transaction fault injection and trace replay. Lean 4 is an alternative executable reference if the proof team already uses it. Differential test Lean and Rust if taking that route and treat the two implementations as separate until a refinement argument connects them. The compiler checks types and memory safety. Verus checks specified functional properties in the verified subset. [Verus guide](https://verus-lang.github.io/verus/guide/overview.html) · [Lean 4 theorem proving](https://lean-lang.org/theorem_proving_in_lean4/)

GitHub Actions runs every checked-in TLC configuration and publishes run time and explored state counts. See [verification on GitHub](development.md#verification-on-github).

## Implementation order and release gates

| Phase | Deliverable and exit condition |
| --- | --- |
| 0. Contract and spikes | Pin game variants and chip policy, make a Rust/Verus proof prototype, exercise app links and Firebase guest upgrade, and prove Flutter can call a Rust-hosted protobuf RPC. Run a small Android/iOS LAN and Nearby experiment early to uncover platform constraints. |
| 1. Portable vertical slice | Implement commands, invite lifecycle, transactional SQLite, card zones, replay and filtered snapshots. Ship a CLI test client and a thin Flutter create/join/table screen. Two devices can create, join, deal a scripted mini-hand, disconnect, resume and replay it. |
| 2. First complete game | Deliver Hearts against the deterministic core. Add per-game TLC checks, replay fixtures and a mixed-device full game run. |
| 3. Cloud private alpha | Deploy Cloud Run, regional Firestore and Identity Platform. Complete account and history flows. Verify competing writes, lost responses, expiry, cost and authorization. Two signed-in clients can recover a table after service restart. |
| 4. Chips and Hold’em | Ship default stacks and auditable adjustments, then betting rounds, showdown, refunds and side pots. Require TLC and Verus checks plus realistic hand traces before opening poker play. |
| 5. More games and public API | Add Big Two, then Euchre. Verify switching among all four on the same table. Run compatibility and third-party client tests and publish the tagged protobuf module, docs and sandbox. |
| 6. Native local release | Ship LAN and SQLite host recovery first. Add Nearby when discovery, pairing and reconnect pass the Android/iOS device matrix. Add optional history import in a separate milestone. |

See [user flows and screen design](user-flows.md) for the player and host experience.
