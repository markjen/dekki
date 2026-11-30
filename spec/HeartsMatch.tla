---------------------------- MODULE HeartsMatch ----------------------------
\* Multi-hand Hearts match, extending the single-hand model in Hearts.tla.
\*
\* A match plays hands until, at the end of a hand, some player's
\* cumulative score reaches the target (Target, from HeartsRules.target_score
\* in api/dekki/card/v1/hearts.proto). The winner set is every player tied
\* for the lowest cumulative score: a tie for lowest is SHARED, not broken
\* by extra hands. (Pinned end-of-match tie rule, #76: when the match ends,
\* all players tied for the lowest score win together.)
\*
\* Pass direction rotates by hand number: hand 1 left, hand 2 right,
\* hand 3 across, hand 4 hold, then repeats. Each hand reuses the fixed
\* 12-card deal of Hearts.tla; a hand contributes +16 points in total
\* (or -16 when someone shoots the moon), so the cumulative total is
\* always a multiple of 16.
\*
\* MaxHands bounds the model only: the engine plays until the target is
\* reached, with no hand cap. In the model the match is forced to end
\* after MaxHands hands so TLC terminates (in the real game a match can
\* in principle continue indefinitely when the moon is shot every hand).
\* The MatchEndsOnlyAtTargetOrCap invariant records exactly which of the
\* two endings occurred. The checked configuration uses MaxHands = 2:
\* it exercises the left-to-right rotation step, folding, the target
\* end, and the cap end; the full four-hand rotation is the same
\* DirectionFor function, covered for all hands by the engine's
\* PassDirection::for_hand unit test, and every direction is covered
\* by the single-hand model.
EXTENDS Hearts, Integers, FiniteSets, Sequences, TLC

CONSTANT Target, MaxHands

VARIABLES matchScores, handNum, matchDone
MatchVars == <<Vars, matchScores, handNum, matchDone>>

\* Pass direction for hand h: left, right, across, hold, repeating.
DirectionFor(h) ==
  CASE h % 4 = 1 -> "left"
    [] h % 4 = 2 -> "right"
    [] h % 4 = 3 -> "across"
    [] OTHER -> "hold"

MinVal(ms) ==
  CHOOSE v \in {ms[p] : p \in Seats} : \A p \in Seats : v <= ms[p]

Winners(ms) == {p \in Seats : ms[p] = MinVal(ms)}

\* The match ends (by target) when some player has reached the target.
MatchOver(ms) == \E p \in Seats : ms[p] >= Target

MatchInit ==
  /\ Init
  /\ direction = "left"
  /\ matchScores = [p \in Seats |-> 0]
  /\ handNum = 1
  /\ matchDone = FALSE

\* Fold the finished hand's scores into the match. The match ends when
\* the target is reached or the model hand cap is hit; otherwise the
\* next hand starts with the rotated pass direction.
NextHand ==
  /\ phase = "done"
  /\ ~matchDone
  /\ LET newScores == [p \in Seats |-> matchScores[p] + scores[p]]
         ending == MatchOver(newScores) \/ handNum = MaxHands
     IN /\ matchScores' = newScores
        /\ matchDone' = ending
        /\ IF ending
           THEN UNCHANGED <<hands, trick, trickNum, leader, turn, taken,
                            broken, phase, direction, scores, lastTrick,
                            lastWinner, handNum>>
           ELSE /\ hands' = Deal
                /\ trick' = <<>>
                /\ trickNum' = 1
                /\ leader' = CHOOSE p \in Seats : C1 \in Deal[p]
                /\ turn' = leader'
                /\ taken' = [p \in Seats |-> {}]
                /\ broken' = FALSE
                /\ phase' = "pass"
                /\ scores' = [p \in Seats |-> 0]
                /\ lastTrick' = <<>>
                /\ lastWinner' = 0
                /\ direction' = DirectionFor(handNum + 1)
                /\ handNum' = handNum + 1

MatchNext == (Pass /\ UNCHANGED <<matchScores, handNum, matchDone>>)
             \/ (Play /\ UNCHANGED <<matchScores, handNum, matchDone>>)
             \/ NextHand
MatchSpec == MatchInit /\ [][MatchNext]_MatchVars /\ WF_MatchVars(MatchNext)

MatchTypeOK ==
  /\ matchScores \in [Seats -> Int]
  /\ handNum \in 1..MaxHands
  /\ matchDone \in BOOLEAN

\* Every hand contributes +16 points in total, or -16 for a moon.
MatchScoresMultiple == Total(matchScores) % 16 = 0

\* The match ends only because the target was reached or the model hand
\* cap was hit.
MatchEndsOnlyAtTargetOrCap ==
  matchDone => (\E p \in Seats : matchScores[p] >= Target)
               \/ handNum = MaxHands

\* The winner set is never empty: some player always holds the lowest score.
WinnersExist == Winners(matchScores) # {}

MatchFinishes == <>(matchDone)

\* Coverage probes: check these as INVARIANTS with a temporary config;
\* each is expected to FAIL, which proves the case is reachable.
CoverNeverMatchDone == ~matchDone
CoverNeverMultiHand == handNum < 2
CoverNeverTieAtEnd == ~(matchDone /\ Cardinality(Winners(matchScores)) > 1)
CoverNeverCapEnd == ~(matchDone /\ handNum = MaxHands)
==============================================================================
