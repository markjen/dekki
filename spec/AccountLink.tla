----------------------------- MODULE AccountLink -----------------------------
EXTENDS Naturals, FiniteSets

\* Principal identity is `(issuer, subject)` (#292): the sign-in provider
\* is not part of a principal, so a guest and an account with the same
\* Identity Platform UID are one principal. This model covers the
\* distinct-UID case only: `Guest` and `Account` here are two different
\* principals (two UIDs), the "existing account" path of #66. An in-place
\* upgrade (Firebase `linkWithCredential`) keeps the UID, so it is the
\* same principal and needs no link: membership and receipts resolve
\* automatically. `Membership.tla` already assumes this: its `Principals`
\* set has no provider dimension, and `Join` admits at most one active
\* membership per principal.

CONSTANT HoldConflicts
VARIABLES begun, principal, retired, status, playing, stacks, conflictOwner

Tables == {1, 2}
Guest == "guest"
Account == "account"
GuestMember(t) == <<t, Guest>>
AccountMember(t) == <<t, Account>>
Members == {GuestMember(1), GuestMember(2), AccountMember(2)}
At(t) == {m \in Members : m[1] = t}
Active(t) == At(t) \ retired
InitialPrincipals == [m \in Members |-> m[2]]
InitialStacks == [m \in Members |-> IF m[2] = Guest THEN 3 ELSE 2]
Vars == <<begun, principal, retired, status, playing, stacks, conflictOwner>>

Init ==
  /\ begun = FALSE
  /\ principal = InitialPrincipals
  /\ retired = {}
  /\ status = [t \in Tables |-> "pending"]
  /\ playing = {}
  /\ stacks = InitialStacks
  /\ conflictOwner \in At(2) \cup {<<2, "other">>}

\* Proofs are verified by the caller. Repeating the same begin is a no-op.
Begin(controlsGuest, controlsAccount) ==
  /\ controlsGuest /\ controlsAccount
  /\ begun' = TRUE
  /\ UNCHANGED <<principal, retired, status, playing, stacks, conflictOwner>>

Finish(t, keep, drop) ==
  /\ principal' = [principal EXCEPT ![keep] = Account]
  /\ retired' = retired \cup drop
  /\ status' = [status EXCEPT ![t] = "done"]
  /\ UNCHANGED <<begun, playing, stacks, conflictOwner>>

\* Each transfer rechecks both memberships in the same table transaction.
Transfer(t) ==
  /\ begun /\ status[t] = "pending"
  /\ IF HoldConflicts /\ AccountMember(t) \in Active(t)
        THEN /\ status' = [status EXCEPT ![t] = "held"]
             /\ UNCHANGED <<begun, principal, retired, playing, stacks, conflictOwner>>
        ELSE Finish(t, GuestMember(t), {})

Resolve(t, keep) ==
  /\ begun /\ status[t] = "held" /\ t \notin playing
  /\ keep \in Active(t)
  /\ conflictOwner \notin (Active(t) \ {keep})
  /\ Finish(t, keep, Active(t) \ {keep})

HandPhase(t) ==
  /\ playing' = IF t \in playing THEN playing \ {t} ELSE playing \cup {t}
  /\ UNCHANGED <<begun, principal, retired, status, stacks, conflictOwner>>

Next ==
  \/ \E g, a \in BOOLEAN : Begin(g, a)
  \/ \E t \in Tables : Transfer(t)
  \/ \E t \in Tables : \E m \in At(t) : Resolve(t, m)
  \/ \E t \in Tables : HandPhase(t)

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ begun \in BOOLEAN
  /\ principal \in [Members -> {Guest, Account}]
  /\ retired \subseteq Members
  /\ status \in [Tables -> {"pending", "held", "done"}]
  /\ playing \subseteq Tables

NoDuplicateMembership ==
  \A t \in Tables, p \in {Guest, Account} :
    Cardinality({m \in Active(t) : principal[m] = p}) <= 1

MembersAndChipsPreserved ==
  /\ DOMAIN principal = Members
  /\ stacks = InitialStacks
  /\ \A t \in Tables : Active(t) # {}
  /\ conflictOwner \notin retired

HeldConflictUnchanged ==
  \A t \in Tables : status[t] = "held" =>
    /\ Active(t) = At(t)
    /\ \A m \in At(t) : principal[m] = InitialPrincipals[m]

LinkStep ==
  /\ ~begun => UNCHANGED <<principal, retired, status>>
  /\ retired \subseteq retired'
  /\ \A t \in Tables :
       /\ (t \in playing => retired' \cap At(t) = retired \cap At(t))
       /\ (status[t] = "done" => status'[t] = "done" /\
                                 \A m \in At(t) : principal'[m] = principal[m])

LinkSafety == [][LinkStep]_Vars
=============================================================================
