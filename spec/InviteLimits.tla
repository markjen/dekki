---------------------------- MODULE InviteLimits ----------------------------
EXTENDS Naturals, FiniteSets, Sequences

CONSTANT Clients, MaxTime, Window, Limit, CheckCount, CheckEpoch
VARIABLES now, epoch, failed, lockedUntil, pending, joined

Vars == <<now, epoch, failed, lockedUntil, pending, joined>>
NoDraft == [kind |-> "none", epoch |-> 0, allowed |-> FALSE]
WindowCount == Cardinality({i \in DOMAIN failed : now < failed[i] + Window})
CanGuess == now >= lockedUntil /\ WindowCount < Limit

Init ==
  /\ now = 0 /\ epoch = 1 /\ failed = <<>> /\ lockedUntil = 0
  /\ pending = [c \in Clients |-> NoDraft]
  /\ joined = {}

Prepare(c, kind) ==
  /\ pending[c] = NoDraft /\ c \notin joined
  /\ pending' = [pending EXCEPT ![c] =
       [kind |-> kind, epoch |-> epoch, allowed |-> CanGuess]]
  /\ UNCHANGED <<now, epoch, failed, lockedUntil, joined>>

Guess(c) ==
  /\ pending[c].kind = "fail"
  /\ pending' = [pending EXCEPT ![c] = NoDraft]
  /\ IF IF CheckCount THEN CanGuess ELSE pending[c].allowed
        THEN /\ failed' = Append(failed, now)
             /\ UNCHANGED lockedUntil
        ELSE /\ UNCHANGED failed
             /\ lockedUntil' = IF now >= lockedUntil /\ WindowCount >= Limit
                                  THEN now + Window
                                  ELSE lockedUntil
  /\ UNCHANGED <<now, epoch, joined>>

Join(c) ==
  /\ pending[c].kind = "join"
  /\ pending' = [pending EXCEPT ![c] = NoDraft]
  /\ joined' = IF (~CheckEpoch \/ pending[c].epoch = epoch) /\ now >= lockedUntil
                  THEN joined \cup {c}
                  ELSE joined
  /\ UNCHANGED <<now, epoch, failed, lockedUntil>>

Rotate ==
  /\ epoch = 1 /\ epoch' = 2
  /\ UNCHANGED <<now, failed, lockedUntil, pending, joined>>

Tick ==
  /\ now < MaxTime /\ now' = now + 1
  /\ UNCHANGED <<epoch, failed, lockedUntil, pending, joined>>

Next ==
  \/ \E c \in Clients, kind \in {"fail", "join"} : Prepare(c, kind)
  \/ \E c \in Clients : Guess(c) \/ Join(c)
  \/ Rotate \/ Tick
  \/ /\ now = MaxTime /\ epoch = 2 /\ joined = Clients
     /\ UNCHANGED Vars

Spec == Init /\ [][Next]_Vars

CountBounded == WindowCount <= Limit

AdmissionsUseCurrentInvite ==
  \A c \in joined' \ joined : pending[c].epoch = epoch

JoinSafety == [][AdmissionsUseCurrentInvite]_Vars
=============================================================================
