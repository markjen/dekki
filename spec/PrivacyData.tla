---------------------------- MODULE PrivacyData ----------------------------
(*
  Account deletion across tables (#70).

  Membership.tla models deletion racing a hand on ONE table: the request
  is recorded, the member goes Away, and deletion completes when that
  hand settles. This module is the account-level coordinator on top of
  it: one account holds a membership on every table in Tables, deletion
  retires those memberships one table at a time — at once on an idle
  table, at settlement on a table with a hand in progress — and the
  account index entry and credentials are removed only after EVERY
  table-side retirement has committed. That ordering is what keeps a
  retry or crash between the steps from leaving tables pointing at a
  deleted account (docs/privacy-data.md §3 step 3), and it is what #97
  implements.

  The chip witness is one unit per table, held either by the deleting
  member ("mine") or by the other members ("other"). Retirement freezes
  the deleting member's stack, so the per-table total never moves:
  deletion is a sequence of retirements that conserves chips.

  The owner case is out of scope here, as in Membership.tla: an owner
  cannot delete while owning a table, and deleting an owner's account
  archives their tables instead (docs/privacy-data.md §3).
 *)
EXTENDS Integers, FiniteSets, TLC

LC == INSTANCE LedgerCore

CONSTANTS Tables, DeleteNeedsAllTables
VARIABLE s

Seats == {"mine", "other"}

Init ==
  s = [playing |-> [t \in Tables |-> FALSE],
       retired |-> [t \in Tables |-> FALSE],
       stack |-> [t \in Tables |-> [x \in Seats |-> IF x = "mine" THEN 1 ELSE 0]],
       deleting |-> FALSE,
       deleted |-> FALSE,
       tombstone |-> FALSE,
       acctIndex |-> TRUE,
       creds |-> TRUE]

\* Account deletion requested: recorded as pending. Nothing is retired,
\* tombstoned, or removed yet.
RequestDelete ==
  /\ ~s.deleting /\ ~s.deleted
  /\ s' = [s EXCEPT !.deleting = TRUE]

\* A hand starts on a table. A table may start a hand while deletion is
\* pending on another table; the pending membership retires when this
\* hand settles.
StartHand(t) ==
  /\ ~s.playing[t]
  /\ s' = [s EXCEPT !.playing[t] = TRUE]

\* A hand settles. A pending deletion retires the membership on this
\* table in the same step, exactly as Membership.tla retires the
\* leaving members at End.
SettleHand(t) ==
  /\ s.playing[t]
  /\ s' = [s EXCEPT !.playing[t] = FALSE,
                    !.retired[t] = s.retired[t] \/ s.deleting]

\* A pending deletion retires the membership on an idle table at once:
\* the member is on the rail, or the table is between hands.
RetireTable(t) ==
  /\ s.deleting /\ ~s.playing[t] /\ ~s.retired[t]
  /\ s' = [s EXCEPT !.retired[t] = TRUE]

\* The account completes only once the retirement sequence is finished.
\* With DeleteNeedsAllTables = FALSE (the PrivacyDataEarlyCreds
\* alternative) completion needs only one retired table, which deletes
\* the account index entry and credentials while other tables still
\* hold a live membership.
ReadyToComplete ==
  IF DeleteNeedsAllTables
  THEN \A t \in Tables : s.retired[t]
  ELSE \E t \in Tables : s.retired[t]

CompleteDelete ==
  /\ s.deleting /\ ReadyToComplete
  /\ s' = [s EXCEPT !.deleting = FALSE, !.deleted = TRUE,
                    !.tombstone = TRUE, !.acctIndex = FALSE, !.creds = FALSE]

\* The unit chip moves between the deleting member and the other members
\* while the hand is idle and the membership is live. Retirement freezes
\* the stack, so no transfer is possible on a retired table.
Transfer(t) ==
  /\ ~s.playing[t] /\ ~s.retired[t]
  /\ \/ /\ s.stack[t]["mine"] = 1 /\ s.stack[t]["other"] = 0
        /\ s' = [s EXCEPT !.stack[t] = [x \in Seats |-> IF x = "mine" THEN 0 ELSE 1]]
     \/ /\ s.stack[t]["mine"] = 0 /\ s.stack[t]["other"] = 1
        /\ s' = [s EXCEPT !.stack[t] = [x \in Seats |-> IF x = "mine" THEN 1 ELSE 0]]

Next ==
  \/ RequestDelete
  \/ CompleteDelete
  \/ \E t \in Tables : StartHand(t) \/ SettleHand(t) \/ RetireTable(t) \/ Transfer(t)

Spec == Init /\ [][Next]_s

TypeOK ==
  /\ s.playing \in [Tables -> BOOLEAN]
  /\ s.retired \in [Tables -> BOOLEAN]
  /\ s.stack \in [Tables -> [Seats -> 0..1]]
  /\ s.deleting \in BOOLEAN /\ s.deleted \in BOOLEAN
  /\ ~(s.deleting /\ s.deleted)
  /\ s.tombstone \in BOOLEAN /\ s.tombstone => s.deleted
  /\ s.acctIndex \in BOOLEAN /\ ~s.acctIndex => s.deleted
  /\ s.creds \in BOOLEAN /\ ~s.creds => s.deleted

\* One unit per table, however it is split between the deleting member
\* and the others. Reuses the shared conservation predicate so this
\* module cannot drift from ChipLedger's.
ChipsConserved ==
  \A t \in Tables : LC!Conserved(Seats, s.stack[t], [x \in Seats |-> 0], 1)

\* The account index entry and credentials are removed only after every
\* table-side retirement has committed, and the name is tombstoned at
\* that same completion.
AccountDeletionOrdered ==
  s.deleted => (\A t \in Tables : s.retired[t]) /\ s.tombstone
               /\ ~s.acctIndex /\ ~s.creds

\* Retirement is terminal, and a retired membership's stack never moves
\* again.
RetirementStable ==
  [][/\ \A t \in Tables : s.retired[t] => s'.retired[t]
     /\ \A t \in Tables : s.retired[t] => s'.stack[t] = s.stack[t]]_s

\* Deletion is terminal: a deleted account never loses the tombstone,
\* never regains an account index entry or credentials.
DeletionStable ==
  [][/\ s.deleted => s'.deleted
     /\ s.deleted => s'.tombstone
     /\ s.deleted => ~s'.acctIndex
     /\ s.deleted => ~s'.creds]_s

\* A deletion requested during a hand stays pending until the hand
\* settles: while any table still has a hand in progress with the
\* member unretired, the account is not deleted.
DeletionDefersWhilePlaying ==
  [][(\E t \in Tables : s'.playing[t] /\ ~s'.retired[t]) => ~s'.deleted]_s
=============================================================================
