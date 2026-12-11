------------------------------ MODULE Presence ------------------------------
\* Presence timeouts (#75): a member is shown Away after Threshold ticks
\* with no authenticated activity (60 seconds in the engine; owner decision
\* Dec 7, 2026). Away is not a membership change: it never retires,
\* seats or unseats anyone, and any authenticated activity clears it at
\* once. How Away drives lifecycle presence and leadership is composed
\* in spec/PresenceLeadership.tla (#87); this model covers only the
\* timing and the sweep recheck.
\*
\* A sweep runs in two steps, like a scheduled timer delivery: it first
\* snapshots the idle candidates, then delivers the marking later. The
\* delivery must recheck last-seen at delivery time (Recheck), because the
\* member may have acted between the snapshot and the delivery. The
\* PresenceNoRecheck alternative drops the recheck and breaks
\* AwayOnlyIfIdle: a member who just acted is shown Away.
EXTENDS Naturals, FiniteSets

CONSTANTS Members, Threshold, MaxTime, Recheck
VARIABLES now, lastSeen, away, candidates, sweeping

Vars == <<now, lastSeen, away, candidates, sweeping>>

Idle(m) == now - lastSeen[m] >= Threshold

Init ==
  /\ now = 0
  /\ lastSeen = [m \in Members |-> 0]
  /\ away = {}
  /\ candidates = {}
  /\ sweeping = FALSE

\* Time passes; last-seen does not move on its own.
Tick ==
  /\ now < MaxTime
  /\ now' = now + 1
  /\ UNCHANGED <<lastSeen, away, candidates, sweeping>>

\* Any authenticated activity refreshes last-seen and clears Away.
Activity(m) ==
  /\ lastSeen' = [lastSeen EXCEPT ![m] = now]
  /\ away' = away \ {m}
  /\ UNCHANGED <<now, candidates, sweeping>>

\* A sweep snapshots who looks idle right now.
BeginSweep ==
  /\ ~sweeping
  /\ candidates' = {m \in Members : Idle(m)}
  /\ sweeping' = TRUE
  /\ UNCHANGED <<now, lastSeen, away>>

\* The marking is delivered later. With the recheck, only members still
\* idle at delivery are marked; without it, the stale snapshot wins.
DeliverSweep ==
  /\ sweeping
  /\ away' = IF Recheck
               THEN {m \in candidates : Idle(m)}
               ELSE candidates
  /\ candidates' = {}
  /\ sweeping' = FALSE
  /\ UNCHANGED <<now, lastSeen>>

Next ==
  \/ Tick
  \/ \E m \in Members : Activity(m)
  \/ BeginSweep
  \/ DeliverSweep
  \/ /\ now = MaxTime
     /\ UNCHANGED Vars

Spec == Init /\ [][Next]_Vars

\* Nobody is shown Away while recently active.
AwayOnlyIfIdle == \A m \in away : Idle(m)

TypeOK ==
  /\ now \in 0..MaxTime
  /\ lastSeen \in [Members -> 0..MaxTime]
  /\ away \subseteq Members
  /\ candidates \subseteq Members
  /\ sweeping \in BOOLEAN
=============================================================================
