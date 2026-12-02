--------------------------- MODULE TableActivity ----------------------------
(* The table's last-activity time (#359), stored on the head and written in  *)
(* the same commit as every command. Service instances read their own wall   *)
(* clocks, which can disagree (skew, NTP steps), and a later commit can be   *)
(* handled by an instance whose clock is behind. The head keeps the larger   *)
(* of its stored time and the committing instance's clock, so the activity  *)
(* time never moves backwards and is never earlier than any commit's own     *)
(* clock reading.                                                            *)
EXTENDS Naturals

CONSTANTS Instances,   \* service instances handling commands
          MaxTime,     \* clocks run 0..MaxTime
          MaxCommits,  \* bound on committed commands
          UseMax       \* TRUE: keep the max (built); FALSE: overwrite

VARIABLES clock,       \* each instance's wall clock
          version,     \* head version: the number of committed commands
          activity,    \* head.last_activity_ms
          latest       \* ghost: the largest clock reading any commit used

Vars == <<clock, version, activity, latest>>
Max(a, b) == IF a >= b THEN a ELSE b

Init ==
  /\ clock \in [Instances -> 0..MaxTime]
  /\ version = 0
  /\ activity = 0
  /\ latest = 0

\* An instance's clock moves forward, or steps back (an NTP correction).
Tick(i) ==
  /\ \E t \in 0..MaxTime : t # clock[i] /\ clock' = [clock EXCEPT ![i] = t]
  /\ UNCHANGED <<version, activity, latest>>

\* One compare-and-set commit: the new head carries the activity time.
Commit(i) ==
  /\ version < MaxCommits
  /\ version' = version + 1
  /\ activity' = IF UseMax THEN Max(activity, clock[i]) ELSE clock[i]
  /\ latest' = Max(latest, clock[i])
  /\ UNCHANGED clock

Next == \E i \in Instances : Tick(i) \/ Commit(i)
Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ clock \in [Instances -> 0..MaxTime]
  /\ version \in 0..MaxCommits
  /\ activity \in 0..MaxTime

\* No commit's clock reading is later than the recorded activity time.
CoversEveryCommit == activity = latest

\* Lists sorted by activity never see a table move back in time.
Monotone == [][activity' >= activity]_Vars
=============================================================================
