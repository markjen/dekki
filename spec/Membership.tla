---------------------------- MODULE Membership ----------------------------
EXTENDS Integers, FiniteSets

CONSTANTS Ids, Principals, OwnerId, OwnerPrincipal, None, MaxEpoch, DeleteWaits,
  RecordParticipants
VARIABLE s

Known == {m \in Ids : s.principal[m] # None}
Active == Known \ s.retired
Owner == OwnerId
Total == Cardinality({m \in Ids : s.stack[m] = 1})
Kinds == {"act", "view"}
MembershipsOf(p) == {m \in Known : s.principal[m] = p}

Init ==
  s = [principal |-> [m \in Ids |-> IF m = Owner THEN OwnerPrincipal ELSE None],
       retired |-> {}, present |-> {Owner}, seats |-> {Owner}, leaving |-> {},
       playing |-> FALSE, invite |-> 1, retiredAt |-> [p \in Principals |-> 0],
       stack |-> [m \in Ids |-> IF m = Owner THEN 1 ELSE 0],
       activity |-> [m \in Ids |-> [k \in Kinds |-> FALSE]],
       deleting |-> {}, deleted |-> {},
       tombstone |-> [p \in Principals |-> FALSE],
       acctIndex |-> Principals, creds |-> Principals,
       blocked |-> [p \in Principals |-> {}],
       hands |-> {}, started |-> {}]

Join(p, m, code) ==
  /\ m \notin Known
  /\ p \notin s.deleted
  /\ \A old \in Active : s.principal[old] # p
  /\ code = s.invite /\ code > s.retiredAt[p]
  \* Blocking (#71): neither direction may share a new table. The
  \* joiner must not have blocked any active member, and no active
  \* member may have blocked the joiner. Blocking never removes
  \* anyone already seated: Block files between co-members freely,
  \* and only the next Join is refused.
  /\ \A old \in Active : s.principal[old] \notin s.blocked[p]
                        /\ p \notin s.blocked[s.principal[old]]
  /\ s' = [s EXCEPT !.principal[m] = p, !.present = @ \cup {m}]

\* Block a member (#71). Per-account, not per-table: any non-deleted
\* principal may block any other (never themself). A deleted account
\* keeps no block list: deletion clears blocked[p] (see CompleteDelete),
\* and Block stays disabled for p in s.deleted, so a deleted account
\* cannot keep blocking people. The relation lives outside
\* the table head — the service stores it in its block index — so it
\* changes no game state and does not retire or hide anyone already
\* seated. Re-blocking is a no-op union.
Block(p, q) ==
  /\ p # q
  /\ p \notin s.deleted
  /\ s' = [s EXCEPT !.blocked = [s.blocked EXCEPT ![p] = @ \cup {q}]]

\* Unblock a member (#71). Unblocking someone not blocked is a no-op.
\* A deleted account cannot unblock either: its block list was cleared
\* at deletion, so there is nothing left to remove.
Unblock(p, q) ==
  /\ p # q
  /\ p \notin s.deleted
  /\ s' = [s EXCEPT !.blocked = [s.blocked EXCEPT ![p] = @ \ {q}]]

Rotate ==
  /\ s.invite < MaxEpoch
  /\ s' = [s EXCEPT !.invite = @ + 1]

Retire(ids, inPlay) ==
  [s EXCEPT !.retired = @ \cup ids,
            !.present = @ \ ids,
            !.seats = @ \ ids,
            !.leaving = @ \ ids,
            !.playing = inPlay,
            !.retiredAt = [p \in Principals |->
                IF \E m \in ids : s.principal[m] = p THEN s.invite ELSE s.retiredAt[p]]]

Leave(m) ==
  /\ m \in Active \ (s.leaving \cup {Owner})
  /\ IF s.playing
       THEN s' = [s EXCEPT !.leaving = @ \cup {m}, !.present = @ \ {m}]
       ELSE s' = Retire({m}, FALSE)

Remove(actor, m) ==
  /\ actor = Owner /\ ~s.playing /\ m \in Active \ {Owner}
  /\ s' = Retire({m}, FALSE)

Seat(m) ==
  /\ ~s.playing /\ m \in Active \ s.leaving /\ m \notin s.seats
  /\ s' = [s EXCEPT !.seats = @ \cup {m}]

\* Starting a hand records its participants — exactly the seated
\* members — in the same step (#86): the HandStarted log event carries
\* them, so a retired member's history reads can later be scoped to
\* the hands they took part in. `started` is the ghost of every seat
\* set a hand started with; `hands` is what the log recorded. With
\* RecordParticipants = FALSE (the MembershipUnrecordedParticipants
\* alternative) the log records no participants, history stays
\* table-scoped, and RecordedParticipantsMatchSeats breaks.
Start ==
  /\ ~s.playing /\ Cardinality(s.seats) >= 2
  /\ s' = [s EXCEPT !.playing = TRUE,
                     !.started = @ \cup {s.seats},
                     !.hands = @ \cup {IF RecordParticipants THEN s.seats ELSE {}}]

End ==
  /\ s.playing
  /\ LET retired == Retire(s.leaving, FALSE) IN
     s' = [retired EXCEPT !.deleted = @ \cup s.deleting,
                        !.deleting = {},
                        !.tombstone = [q \in Principals |->
                            IF q \in s.deleting THEN TRUE ELSE s.tombstone[q]],
                        !.acctIndex = @ \ s.deleting,
                        !.creds = @ \ s.deleting,
                        \* Deletion clears each deleted principal's own
                        \* block list, like its account index entry and
                        \* credentials (see CompleteDelete). Entries naming
                        \* a deleted principal in other principals' lists
                        \* are left alone: they are inert, since a deleted
                        \* principal can never join a new table.
                        !.blocked = [q \in Principals |->
                            IF q \in s.deleting THEN {} ELSE s.blocked[q]]]

\* Deletion completes for p: every membership retires (stacks stay frozen,
\* so chips are conserved), the display name becomes the tombstone, and the
\* account index entry, credentials, and the principal's own block list
\* are removed. Ledger and hand records
\* keep referring to the retired member IDs (see RetirementStable).
\* Entries naming p in other principals' block lists are left alone:
\* they are inert, since a deleted principal can never join a new table.
CompleteDelete(p) ==
  LET ids == MembershipsOf(p) IN
  [Retire(ids, s.playing) EXCEPT
     !.deleting = @ \ {p},
     !.deleted = @ \cup {p},
     !.tombstone = [q \in Principals |-> IF q = p THEN TRUE ELSE s.tombstone[q]],
     !.acctIndex = @ \ {p},
     !.creds = @ \ {p},
     !.blocked = [q \in Principals |-> IF q = p THEN {} ELSE s.blocked[q]]]

\* Account deletion (#70). The table owner cannot delete while owning the
\* table: user-flows.md pins that an owner keeps their membership until an
\* ownership-transfer flow exists, and deletion of an owner archives their
\* tables instead (docs/privacy-data.md). A member seated in a hand in
\* progress does not retire mid-hand: the request is recorded, the member
\* goes Away, and deletion completes when the hand settles (End). A member
\* on the rail, or any member between hands, completes immediately. A
\* player who wants deletion to settle sooner forfeits through the game's
\* own fold/timeout path; the model does not add a second forfeit action.
\* With DeleteWaits = FALSE (the MembershipDeleteMidHand alternative) a
\* seated member retires at once, which moves a seat during a hand.
RequestDelete(p) ==
  /\ p \in Principals \ (s.deleted \cup s.deleting)
  /\ p # OwnerPrincipal
  /\ LET ids == MembershipsOf(p)
         active == ids \cap Active
         seated == active \cap s.seats
     IN IF ~s.playing \/ seated = {} \/ ~DeleteWaits
          THEN s' = CompleteDelete(p)
          ELSE s' = [s EXCEPT !.deleting = @ \cup {p},
                              !.leaving = @ \cup active,
                              !.present = @ \ active]

\* One conserved chip witnesses that retirement freezes a nonempty stack.
Transfer(from, to) ==
  /\ ~s.playing /\ from \in Active /\ to \in Active
  /\ s.stack[from] = 1 /\ s.stack[to] = 0
  /\ s' = [s EXCEPT !.stack[from] = 0, !.stack[to] = 1]

Activity(m, kind) ==
  /\ m \in Active \ s.leaving
  /\ s' = [s EXCEPT !.activity[m][kind] = ~@]

Next ==
  \/ \E p \in Principals, m \in Ids, code \in 1..MaxEpoch : Join(p, m, code)
  \/ \E m \in Ids : Leave(m) \/ Seat(m)
  \/ \E a, m \in Ids : Remove(a, m) \/ Transfer(a, m)
  \/ \E m \in Ids, k \in Kinds : Activity(m, k)
  \/ \E p \in Principals : RequestDelete(p)
  \/ \E p, q \in Principals : Block(p, q) \/ Unblock(p, q)
  \/ Rotate \/ Start \/ End

Spec == Init /\ [][Next]_s

TypeOK ==
  /\ s.principal \in [Ids -> Principals \cup {None}]
  /\ s.retired \subseteq Known \ {Owner}
  /\ s.present \subseteq Active \ s.leaving
  /\ s.seats \subseteq Active
  /\ s.leaving \subseteq Active
  /\ s.playing \in BOOLEAN /\ (~s.playing => s.leaving = {})
  /\ s.invite \in 1..MaxEpoch
  /\ s.retiredAt \in [Principals -> 0..MaxEpoch]
  /\ s.stack \in [Ids -> 0..1]
  /\ s.activity \in [Ids -> [Kinds -> BOOLEAN]]
  /\ s.deleting \subseteq Principals \ {OwnerPrincipal}
  /\ s.deleted \subseteq Principals \ {OwnerPrincipal}
  /\ s.deleting \cap s.deleted = {}
  /\ s.deleting # {} => s.playing
  /\ s.tombstone \in [Principals -> BOOLEAN]
  /\ s.acctIndex \subseteq Principals
  /\ s.creds \subseteq Principals
  /\ \A p \in s.deleted :
       /\ s.tombstone[p]
       /\ p \notin s.acctIndex /\ p \notin s.creds
       /\ s.blocked[p] = {}
       /\ \A m \in Active : s.principal[m] # p
  /\ \A p \in s.deleting :
       /\ ~s.tombstone[p]
       /\ p \in s.acctIndex /\ p \in s.creds
       /\ \E m \in s.leaving : s.principal[m] = p
  /\ s.blocked \in [Principals -> SUBSET Principals]
  /\ \A p \in Principals : p \notin s.blocked[p]
  /\ s.hands \subseteq SUBSET Ids
  /\ s.started \subseteq SUBSET Ids

SingleActiveMembership ==
  \A p \in Principals : Cardinality({m \in Active : s.principal[m] = p}) <= 1

Conserved == Total = 1

\* The recorded participants of every hand are exactly the members
\* seated when it started (#86): no hand is recorded without its
\* participants, and nobody is recorded who was not seated. A retired
\* member's history scope is then the recorded hands containing one
\* of their member IDs (plus hands recorded before participants were
\* kept, which this model does not reach: every Start records).
RecordedParticipantsMatchSeats == s.hands = s.started

\* Recorded hands are never rewritten or dropped: retirement, deletion
\* and later hands leave earlier participants intact, so history a
\* member took part in stays attributable to them.
RecordedHandsStable == [][s.hands \subseteq s'.hands]_s

\* IDs and balances outlive retirement. Retired members cannot perform any
\* later live activity, regain seats or spend the stack frozen at retirement.
RetirementStable ==
  [][/\ s.retired \subseteq s'.retired
     /\ \A m \in Known : s'.principal[m] = s.principal[m]
     /\ \A m \in s.retired :
          /\ s'.activity[m] = s.activity[m]
          /\ s'.stack[m] = s.stack[m]
          /\ m \notin s'.seats]_s

RejoinUsesFreshInvite ==
  [][\A m \in Ids \ Known : s'.principal[m] # None =>
      s.invite > s.retiredAt[s'.principal[m]]]_s

SeatsPinned == [][s.playing /\ s'.playing => s'.seats = s.seats]_s

\* Deletion is terminal: a deleted principal never leaves the deleted set,
\* never loses the tombstone, never regains an account index entry or
\* credentials, and never gains a new active membership.
DeletionStable ==
  [][/\ s.deleted \subseteq s'.deleted
     /\ \A p \in s.deleted :
          /\ s'.tombstone[p]
          /\ p \notin s'.acctIndex /\ p \notin s'.creds
          /\ \A m \in Ids : s'.principal[m] = p => m \in s'.retired]_s

\* A deletion requested during a hand stays pending until the hand
\* settles: while the hand is still in play, the deleting principal keeps
\* an active membership and keeps its account index entry and credentials.
DeletionDefersWhilePlaying ==
  [][s'.playing => \A p \in s.deleting :
       /\ \E m \in Ids : s'.principal[m] = p /\ m \notin s'.retired
       /\ p \in s'.acctIndex /\ p \in s'.creds]_s

\* Blocking refuses shared new tables (#71): whenever a member id
\* gains a principal, no member active in the pre-state was
\* blocked-paired with that principal in either direction. Block
\* itself stays free between co-members — it refuses only the next
\* Join — so this is a transition property, not a state invariant:
\* two seated co-members may hold a block between them.
BlockingRefused ==
  [][\A m \in Ids, p \in Principals :
      m \notin Known /\ s'.principal[m] = p
       => \A old \in Active :
            s.principal[old] \notin s.blocked[p]
            /\ p \notin s.blocked[s.principal[old]]]_s

\* Expected to fail in a coverage run once a funded member retires.
NoFundedRetirement == \A m \in s.retired : s.stack[m] = 0
=============================================================================
