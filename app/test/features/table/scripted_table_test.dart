import 'dart:async';

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('plays a full high-card hand through table sync', (tester) async {
    final server = _HighCardServer();
    final tokens = _Tokens();
    final reads = TableReadSync(
      sessionId: 'high-card',
      transport: server,
      tokens: tokens,
    );
    final commands = TableCommandSync(
      reads: reads,
      transport: server,
      tokens: tokens,
    );
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpWidget(
      MaterialApp(
        theme: DekkiTheme.light(),
        home: TableScreen(
          sync: reads,
          seatCount: TableSeatCount.four,
          adapter: _HighCardAdapter(commands, reads),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final reveal = find.widgetWithText(FilledButton, 'Reveal');
    expect(find.text('Your turn'), findsOneWidget);
    expect(find.text('No cards revealed'), findsOneWidget);
    expect(find.byType(DekkiHandFan), findsOneWidget);
    expect(reads.current.session!.activeHand.currentPlay, isEmpty);

    expect(tester.widget<FilledButton>(reveal).onPressed, isNull);
    await tester.tap(find.byType(DekkiHandFan));
    await tester.pumpAndSettle();
    expect(tester.widget<FilledButton>(reveal).onPressed, isNotNull);
    await tester.tap(reveal);
    await tester.pumpAndSettle();
    final submitted = server.requests.single;
    expect(submitted.sessionId, 'high-card');
    expect(submitted.requestId, isNotEmpty);
    expect(submitted.expectedStateVersion, Int64.ONE);
    expect(submitted.authorityEpoch, Int64.ONE);
    expect(submitted.act.handId, 'hand-1');
    expect(submitted.act.hearts.playCard.rank, wire.Rank.RANK_THREE);
    expect(find.text('Taylor is to act'), findsOneWidget);
    expect(find.text('Jordan revealed 3 of spades'), findsOneWidget);
    expect(find.byType(DekkiHandFan), findsNothing);
    expect(tester.widget<FilledButton>(reveal).onPressed, isNull);
    expect(
      reads.current.session!.activeHand.currentPlay.single.memberId,
      'jordan',
    );

    server.revealOpponent();
    await reads.refresh();
    await tester.pumpAndSettle();
    expect(find.text('Taylor wins'), findsOneWidget);
    expect(
      find.text('Taylor revealed 7 of spades. Hand completed'),
      findsOneWidget,
    );
    expect(reveal, findsNothing);
    expect(server.requests, hasLength(1));

    await tester.pumpWidget(const SizedBox.shrink());
    await reads.dispose();
  });
}

class _HighCardAdapter implements GameTableAdapter {
  const _HighCardAdapter(this.commands, this.reads);

  final TableCommandSync commands;
  final TableReadSync reads;

  @override
  Widget buildCenter(BuildContext context, SessionView session) {
    if (session.gameScores.isNotEmpty) {
      final winner = session.gameScores.single.memberIds.single;
      final player = session.members.singleWhere(
        (member) => member.memberId == winner,
      );
      return Text('${player.displayName} wins');
    }
    final count = session.activeHand.currentPlay.length;
    return Text(count == 0 ? 'No cards revealed' : '$count card revealed');
  }

  @override
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) {
    if (!session.hasActiveHand()) return [];
    final hand = session.activeHand;
    final canReveal = selection.length == 1;
    return [
      DekkiActionSpec(
        label: 'Reveal',
        onPressed: canReveal
            ? () => unawaited(_reveal(hand, selection.single))
            : null,
      ),
    ];
  }

  Future<void> _reveal(HandView hand, PlayingCard selection) async {
    final selected = hand.ownCards.singleWhere(
      (card) =>
          card.rank.value == selection.rank.index + 2 &&
          card.suit.value == selection.suit.index + 1,
    );
    // The high-card fixture has no per-game slot of its own, so it submits
    // through the Hearts play-card slot: TurnCommand carries per-game slots
    // only (#168), never a generic play-cards field.
    final result = await commands.submit(
      ApplyCommandRequest(
        act: TurnCommand(
          handId: hand.handId,
          hearts: HeartsCommand(playCard: selected),
        ),
      ),
    );
    if (result.outcome == TableCommandOutcome.committed) await reads.refresh();
  }

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) =>
      const TablePlayerDetails();
}

/// Projects the two-seat reveal sequence from the #64 test game. Its Rust
/// module has no production proto game identifier, so the transport is fake.
class _HighCardServer implements TableReadTransport, TableCommandTransport {
  final _cards = {
    'jordan': wire.Card(
      rank: wire.Rank.RANK_THREE,
      suit: wire.Suit.SUIT_SPADES,
    ),
    'taylor': wire.Card(
      rank: wire.Rank.RANK_SEVEN,
      suit: wire.Suit.SUIT_SPADES,
    ),
  };
  final _played = <wire.PlayedCards>[];
  final _events = <EventView>[];
  final requests = <ApplyCommandRequest>[];

  Int64 get _cursor => Int64(_events.length);
  Int64 get _version => _cursor + Int64.ONE;

  SessionView get _view {
    final completed = _played.length == _cards.length;
    final ownCards = _played.isEmpty ? [_cards['jordan']!] : <wire.Card>[];
    return SessionView(
      sessionId: 'high-card',
      title: 'High card',
      authorityEpoch: Int64.ONE,
      stateVersion: _version,
      eventCursor: _cursor,
      authority: wire.Authority.AUTHORITY_CLOUD,
      viewerMemberId: 'jordan',
      members: [
        MemberView(memberId: 'jordan', displayName: 'Jordan', seatNumber: 1),
        MemberView(memberId: 'taylor', displayName: 'Taylor', seatNumber: 2),
      ],
      activeHand: completed
          ? null
          : HandView(
              handId: 'hand-1',
              actingMemberId: _played.isEmpty ? 'jordan' : 'taylor',
              ownCards: ownCards,
              currentPlay: _played,
              legalActions: [
                if (ownCards.isNotEmpty)
                  LegalAction(
                    playCards: wire.CardSelection(
                      eligibleCards: ownCards,
                      minCards: 1,
                      maxCards: 1,
                    ),
                  ),
              ],
            ),
      gameScores: [
        if (completed) wire.GameScore(memberIds: ['taylor'], points: Int64.ONE),
      ],
    );
  }

  @override
  Future<SessionView> getSession(String sessionId, String? token) async =>
      _view;

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: _cursor, version: _version);

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse(
    events: _events.where((event) => event.cursor > request.afterCursor),
    nextCursor: _cursor,
    headView: _view,
  );

  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async {
    final request = ApplyCommandRequest.fromBuffer(payload);
    requests.add(request);
    if (_played.isNotEmpty ||
        request.expectedStateVersion != _version ||
        request.act.handId != 'hand-1' ||
        !request.act.hasHearts() ||
        !request.act.hearts.hasPlayCard() ||
        request.act.hearts.playCard != _cards['jordan']) {
      throw TableCommandFailure.rejected;
    }
    _reveal('jordan');
    return ApplyCommandResponse(
      committedStateVersion: _version,
      committedEventCursor: _cursor,
      session: _view,
    );
  }

  void revealOpponent() {
    _reveal('taylor');
    _events.add(
      EventView(
        cursor: _cursor + Int64.ONE,
        handId: 'hand-1',
        handCompleted: HandCompleted(),
      ),
    );
  }

  void _reveal(String memberId) {
    final card = _cards[memberId]!;
    _played.add(wire.PlayedCards(memberId: memberId, cards: [card]));
    _events.add(
      EventView(
        cursor: _cursor + Int64.ONE,
        handId: 'hand-1',
        cardsRevealed: CardsRevealed(memberId: memberId, cards: [card]),
      ),
    );
  }
}

class _Tokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'high-card-token';
}
