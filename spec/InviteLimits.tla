---------------------------- MODULE InviteLimits ----------------------------
\* Rolling failure limits for invite guesses (#60), extended from the
\* single-bucket model in #213 to the two buckets the design actually
\* enforces: one per code (shared by every guesser of that code) and one
\* per client IP (shared across all codes that IP guesses).
\*
\* A guess is drafted from the client's view (`Prepare`) and committed
\* against the live buckets (`Guess`). The commit charges both buckets
\* atomically, or neither: a counted failure appends to both sequences in
\* one step, and a refusal that fills a bucket starts that bucket's
\* one-hour lockout and records its alert in the same step. `AtomicAlert
\* = TRUE` is the built design: the alert flag is set by the same step
\* that starts the lockout, so an active lockout always has its alert
\* (`AlertsComplete`). The alternative `InviteLimitsLostAlert.cfg` splits
\* the alert into a later `RaiseAlert` step, which a crash can lose.
\*
\* Rotation (`Rotate`) retires the old code immediately: the code bucket is
\* the new code's -- a new HMAC tag means a new bucket -- while the IP
\* buckets survive, since one IP's guessing spans codes. A guess drafted
\* under the old epoch is refused as inactive after rotation and charges
\* nothing, so the new code's bucket holds only guesses against the new
\* code (`CodeFailuresCurrent`). A join drafted under the old epoch is
\* refused the same way, and a join during either lockout is refused.
\*
\* `CheckCount = TRUE` is the built design: the commit rechecks both
\* buckets live. The alternative `InviteLimitsStaleCount.cfg` trusts the
\* draft and breaks `CountBounded`. `CheckEpoch = TRUE` rechecks the epoch
\* at join; `InviteLimitsStaleRotation.cfg` breaks `JoinSafety`.
\* `CheckGuessEpoch = TRUE` refuses stale guesses without charging them;
\* `InviteLimitsStaleGuess.cfg` lets a stale guess count against the new
\* code and breaks `CodeFailuresCurrent`.
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Clients, MaxTime, Window, CodeLimit, IpLimit,
          CheckCount, CheckEpoch, CheckGuessEpoch, AtomicAlert
VARIABLES now, epoch, codeFailed, codeEpoch, codeLockedUntil, codeAlerted,
          ipFailed, ipLockedUntil, ipAlerted, pending, joined

Vars == <<now, epoch, codeFailed, codeEpoch, codeLockedUntil, codeAlerted,
          ipFailed, ipLockedUntil, ipAlerted, pending, joined>>
NoDraft == [kind |-> "none", epoch |-> 0, allowed |-> FALSE]

\* Failures still inside the rolling window. `codeEpoch` is the epoch of
\* the code every entry in the code bucket was guessed against, or 0 when
\* the bucket is empty: rotation clears the bucket, so in the built design
\* all its entries share the current epoch. Stale entries are invisible to
\* every count, so actions drop them (`CodeRecent` / `IpRecent`); without
\* the pruning the state space carries dead entries forever.
CodeWindowCount ==
  Cardinality({i \in DOMAIN codeFailed : now < codeFailed[i] + Window})
IpWindowCount(c) ==
  Cardinality({i \in DOMAIN ipFailed[c] : now < ipFailed[c][i] + Window})
CodeRecent(t) == SelectSeq(codeFailed, LAMBDA e : t < e + Window)
IpRecent(c, t) == SelectSeq(ipFailed[c], LAMBDA e : t < e + Window)
CanGuessCode == now >= codeLockedUntil /\ CodeWindowCount < CodeLimit
CanGuessIp(c) == now >= ipLockedUntil[c] /\ IpWindowCount(c) < IpLimit

Init ==
  /\ now = 0 /\ epoch = 1
  /\ codeFailed = <<>> /\ codeEpoch = 0
  /\ codeLockedUntil = 0 /\ codeAlerted = FALSE
  /\ ipFailed = [c \in Clients |-> <<>>]
  /\ ipLockedUntil = [c \in Clients |-> 0]
  /\ ipAlerted = [c \in Clients |-> FALSE]
  /\ pending = [c \in Clients |-> NoDraft]
  /\ joined = {}

Prepare(c, kind) ==
  /\ pending[c] = NoDraft /\ c \notin joined
  /\ pending' = [pending EXCEPT ![c] =
       [kind |-> kind, epoch |-> epoch,
        allowed |-> CanGuessCode /\ CanGuessIp(c)]]
  /\ UNCHANGED <<now, epoch, codeFailed, codeEpoch, codeLockedUntil,
                 codeAlerted, ipFailed, ipLockedUntil, ipAlerted, joined>>

\* The draft is for the current code, or the design ignores the epoch.
CurrentEpoch(c) == ~CheckGuessEpoch \/ pending[c].epoch = epoch

\* Both buckets admit the guess: live when CheckCount, the draft otherwise.
Allowed(c) ==
  IF CheckCount THEN CanGuessCode /\ CanGuessIp(c)
  ELSE pending[c].allowed

\* A bucket that just filled starts its one-hour lockout. The alert flag
\* is set by the same step when `AtomicAlert`, and left for a later
\* `RaiseAlert` step otherwise. A bucket that is already locked, or still
\* has room, is untouched.
LockCode ==
  IF now >= codeLockedUntil /\ CodeWindowCount >= CodeLimit
  THEN <<now + Window, AtomicAlert>>
  ELSE <<codeLockedUntil, codeAlerted>>

LockIp(c) ==
  IF now >= ipLockedUntil[c] /\ IpWindowCount(c) >= IpLimit
  THEN <<now + Window, AtomicAlert>>
  ELSE <<ipLockedUntil[c], ipAlerted[c]>>

\* The follow-up alert step, only needed when the lockout and its alert
\* are not one atomic step. With `AtomicAlert` it never fires: the flag
\* is already set whenever a lockout is active.
RaiseAlert(c, which) ==
  /\ IF which = "code"
       THEN /\ now < codeLockedUntil /\ ~codeAlerted
            /\ codeAlerted' = TRUE
            /\ UNCHANGED ipAlerted
       ELSE /\ now < ipLockedUntil[c] /\ ~ipAlerted[c]
            /\ ipAlerted' = [ipAlerted EXCEPT ![c] = TRUE]
            /\ UNCHANGED codeAlerted
  /\ UNCHANGED <<now, epoch, codeFailed, codeEpoch, codeLockedUntil,
                 ipFailed, ipLockedUntil, pending, joined>>

Guess(c) ==
  /\ pending[c].kind = "fail"
  /\ pending' = [pending EXCEPT ![c] = NoDraft]
  /\ IF ~CurrentEpoch(c)
       THEN \* Stale code: refused as inactive, nothing charged.
            /\ codeFailed' = CodeRecent(now)
            /\ ipFailed' = [ipFailed EXCEPT ![c] = IpRecent(c, now)]
            /\ UNCHANGED <<codeEpoch, codeLockedUntil, codeAlerted,
                           ipLockedUntil, ipAlerted>>
       ELSE IF Allowed(c)
            THEN \* One step charges both buckets, or neither.
                 /\ codeFailed' = Append(CodeRecent(now), now)
                 /\ codeEpoch' = pending[c].epoch
                 /\ ipFailed' = [ipFailed EXCEPT ![c] =
                                  Append(IpRecent(c, now), now)]
                 /\ UNCHANGED <<codeLockedUntil, codeAlerted,
                                ipLockedUntil, ipAlerted>>
            ELSE /\ codeFailed' = CodeRecent(now)
                 /\ ipFailed' = [ipFailed EXCEPT ![c] = IpRecent(c, now)]
                 /\ UNCHANGED codeEpoch
                 /\ LET lc == LockCode IN
                    /\ codeLockedUntil' = lc[1] /\ codeAlerted' = lc[2]
                 /\ LET li == LockIp(c) IN
                    /\ ipLockedUntil' = [ipLockedUntil EXCEPT ![c] = li[1]]
                    /\ ipAlerted' = [ipAlerted EXCEPT ![c] = li[2]]
  /\ UNCHANGED <<now, epoch, joined>>

Join(c) ==
  /\ pending[c].kind = "join"
  /\ pending' = [pending EXCEPT ![c] = NoDraft]
  /\ joined' = IF (~CheckEpoch \/ pending[c].epoch = epoch)
                  /\ now >= codeLockedUntil /\ now >= ipLockedUntil[c]
                  THEN joined \cup {c}
                  ELSE joined
  /\ UNCHANGED <<now, epoch, codeFailed, codeEpoch, codeLockedUntil,
                 codeAlerted, ipFailed, ipLockedUntil, ipAlerted>>

\* Rotation retires the old code at once: the new code starts with an
\* empty bucket and no lockout. IP buckets are unaffected.
Rotate ==
  /\ epoch = 1 /\ epoch' = 2
  /\ codeFailed' = <<>> /\ codeEpoch' = 0
  /\ codeLockedUntil' = 0 /\ codeAlerted' = FALSE
  /\ ipFailed' = [c \in Clients |-> IpRecent(c, now)]
  /\ UNCHANGED <<now, ipLockedUntil, ipAlerted,
                 pending, joined>>

Tick ==
  /\ now < MaxTime /\ now' = now + 1
  /\ codeFailed' = CodeRecent(now + 1)
  /\ ipFailed' = [c \in Clients |-> IpRecent(c, now + 1)]
  /\ codeAlerted' = IF now + 1 < codeLockedUntil THEN codeAlerted ELSE FALSE
  /\ ipAlerted' = [c \in Clients |->
                    IF now + 1 < ipLockedUntil[c] THEN ipAlerted[c] ELSE FALSE]
  /\ UNCHANGED <<epoch, codeEpoch, codeLockedUntil,
                 ipLockedUntil, pending, joined>>

Next ==
  \/ \E c \in Clients, kind \in {"fail", "join"} : Prepare(c, kind)
  \/ \E c \in Clients : Guess(c) \/ Join(c)
  \/ \E c \in Clients, which \in {"code", "ip"} : RaiseAlert(c, which)
  \/ Rotate \/ Tick
  \/ /\ now = MaxTime /\ epoch = 2 /\ joined = Clients
     /\ UNCHANGED Vars

Spec == Init /\ [][Next]_Vars

\* Neither rolling window ever exceeds its limit.
CountBounded ==
  /\ CodeWindowCount <= CodeLimit
  /\ \A c \in Clients : IpWindowCount(c) <= IpLimit

\* The code bucket holds only guesses against the current code.
CodeFailuresCurrent ==
  codeFailed = <<>> \/ codeEpoch = epoch

\* Every active lockout has its alert recorded.
AlertsComplete ==
  /\ now < codeLockedUntil => codeAlerted
  /\ \A c \in Clients :
       now < ipLockedUntil[c] => ipAlerted[c]

AdmissionsUseCurrentInvite ==
  \A c \in joined' \ joined : pending[c].epoch = epoch

JoinSafety == [][AdmissionsUseCurrentInvite]_Vars
=============================================================================
