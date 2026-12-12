import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/holdem.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/features/history/history_formatting.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('gameName', () {
    test('names each game', () {
      expect(
        gameName(GameRules(game: Game.GAME_TEXAS_HOLD_EM)),
        "Texas Hold'em",
      );
      expect(gameName(GameRules(game: Game.GAME_HEARTS)), 'Hearts');
      expect(gameName(GameRules(game: Game.GAME_BIG_TWO)), 'Big Two');
      expect(gameName(GameRules(game: Game.GAME_EUCHRE)), 'Euchre');
      expect(gameName(GameRules()), 'Unknown game');
    });
  });

  group('formatHistoryDate', () {
    test('formats a local date', () {
      expect(formatHistoryDate(DateTime(2026, 11, 27)), 'Nov 27, 2026');
      expect(formatHistoryDate(DateTime(2026, 1, 3)), 'Jan 3, 2026');
    });
  });

  group('sortSessionsByRecency', () {
    SessionSummary session(String id, int updatedAtUnixMs) => SessionSummary(
      sessionId: id,
      title: id,
      updatedAtUnixMs: Int64(updatedAtUnixMs),
    );

    test('orders newest activity first, no activity time last', () {
      // ListMySessions returns session-ID order; the client sorts for
      // newest-first display (history.proto).
      final sorted = sortSessionsByRecency([
        session('old', 1000),
        session('unknown', 0),
        session('newest', 3000),
        session('middle', 2000),
      ]);
      expect(sorted.map((s) => s.sessionId), [
        'newest',
        'middle',
        'old',
        'unknown',
      ]);
    });

    test('keeps API order on equal activity times and does not mutate', () {
      final sessions = [session('b', 1000), session('a', 1000)];
      final sorted = sortSessionsByRecency(sessions);
      expect(sorted.map((s) => s.sessionId), ['b', 'a']);
      expect(sessions.map((s) => s.sessionId), ['b', 'a']);
    });
  });

  group('formatChipAmount', () {
    test('groups thousands like the lobby and chip ledger', () {
      expect(formatChipAmount(Int64.ZERO), '0');
      expect(formatChipAmount(Int64(950)), '950');
      expect(formatChipAmount(Int64(1150)), '1,150');
      expect(formatChipAmount(Int64(1000000)), '1,000,000');
      expect(formatChipAmount(Int64(-1150)), '−1,150');
    });
  });

  group('formatChipDelta', () {
    test('signs deltas like the mockup', () {
      expect(formatChipDelta(Int64(510)), '+510');
      expect(formatChipDelta(Int64(-140)), '−140');
      expect(formatChipDelta(Int64.ZERO), '0');
    });

    test('groups thousands in large deltas', () {
      expect(formatChipDelta(Int64(1150)), '+1,150');
      expect(formatChipDelta(Int64(-1234567)), '−1,234,567');
    });
  });

  group('chipKindLabel', () {
    test('labels each kind', () {
      expect(
        chipKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT),
        'Host adjustment',
      );
      expect(
        chipKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION),
        'Contribution',
      );
      expect(chipKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_AWARD), 'Pot award');
      expect(chipKindLabel(ChipEntryKind.CHIP_ENTRY_KIND_REFUND), 'Refund');
    });
  });

  group('chipEntryTitle', () {
    test('prefers the server reason', () {
      final entry = ChipEntry(reason: 'top-up to 1,000');
      expect(chipEntryTitle(entry), 'top-up to 1,000');
    });

    test('appends the hand number to a server reason', () {
      // The server always sends a reason for hand rows, so the linked
      // hand must be named alongside it, not only in the fallback.
      for (final reason in [
        'settlement award',
        'chips committed to the hand',
        'uncalled excess returned',
      ]) {
        final entry = ChipEntry(handId: 'hand-12', reason: reason);
        expect(chipEntryTitle(entry, handNumber: 12), '$reason · Hand 12');
        expect(chipEntryTitle(entry), reason);
      }
    });

    test('does not repeat a hand the reason already names', () {
      final entry = ChipEntry(handId: 'hand-12', reason: 'Pot award · Hand 12');
      expect(chipEntryTitle(entry, handNumber: 12), 'Pot award · Hand 12');
      // A longer hand number is a different hand, not a match.
      final other = ChipEntry(
        handId: 'hand-12',
        reason: 'Pot award · Hand 123',
      );
      expect(
        chipEntryTitle(other, handNumber: 12),
        'Pot award · Hand 123 · Hand 12',
      );
    });

    test('falls back to kind and hand number', () {
      final entry = ChipEntry(
        handId: 'hand-12',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
      );
      expect(chipEntryTitle(entry, handNumber: 12), 'Pot award · Hand 12');
      expect(chipEntryTitle(entry), 'Pot award');
    });
  });

  group('chipEntryActorLabel', () {
    test('names a host who adjusted another member', () {
      // The acting leader stays on the row after a leadership
      // transfer, so the ledger can still say who topped the viewer
      // up — as the lobby chip ledger already does.
      final entry = ChipEntry(memberId: 'rowan', actorMemberId: 'priya');
      expect(chipEntryActorLabel(entry), 'by priya');
    });

    test('stays silent for own entries and system awards', () {
      // Own commits/refunds carry the member as their own actor;
      // settlement awards carry no actor at all.
      expect(
        chipEntryActorLabel(
          ChipEntry(memberId: 'rowan', actorMemberId: 'rowan'),
        ),
        isNull,
      );
      expect(chipEntryActorLabel(ChipEntry(memberId: 'rowan')), isNull);
      expect(
        chipEntryActorLabel(ChipEntry(memberId: 'rowan', actorMemberId: '')),
        isNull,
      );
    });
  });

  group('chipEntrySpokenLabel', () {
    test('reads an award as one label, change in words', () {
      // The visible row is fragments (`Pot award · Hand 12` /
      // `Pot award · Balance 1,150` / `+510`): direction rides on the
      // sign alone and no unit is named. The lobby chip ledger reads
      // the same row as one spoken label; History matches it, and
      // does not repeat the kind the title already carries.
      final entry = ChipEntry(
        handId: 'hand-12',
        memberId: 'rowan',
        delta: Int64(510),
        balanceAfter: Int64(1150),
        reason: 'Pot award · Hand 12',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
      );
      expect(
        chipEntrySpokenLabel(entry, handNumber: 12),
        'Pot award · Hand 12. Added 510 chips. '
        'Balance after: 1,150 chips.',
      );
    });

    test('names kind and actor the title leaves out', () {
      final entry = ChipEntry(
        memberId: 'rowan',
        actorMemberId: 'priya',
        delta: Int64(240),
        balanceAfter: Int64(1000),
        reason: 'top-up to 1,000',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_HOST_ADJUSTMENT,
      );
      expect(
        chipEntrySpokenLabel(entry),
        'top-up to 1,000. Host adjustment · by priya. '
        'Added 240 chips. Balance after: 1,000 chips.',
      );
    });

    test('reads removals, zero changes and single chips', () {
      final contribution = ChipEntry(
        handId: 'hand-12',
        memberId: 'rowan',
        actorMemberId: 'rowan',
        delta: Int64(-140),
        balanceAfter: Int64(640),
        reason: 'chips committed to the hand',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION,
      );
      expect(
        chipEntrySpokenLabel(contribution, handNumber: 12),
        'chips committed to the hand · Hand 12. Contribution. '
        'Removed 140 chips. Balance after: 640 chips.',
      );
      final unchanged = ChipEntry(
        delta: Int64.ZERO,
        balanceAfter: Int64(1),
        kind: ChipEntryKind.CHIP_ENTRY_KIND_REFUND,
      );
      expect(
        chipEntrySpokenLabel(unchanged),
        'Refund. No chips added or removed. Balance after: 1 chip.',
      );
      final single = ChipEntry(
        delta: Int64(-1),
        balanceAfter: Int64.ZERO,
        reason: 'ante',
        kind: ChipEntryKind.CHIP_ENTRY_KIND_CONTRIBUTION,
      );
      expect(
        chipEntrySpokenLabel(single),
        'ante. Contribution. Removed 1 chip. Balance after: 0 chips.',
      );
    });

    test('balance card label names the unit', () {
      expect(chipBalanceSpokenLabel(Int64(1150)), 'Balance: 1,150 chips');
      expect(chipBalanceSpokenLabel(Int64(1)), 'Balance: 1 chip');
    });
  });

  group('handResultLabel', () {
    test('in-progress hands have no result', () {
      final hand = HandSummary(
        handNumber: Int64(10),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
      );
      expect(handResultLabel(hand), 'In progress');
    });

    test('awards list winners with signed amounts', () {
      final hand = HandSummary(
        handNumber: Int64(12),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        awards: [MemberAmount(memberId: 'rowan', amount: Int64(510))],
      );
      expect(handResultLabel(hand), 'rowan +510');
    });

    test('scores list points for score-only games', () {
      final hand = HandSummary(
        handNumber: Int64(3),
        rules: GameRules(game: Game.GAME_HEARTS),
        outcome: HandOutcome.HAND_OUTCOME_PLAYED,
        scores: [
          GameScore(memberIds: ['rowan'], points: Int64(12)),
        ],
      );
      expect(handResultLabel(hand), 'rowan: 12 pts');
    });
  });

  group('groupHandsByGameAndDate', () {
    test('groups by game and completion date, preserving order', () {
      final hands = [
        HandSummary(
          handId: 'h12',
          handNumber: Int64(12),
          rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
          outcome: HandOutcome.HAND_OUTCOME_PLAYED,
          completedAtUnixMs: Int64(
            DateTime.utc(2026, 11, 27, 21).millisecondsSinceEpoch,
          ),
        ),
        HandSummary(
          handId: 'h11',
          handNumber: Int64(11),
          rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
          outcome: HandOutcome.HAND_OUTCOME_PLAYED,
          completedAtUnixMs: Int64(
            DateTime.utc(2026, 11, 27, 20).millisecondsSinceEpoch,
          ),
        ),
        HandSummary(
          handId: 'h10',
          handNumber: Int64(10),
          rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        ),
      ];
      final groups = groupHandsByGameAndDate(hands);
      expect(groups, hasLength(2));
      expect(groups[0].hands, hasLength(2));
      expect(handGroupLabel(groups[0]), contains("Texas Hold'em"));
      expect(handGroupLabel(groups[0]), contains('Nov 27, 2026'));
      expect(groups[1].hands, hasLength(1));
      expect(handGroupLabel(groups[1]), contains('In progress'));
    });

    test('finished hands without a completion time are not in progress', () {
      // The server does not record completion times yet, so played and
      // void hands arrive with completedAtUnixMs unset — the same null
      // date an in-progress hand has. They must group apart from it and
      // must not be labelled "In progress".
      HandSummary hand(int number, HandOutcome outcome) => HandSummary(
        handId: 'h$number',
        handNumber: Int64(number),
        rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
        outcome: outcome,
      );
      final groups = groupHandsByGameAndDate([
        hand(13, HandOutcome.HAND_OUTCOME_UNSPECIFIED),
        hand(12, HandOutcome.HAND_OUTCOME_PLAYED),
        hand(11, HandOutcome.HAND_OUTCOME_VOID),
      ]);
      expect(groups, hasLength(2));
      expect(handGroupLabel(groups[0]), "Texas Hold'em · In progress");
      expect(groups[0].hands.map((h) => h.handNumber.toInt()), [13]);
      expect(handGroupLabel(groups[1]), "Texas Hold'em · Date unknown");
      expect(groups[1].hands.map((h) => h.handNumber.toInt()), [12, 11]);
    });
  });

  group('replayEventDescription', () {
    test('describes a deal with the viewer faces only', () {
      final own = EventView(
        cardsDealt: CardsDealt(
          memberId: 'rowan',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_SPADES),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_SPADES),
          ],
        ),
      );
      expect(
        replayEventDescription(own, viewerMemberId: 'rowan'),
        'rowan dealt 2 cards · your cards: Ace of spades, King of spades',
      );

      final other = EventView(
        cardsDealt: CardsDealt(memberId: 'priya', count: 2),
      );
      expect(
        replayEventDescription(other, viewerMemberId: 'rowan'),
        'priya dealt 2 cards',
      );
    });

    test('never labels another member\'s dealt faces as your cards', () {
      final otherFaces = EventView(
        cardsDealt: CardsDealt(
          memberId: 'priya',
          count: 2,
          visibleCards: [
            Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_SPADES),
            Card(rank: Rank.RANK_KING, suit: Suit.SUIT_SPADES),
          ],
        ),
      );
      // Faces on a non-viewer's deal render as a count only, even
      // when the server populated them.
      expect(
        replayEventDescription(otherFaces, viewerMemberId: 'rowan'),
        'priya dealt 2 cards',
      );
      // Without a known viewer, faces are never "your cards".
      expect(replayEventDescription(otherFaces), 'priya dealt 2 cards');
    });

    test('describes wagers, board, reveals and completion', () {
      expect(
        replayEventDescription(
          EventView(
            wager: BettingEvent(
              memberId: 'priya',
              kind: BetKind.BET_KIND_BET,
              additionalChips: Int64(30),
              streetTotal: Int64(30),
            ),
          ),
        ),
        'priya bets 30',
      );
      // A raise reads as the resulting street total: priya already
      // had 200 in on this street, so adding 1,000 raises to 1,200,
      // not to the 1,000 increment.
      expect(
        replayEventDescription(
          EventView(
            wager: BettingEvent(
              memberId: 'priya',
              kind: BetKind.BET_KIND_RAISE,
              additionalChips: Int64(1000),
              streetTotal: Int64(1200),
            ),
          ),
        ),
        'priya raises to 1,200',
      );
      // The other verbs name the chips the action adds: a call that
      // tops a 1,000 street commitment up to 1,200 calls 200.
      expect(
        replayEventDescription(
          EventView(
            wager: BettingEvent(
              memberId: 'priya',
              kind: BetKind.BET_KIND_CALL,
              additionalChips: Int64(200),
              streetTotal: Int64(1200),
            ),
          ),
        ),
        'priya calls 200',
      );
      expect(
        replayEventDescription(
          EventView(
            boardRevealed: CardList(
              cards: [
                Card(rank: Rank.RANK_ACE, suit: Suit.SUIT_CLUBS),
                Card(rank: Rank.RANK_KING, suit: Suit.SUIT_DIAMONDS),
                Card(rank: Rank.RANK_FIVE, suit: Suit.SUIT_HEARTS),
              ],
            ),
          ),
        ),
        'Board: Ace of clubs, King of diamonds, 5 of hearts',
      );
      expect(
        replayEventDescription(
          EventView(
            cardsRevealed: CardsRevealed(
              memberId: 'sam',
              cards: [
                Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_HEARTS),
                Card(rank: Rank.RANK_QUEEN, suit: Suit.SUIT_DIAMONDS),
              ],
            ),
          ),
        ),
        'sam showed Queen of hearts, Queen of diamonds',
      );
      expect(
        replayEventDescription(
          EventView(
            handCompleted: HandCompleted(
              summary: HandSummary(
                handNumber: Int64(12),
                rules: GameRules(game: Game.GAME_TEXAS_HOLD_EM),
                outcome: HandOutcome.HAND_OUTCOME_PLAYED,
                awards: [MemberAmount(memberId: 'rowan', amount: Int64(510))],
              ),
            ),
          ),
        ),
        'Hand completed · rowan +510',
      );
    });

    test('never invents faces for a private move', () {
      expect(
        replayEventDescription(
          EventView(
            privateCardMove: PrivateCardMove(
              memberId: 'priya',
              recipientMemberId: 'sam',
              count: 3,
            ),
          ),
        ),
        'priya passed 3 cards to sam',
      );
    });
  });
}
