-------------------------- MODULE LocalAuthority ---------------------------
\* Local-host authority, outage freeze, crash-recovery receipt replay, and
\* transport-independent cursor monotonicity (LAN <-> Nearby).
\*
\* One designated Host is the sole authoritative writer for the table's
\* lifetime (AllowClientPromote = FALSE). While the host is unreachable,
\* durable state is frozen and no progress is promised. In-flight uncommitted
\* work is discarded on crash; a crash between durable commit and response
\* leaves the receipt in the durable log so the client's retry replays it
\* without duplicating the commit. Clients switching between LAN and Nearby
\* resume from their last applied cursor without skips or duplicates.
\*
\* spec/alternatives/LocalAuthoritySplitBrain.cfg sets AllowClientPromote = TRUE
\* and breaks SingleWriter when a client promotes itself during a host outage.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Host, Clients, IDs, AllowClientPromote, None
VARIABLES durable, receipt, writers, hostUp, inflight, pending, acked, cursor, applied, transport

Transports == {"lan", "nearby"}
Keys == Clients \X IDs
MaxSeq == Cardinality(Keys)
Vars == <<durable, receipt, writers, hostUp, inflight, pending, acked, cursor, applied, transport>>

Init ==
  /\ durable = <<>>
  /\ receipt = [k \in Keys |-> 0]
  /\ writers = {Host}
  /\ hostUp = TRUE
  /\ inflight = None
  /\ pending = [c \in Clients |-> None]
  /\ acked = [c \in Clients |-> 0]
  /\ cursor = [c \in Clients |-> 0]
  /\ applied = [c \in Clients |-> <<>>]
  /\ transport = [c \in Clients |-> "lan"]

\* Client drafts and sends a command with a request key.
SendCommand(c, id) ==
  /\ pending[c] = None
  /\ pending' = [pending EXCEPT ![c] = <<c, id>>]
  /\ UNCHANGED <<durable, receipt, writers, hostUp, inflight, acked, cursor, applied, transport>>

\* Host accepts a pending command into volatile memory before the durable transaction.
AcceptInflight(c) ==
  /\ hostUp /\ pending[c] # None /\ inflight = None
  /\ inflight' = pending[c]
  /\ UNCHANGED <<durable, receipt, writers, hostUp, pending, acked, cursor, applied, transport>>

\* Single durable transaction: commit new key + receipt, or replay existing receipt.
\* If respond = FALSE, the host crashes after commit and before delivering the response.
CommitAndRespond(c, respond) ==
  /\ hostUp /\ inflight = pending[c] /\ pending[c] # None
  /\ LET key == inflight
         prev == receipt[key]
         seq == IF prev > 0 THEN prev ELSE Len(durable) + 1
     IN /\ IF prev = 0
             THEN /\ durable' = Append(durable, key)
                  /\ receipt' = [receipt EXCEPT ![key] = seq]
             ELSE UNCHANGED <<durable, receipt>>
        /\ inflight' = None
        /\ IF respond
             THEN /\ pending' = [pending EXCEPT ![c] = None]
                  /\ acked' = [acked EXCEPT ![c] = seq]
                  /\ UNCHANGED hostUp
             ELSE /\ hostUp' = FALSE
                  /\ UNCHANGED <<pending, acked>>
  /\ UNCHANGED <<writers, cursor, applied, transport>>

\* Host becomes unreachable or crashes; uncommitted volatile state is discarded.
HostCrash ==
  /\ hostUp
  /\ hostUp' = FALSE
  /\ inflight' = None
  /\ UNCHANGED <<durable, receipt, writers, pending, acked, cursor, applied, transport>>

\* Host restarts and recovers strictly from its durable log and receipts.
HostRecover ==
  /\ ~hostUp
  /\ hostUp' = TRUE
  /\ inflight' = None
  /\ UNCHANGED <<durable, receipt, writers, pending, acked, cursor, applied, transport>>

\* Client moves between LAN and Nearby without resetting or duplicating its cursor.
SwitchTransport(c) ==
  /\ transport' = [transport EXCEPT ![c] = IF @ = "lan" THEN "nearby" ELSE "lan"]
  /\ UNCHANGED <<durable, receipt, writers, hostUp, inflight, pending, acked, cursor, applied>>

\* Connected client reads the next committed event at cursor[c] + 1.
ReadNext(c) ==
  /\ hostUp /\ cursor[c] < Len(durable)
  /\ cursor' = [cursor EXCEPT ![c] = @ + 1]
  /\ applied' = [applied EXCEPT ![c] = Append(@, durable[cursor[c] + 1])]
  /\ UNCHANGED <<durable, receipt, writers, hostUp, inflight, pending, acked, transport>>

\* Alternative design bug: a client promotes itself to writer during host outage.
ClientPromote(c) ==
  /\ AllowClientPromote /\ ~hostUp /\ c \notin writers
  /\ writers' = writers \cup {c}
  /\ UNCHANGED <<durable, receipt, hostUp, inflight, pending, acked, cursor, applied, transport>>

Next ==
  \/ \E c \in Clients, id \in IDs : SendCommand(c, id)
  \/ \E c \in Clients : AcceptInflight(c) \/ SwitchTransport(c) \/ ReadNext(c) \/ ClientPromote(c)
  \/ \E c \in Clients, respond \in BOOLEAN : CommitAndRespond(c, respond)
  \/ HostCrash
  \/ HostRecover

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ Len(durable) \in 0..MaxSeq
  /\ \A i \in DOMAIN durable : durable[i] \in Keys
  /\ receipt \in [Keys -> 0..MaxSeq]
  /\ writers \subseteq ({Host} \cup Clients)
  /\ hostUp \in BOOLEAN
  /\ inflight \in Keys \cup {None}
  /\ pending \in [Clients -> Keys \cup {None}]
  /\ acked \in [Clients -> 0..MaxSeq]
  /\ cursor \in [Clients -> 0..MaxSeq]
  /\ transport \in [Clients -> Transports]

\* Exactly one authoritative writer exists for the table's lifetime.
SingleWriter == writers = {Host}

\* Every client's observed cursor is bounded by durable committed state.
ClientViewBounded == \A c \in Clients : cursor[c] <= Len(durable) /\ acked[c] <= Len(durable)

\* Recovery never exposes a partial or uncommitted write.
NoPartialCommit == ~hostUp => inflight = None

\* Durable log and receipts stay 1-to-1 (retries never duplicate commits).
ReceiptMatchesDurable ==
  /\ \A i \in DOMAIN durable : receipt[durable[i]] = i
  /\ \A k \in Keys : receipt[k] = 0 \/ (receipt[k] \in DOMAIN durable /\ durable[receipt[k]] = k)

\* Applied client history is always the exact durable prefix up to cursor[c]
\* (reconnects and transport switches never skip or duplicate an event).
AppliedPrefixExact ==
  \A c \in Clients : applied[c] = SubSeq(durable, 1, cursor[c])

\* Play pauses while the host is unreachable, cursors are monotonic, and the
\* durable log is append-only.
LocalAuthorityStep ==
  /\ (~hostUp => durable' = durable /\ receipt' = receipt)
  /\ SubSeq(durable', 1, Len(durable)) = durable
  /\ \A c \in Clients : cursor'[c] >= cursor[c]
  /\ \A k \in Keys : receipt[k] > 0 => receipt'[k] = receipt[k]

LocalAuthorityProp == [][LocalAuthorityStep]_Vars
=============================================================================
