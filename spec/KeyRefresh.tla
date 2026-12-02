---- MODULE KeyRefresh ----
(*
  In-process JWKS refresh for the Identity Platform and Cloud Tasks
  verifiers (#291).

  Google rotates both key sets every few days. The server keeps the
  cached keys in memory, shared by every concurrent verify, and two
  refresh actors: a background loop that refetches when the set is
  past its `max-age`, and a forced refresh triggered by a verify that
  fails with `UnknownKey`. The design rules the model checks:

  * Verify is one atomic step on the cached keys. It never waits for
    a fetch and never does I/O itself; a fetch in flight does not
    block it.
  * A refresh swaps the keys atomically: a successful fetch replaces
    the whole set at once; a failed fetch keeps the last good keys.
  * A forced refresh is spaced: at most one per `Spacing` ticks, so
    a flood of tokens with made-up `kid`s cannot turn into a flood
    of key fetches.
  * Readiness is exactly "keys have ever loaded": the server is
    unready only before the first successful fetch, never merely
    because the set is stale or a refresh failed.

  The model abstracts time as a bounded clock, the two key sets as
  the kids {k1, k2}, and the network as a nondeterministic
  fetch outcome. `KeepLastGood = FALSE` is the design that clears
  the cache on a failed fetch; `EnforceForcedSpacing = FALSE` is
  the design that force-refreshes on every unknown `kid`. Both are
  kept as alternatives in spec/alternatives/.

  Action -> code mapping (crates/service/src/jwks_refresh.rs,
  crates/auth/src/identity_platform.rs):
    Verify            -> IdentityPlatformVerifier::verify /
                         TaskOidcVerifier::verify (read lock, clone
                         the key, decode; never touches the network)
    BackgroundRefresh -> JwksRefresher::run loop (refresh when stale)
    ForceRefresh      -> JwksRefresher::refresh_now, via
                         KeyCache::allow_forced_refresh, on UnknownKey
    FinishFetch       -> KeyCache::replace (swap on success, keep
                         last good keys on failure)
    Rotate            -> Google publishing a new kid
    Ready             -> Service::ready via Verifier::keys_ready
*)

EXTENDS Naturals, FiniteSets

CONSTANTS
    MaxClock,          \* bound on the clock (keeps the state space finite)
    MaxAge,            \* max-age of a fetched key set, in ticks
    Spacing,           \* minimum ticks between forced refreshes
    KeepLastGood,      \* TRUE: a failed fetch keeps the cached keys
    EnforceForcedSpacing \* TRUE: forced refreshes respect Spacing

VARIABLES
    clock,        \* current tick
    world,        \* kids Google currently publishes
    keys,         \* cached kids
    everLoaded,   \* a fetch has succeeded at least once
    expiresAt,    \* tick the cached set goes stale
    fetching,     \* a fetch is in flight
    lastForced,   \* tick of the last forced refresh
    hasForced,    \* a forced refresh has happened at least once
    forcedCount,  \* number of forced refreshes started
    lastFetchWorld, \* world snapshot installed by the last good fetch
    rotated       \* Google has published the new kid

Vars == <<clock, world, keys, everLoaded, expiresAt, fetching,
          lastForced, hasForced, forcedCount, lastFetchWorld, rotated>>

Kids == {"k1", "k2"}

Init ==
    /\ clock = 0
    /\ world = {"k1"}
    /\ keys = {}
    /\ everLoaded = FALSE
    /\ expiresAt = 0
    /\ fetching = FALSE
    /\ lastForced = 0
    /\ hasForced = FALSE
    /\ forcedCount = 0
    /\ lastFetchWorld = {}
    /\ rotated = FALSE

\* The server is ready exactly when keys have ever loaded.
Ready == everLoaded

\* A forced refresh may start now: none in flight, and the spacing
\* rule (when enforced) allows it.
ForcedAllowed ==
    /\ ~fetching
    /\ \/ ~EnforceForcedSpacing
       \/ ~hasForced
       \/ clock >= lastForced + Spacing

Tick ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ UNCHANGED <<world, keys, everLoaded, expiresAt, fetching,
                    lastForced, hasForced, forcedCount, lastFetchWorld,
                    rotated>>

\* Google publishes the new kid (once in the model: the old kid may
\* stay published alongside it, or be gone).
Rotate ==
    /\ ~rotated
    /\ world' \in {{"k2"}, {"k1", "k2"}}
    /\ rotated' = TRUE
    /\ UNCHANGED <<clock, keys, everLoaded, expiresAt, fetching,
                    lastForced, hasForced, forcedCount, lastFetchWorld>>

\* A verify for `kid`: one atomic step on the cached keys. On success
\* nothing changes. On UnknownKey it may start a forced refresh, but
\* it never waits for a fetch in flight.
Verify(kid) ==
    /\ IF kid \in keys THEN
           UNCHANGED Vars
       ELSE IF ForcedAllowed THEN
           /\ fetching' = TRUE
           /\ lastForced' = clock
           /\ hasForced' = TRUE
           /\ forcedCount' = forcedCount + 1
           /\ UNCHANGED <<clock, world, keys, everLoaded, expiresAt,
                           lastFetchWorld, rotated>>
       ELSE
           UNCHANGED Vars

\* The background loop starts a fetch when the set is stale.
BackgroundRefresh ==
    /\ ~fetching
    /\ clock >= expiresAt
    /\ fetching' = TRUE
    /\ UNCHANGED <<clock, world, keys, everLoaded, expiresAt,
                    lastForced, hasForced, forcedCount, lastFetchWorld,
                    rotated>>

\* A fetch in flight finishes. Success swaps the whole set atomically
\* and records the world it installed; failure keeps the last good
\* keys (unless the KeepLastGood design is switched off).
FinishFetch(ok) ==
    /\ fetching
    /\ fetching' = FALSE
    /\ IF ok THEN
           /\ keys' = world
           /\ lastFetchWorld' = world
           /\ expiresAt' = clock + MaxAge
           /\ everLoaded' = TRUE
           /\ UNCHANGED <<clock, world, lastForced, hasForced,
                           forcedCount, rotated>>
       ELSE IF KeepLastGood THEN
           UNCHANGED <<clock, world, keys, everLoaded, expiresAt,
                       lastForced, hasForced, forcedCount,
                       lastFetchWorld, rotated>>
       ELSE
           /\ keys' = {}
           /\ UNCHANGED <<clock, world, everLoaded, expiresAt,
                           lastForced, hasForced, forcedCount,
                           lastFetchWorld, rotated>>

Next ==
    \/ Tick
    \/ Rotate
    \/ \E kid \in Kids \cup {"unknown"} : Verify(kid)
    \/ BackgroundRefresh
    \/ \E ok \in BOOLEAN : FinishFetch(ok)

Spec == Init /\ [][Next]_Vars

\* ---- Invariants ----

TypeOK ==
    /\ clock \in 0..MaxClock
    /\ world \subseteq Kids /\ world # {}
    /\ keys \subseteq Kids
    /\ everLoaded \in BOOLEAN
    /\ expiresAt \in 0..(MaxClock + MaxAge)
    /\ fetching \in BOOLEAN
    /\ lastForced \in 0..MaxClock
    /\ hasForced \in BOOLEAN
    /\ forcedCount \in 0..(MaxClock + 1)
    /\ lastFetchWorld \subseteq Kids
    /\ rotated \in BOOLEAN

\* A failed refresh never leaves a loaded server with no keys: the
\* last good set stays cached, so previously valid tokens keep
\* verifying.
KeysNeverEmpty == everLoaded => keys # {}

\* The last successful fetch installed exactly the world it saw, and
\* nothing since has evicted those keys: a later fetch can only
\* replace them with a newer world, never drop them.
FetchedKeysKept == lastFetchWorld \subseteq keys

\* Forced refreshes are spaced: with the first one free, n forced
\* refreshes need at least (n-1) * Spacing ticks.
ForcedFetchesSpaced == forcedCount <= (clock \div Spacing) + 1

\* Readiness never claims a server with no keys, and never withholds
\* readiness from a server whose keys are merely stale.
ReadinessAccurate == Ready => keys # {}

====
