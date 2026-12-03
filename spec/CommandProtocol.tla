-------------------------- MODULE CommandProtocol ---------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Clients, IDs, MaxPage
VARIABLES journal, head, receipt, pending, cursor, status, up

Keys == Clients \X IDs
Amounts == {1, 2}
Outcomes == {"ready", "waiting", "committed", "stale", "reused", "lost"}
Versions == 0..Cardinality(Keys)
NoRequest(c) == [key |-> <<c, 0>>, amount |-> 0, expected |-> 0]
Vars == <<journal, head, receipt, pending, cursor, status, up>>

Init ==
  /\ journal = <<>> /\ head = 0
  /\ receipt = [key \in Keys |-> 0]
  /\ pending = [c \in Clients |-> NoRequest(c)]
  /\ cursor = [c \in Clients |-> 0]
  /\ status = [c \in Clients |-> "ready"]
  /\ up = TRUE

Begin(c, id, amount) ==
  /\ pending[c].amount = 0
  /\ pending' = [pending EXCEPT ![c] =
                    [key |-> <<c, id>>, amount |-> amount, expected |-> cursor[c]]]
  /\ status' = [status EXCEPT ![c] = "waiting"]
  /\ UNCHANGED <<journal, head, receipt, cursor, up>>

Commit(req) ==
  /\ head' = head + 1
  /\ journal' = Append(journal, [req |-> req, version |-> head + 1])
  /\ receipt' = [receipt EXCEPT ![req.key] = head + 1]

Finish(c, outcome) ==
  /\ pending' = [pending EXCEPT ![c] = NoRequest(c)]
  /\ status' = [status EXCEPT ![c] = outcome]
  /\ UNCHANGED <<cursor, up>>

Handle(c, acknowledged) ==
  /\ up /\ pending[c].amount # 0
  /\ LET req == pending[c]
         prev == receipt[req.key]
         outcome == IF prev > 0
                    THEN IF journal[prev].req.amount = req.amount THEN "committed" ELSE "reused"
                    ELSE IF req.expected = head THEN "committed" ELSE "stale"
     IN /\ IF prev = 0 /\ outcome = "committed"
           THEN Commit(req)
           ELSE UNCHANGED <<journal, head, receipt>>
        /\ Finish(c, IF acknowledged THEN outcome ELSE "lost")

Read(c, pageSize) ==
  /\ up /\ cursor[c] < head
  /\ LET stop == cursor[c] + pageSize IN
       cursor' = [cursor EXCEPT ![c] = IF stop > head THEN head ELSE stop]
  /\ UNCHANGED <<journal, head, receipt, pending, status, up>>

Snapshot(c) ==
  /\ up /\ cursor[c] < head
  /\ cursor' = [cursor EXCEPT ![c] = head]
  /\ UNCHANGED <<journal, head, receipt, pending, status, up>>

Restart ==
  /\ up' = ~up
  /\ UNCHANGED <<journal, head, receipt, pending, cursor, status>>

Next ==
  \/ \E c \in Clients, id \in IDs, amount \in Amounts : Begin(c, id, amount)
  \/ \E c \in Clients, ack \in BOOLEAN : Handle(c, ack)
  \/ \E c \in Clients, size \in 1..MaxPage : Read(c, size)
  \/ \E c \in Clients : Snapshot(c)
  \/ Restart

Spec == Init /\ [][Next]_Vars

AtomicHistory ==
  /\ head = Len(journal) /\ head \in Versions
  /\ \A i \in DOMAIN journal :
       /\ journal[i].req.expected = i - 1
       /\ receipt[journal[i].req.key] = i
  /\ \A key \in Keys : receipt[key] = 0 \/
       (receipt[key] \in DOMAIN journal /\ journal[receipt[key]].req.key = key)

\* Every journal entry carries the head version after the commit that
\* produced it (#387): the version a later read reports for that entry,
\* not the head version at read time.
JournalVersions == \A i \in DOMAIN journal : journal[i].version = i

ClientCursors ==
  /\ cursor \in [Clients -> 0..head]
  /\ status \in [Clients -> Outcomes]

ProtocolStep ==
  /\ SubSeq(journal', 1, Len(journal)) = journal
  /\ \A c \in Clients : cursor'[c] >= cursor[c]
  /\ ~up => UNCHANGED <<journal, head, receipt>>
  /\ \A key \in Keys : receipt[key] > 0 => receipt'[key] = receipt[key]

Protocol == [][ProtocolStep]_Vars
=============================================================================
