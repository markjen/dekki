-------------------------- MODULE PresenceLeadership --------------------------
\* Presence-driven leadership (#87): how spec/Presence.tla Away composes
\* with the present/leader state of spec/TableLifecycle.tla and the
\* connected-rail check of spec/TableSeating.tla.
\*
\* Authenticated activity is Connect and a delivered Away sweep is
\* Disconnect. The service tracker (#75) snapshots who it has seen and
\* who is Away; effective presence is ((present \cup seen) \ away) over
\* active members, so a never-seen member keeps their durable presence
\* status (a restart that forgets the tracker does not resurrect an
\* Away owner as leader) and only evidence moves anyone: Away
\* disconnects, activity connects. The leader then recomputes by the
\* lifecycle NextLeaders rule, and the seating rail-waiting check reads
\* the same present set, so an Away rail member no longer holds a hand
\* start and an Away owner no longer leads.
\*
\* Sync = TRUE is the built design: every activity/sweep step syncs
\* presence and leadership together (in code, a view projects the
\* synced leader and a command folds the sync into its own commit, so
\* authorize and the seating check read the synced state atomically).
\* spec/alternatives/PresenceLeadershipNoSync.cfg keeps Away display
\* only, the pre-#87 behavior: present and leader never move, so the
\* Away owner stays leader and the rail check keeps counting Away
\* members, breaking PresentNotAway and LeaderNotAway.
\*
\* Timing and the sweep recheck stay in Presence.tla; GoAway here
\* abstracts a delivered sweep marking a seen member idle. Membership,
\* seats and phases are fixed except for the start/end boundary the
\* rail check guards.
EXTENDS FiniteSets

CONSTANTS Members, Owner, Seated, Sync, None
VARIABLES seen, away, present, leader, phase

Vars == <<seen, away, present, leader, phase>>
Rail == Members \ Seated

NextLeaders(ps) ==
  IF Owner \in ps THEN {Owner}
  ELSE IF leader \in ps THEN {leader}
  ELSE IF ps = {} THEN {None}
  ELSE ps

\* The presence sync: evidence-only transitions over active members
\* (everyone here; retirement is Membership.tla's concern).
SyncedPresent(seenNow, awayNow) == (present \cup seenNow) \ awayNow

Init ==
  /\ seen = {}
  /\ away = {}
  /\ present = Members
  /\ leader = Owner
  /\ phase = "idle"

\* Authenticated activity: clears Away at once and connects.
Activity(m) ==
  /\ seen' = seen \cup {m}
  /\ away' = away \ {m}
  /\ IF Sync
       THEN /\ present' = SyncedPresent(seen', away')
            /\ leader' \in NextLeaders(present')
       ELSE UNCHANGED <<present, leader>>
  /\ UNCHANGED phase

\* A delivered sweep marks a seen member Away: disconnect.
GoAway(m) ==
  /\ m \in seen \ away
  /\ away' = away \cup {m}
  /\ IF Sync
       THEN /\ present' = SyncedPresent(seen, away')
            /\ leader' \in NextLeaders(present')
       ELSE UNCHANGED <<present, leader>>
  /\ UNCHANGED <<seen, phase>>

\* The leader starts a hand: at least two seated (Seated is fixed with
\* two members in the config) and no connected rail member waiting for
\* the open seat.
Start(p) ==
  /\ phase = "idle"
  /\ p = leader
  /\ Rail \cap present = {}
  /\ phase' = "playing"
  /\ UNCHANGED <<seen, away, present, leader>>

EndHand ==
  /\ phase = "playing"
  /\ phase' = "idle"
  /\ UNCHANGED <<seen, away, present, leader>>

Next ==
  \/ \E m \in Members : Activity(m) \/ GoAway(m)
  \/ \E p \in Members : Start(p)
  \/ EndHand

Spec == Init /\ [][Next]_Vars

TypeOK ==
  /\ seen \subseteq Members
  /\ away \subseteq seen
  /\ present \subseteq Members
  /\ leader \in Members \cup {None}
  /\ phase \in {"idle", "playing"}

\* Nobody Away is connected: the rail-waiting check and FillFromRail
\* never count an Away member.
PresentNotAway == present \cap away = {}

\* The leader is never Away: while the owner is Away a connected
\* member leads instead.
LeaderNotAway == leader # None => leader \notin away

OwnerLeadsWhenPresent == Owner \in present => leader = Owner
LeaderIsConnected == leader # None => leader \in present
SomeoneLeads == present # {} => leader # None
=============================================================================
