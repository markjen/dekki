----------------------------- MODULE StoreIndexes -----------------------------
\* Secondary indexes committed atomically with a table's head (#175).
\*
\* Each table has its own head, so head CAS orders commits within a table but
\* not across tables. The invite index (code HMAC -> table) and the rate-limit
\* counter are shared across tables, so uniqueness and the counter limit must
\* be checked inside the same atomic step as the head CAS, against the live
\* index -- not against what the drafting writer saw when it read the head.
\*
\* Invite codes are indexed under the HMAC key version current when they were
\* reserved. During key rotation an entry may sit under either version, so
\* uniqueness spans both versions, and `Reindex` moves an entry to the current
\* version in one commit.
\*
\* CheckAtCommit = TRUE is the built design. The alternative
\* spec/alternatives/StoreIndexesStaleCheck.cfg checks only the draft's
\* observation and breaks UniqueCode and CounterBounded.
EXTENDS Integers, FiniteSets

CONSTANTS Tables, Codes, Limit, MaxVersion, CheckAtCommit, None

KeyVersions == {1, 2}
Kinds == {"reserve", "release", "reindex", "guess"}

VARIABLES
  head,     \* head[t]: the table's committed version
  index,    \* set of [code, kv, table, ver]: active invite reservations
  count,    \* failed guesses in the current rate-limit window
  kv,       \* the current HMAC key version
  pending   \* pending[t]: a drafted commit not yet applied, or None

Vars == <<head, index, count, kv, pending>>

Holder(c) == {e.table : e \in {x \in index : x.code = c}}
FreeFor(c, t) == Holder(c) \subseteq {t}
HeldBy(c, t) == \E e \in index : e.code = c /\ e.table = t

Init ==
  /\ head = [t \in Tables |-> 0]
  /\ index = {}
  /\ count = 0
  /\ kv = 1
  /\ pending = [t \in Tables |-> None]

\* A writer reads its table's head and the shared index, and drafts one
\* commit. `free` and `room` record what the draft observed.
Draft(t, kind, c) ==
  /\ pending[t] = None
  /\ head[t] < MaxVersion
  /\ pending' = [pending EXCEPT ![t] =
       [kind |-> kind, code |-> c, read |-> head[t],
        free |-> FreeFor(c, t), room |-> count < Limit]]
  /\ UNCHANGED <<head, index, count, kv>>

\* The index preconditions, evaluated live (built design) or from the draft.
Allowed(t, p) ==
  CASE p.kind = "reserve" -> IF CheckAtCommit THEN FreeFor(p.code, t) ELSE p.free
    [] p.kind = "guess"   -> IF CheckAtCommit THEN count < Limit ELSE p.room
    [] OTHER              -> TRUE

\* The new index after applying p for table t at version v.
Apply(t, p, v) ==
  CASE p.kind = "reserve" ->
         {e \in index : ~(e.code = p.code /\ e.table = t)}
           \cup {[code |-> p.code, kv |-> kv, table |-> t, ver |-> v]}
    [] p.kind = "release" ->
         {e \in index : ~(e.code = p.code /\ e.table = t)}
    [] p.kind = "reindex" ->
         {e \in index : ~(e.code = p.code /\ e.table = t)}
           \cup (IF HeldBy(p.code, t)
                   THEN {[code |-> p.code, kv |-> kv, table |-> t, ver |-> v]}
                   ELSE {})
    [] OTHER -> index

\* One atomic step: the head CAS and every index operation land together, or
\* nothing does. A stale read version or a failed index check refuses all of it.
Commit(t) ==
  LET p == pending[t] IN
  /\ p # None
  /\ IF head[t] = p.read /\ Allowed(t, p)
       THEN LET v == head[t] + 1 IN
            /\ head' = [head EXCEPT ![t] = v]
            /\ index' = Apply(t, p, v)
            /\ count' = IF p.kind = "guess" THEN count + 1 ELSE count
       ELSE UNCHANGED <<head, index, count>>
  /\ pending' = [pending EXCEPT ![t] = None]
  /\ UNCHANGED kv

\* The HMAC key rotates once; old entries stay valid until reindexed.
Rotate ==
  /\ kv = 1
  /\ kv' = 2
  /\ UNCHANGED <<head, index, count, pending>>

\* The rolling window moves on: the counter starts over.
WindowReset ==
  /\ count > 0
  /\ count' = 0
  /\ UNCHANGED <<head, index, kv, pending>>

Next ==
  \/ \E t \in Tables, k \in Kinds, c \in Codes : Draft(t, k, c)
  \/ \E t \in Tables : Commit(t)
  \/ Rotate
  \/ WindowReset

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ head \in [Tables -> 0..MaxVersion]
  /\ \A e \in index :
       e.code \in Codes /\ e.kv \in KeyVersions /\ e.table \in Tables
       /\ e.ver \in 1..MaxVersion
  /\ count \in 0..(Limit + 1)
  /\ kv \in KeyVersions

\* At most one table holds an invite code, across both HMAC key versions.
UniqueCode == \A c \in Codes : Cardinality(Holder(c)) <= 1

\* Concurrent failed guesses never push the window past the limit.
CounterBounded == count <= Limit

\* Every index entry was written by a committed head version of its table:
\* an index operation never lands without its head commit.
IndexAtomic == \A e \in index : e.ver <= head[e.table]

\* A table's reservation sits under one key version at a time.
OneEntryPerTable ==
  \A c \in Codes, t \in Tables :
    Cardinality({e \in index : e.code = c /\ e.table = t}) <= 1
=============================================================================
