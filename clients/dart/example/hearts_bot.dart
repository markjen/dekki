// Run a four-player Hearts hand through the public Connect API (#412).
//
// Run against the in-process server (the interop CI job does exactly this):
//
//   DEKKI_AUTH_MODE=test DEKKI_INTEROP_ADDR=127.0.0.1:8080 cargo run --locked -p dekki-service --features test-principal
//   dart run example/hearts_bot.dart
//
// The example uses only the public API: CreateSession, GetRuleCatalog,
// JoinSession, ApplyCommand (select game, seat members, start hand, play,
// settle) and ReadEvents polling. Four distinct principals (Alice, Bob,
// Carol, Dave) join, take seats 1-4, and play a complete hand from the
// server's legal actions: four passes of three cards, then thirteen
// tricks of four cards. Ending the hand settles the points into the run
// scores, and a poll from before the hand start reads the hand's events
// through settlement.

import 'dart:io';

import 'package:dekki/dekki.dart';
import 'package:dekki/src/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/src/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/src/gen/dekki/card/v1/hearts.pb.dart';
import 'package:fixnum/fixnum.dart';

Future<void> main() async {
  final env = Platform.environment;
  final url = Uri.parse(env['DEKKI_URL'] ?? 'http://127.0.0.1:8080');
  final alice = DekkiClient(
    baseUrl: url,
    token: env['DEKKI_TOKEN'] ?? 'test:alice',
  );
  final guests = [
    ('Bob', env['DEKKI_BOB_TOKEN'] ?? 'test:bob'),
    ('Carol', env['DEKKI_CAROL_TOKEN'] ?? 'test:carol'),
    ('Dave', env['DEKKI_DAVE_TOKEN'] ?? 'test:dave'),
  ];
  final clients = <String, DekkiClient>{};
  try {
    final catalog = await alice.getRuleCatalog();
    assert(catalog.options.isNotEmpty, 'catalog is empty');
    print('Catalog: ${catalog.options.length} game option(s).');

    final created = await alice.createSession(
      title: 'Starter Hearts',
      displayName: 'Alice',
    );
    assert(created.hasSession(), 'CreateSession returned no session');
    final session = created.session;
    assert(session.sessionId.isNotEmpty);
    assert(created.joinCode.isNotEmpty, 'CreateSession returned no join code');
    final sessionId = session.sessionId;
    clients[session.viewerMemberId] = alice;
    print('Created session $sessionId.');

    Future<SessionView> readSession(DekkiClient client) async {
      final view = await client.getSession(sessionId);
      assert(view.hasSession(), 'GetSession returned no session');
      return view.session;
    }

    // The other three principals join with the live code (#73).
    for (final (name, token) in guests) {
      final client = DekkiClient(baseUrl: url, token: token);
      final joined = await client.joinSession(
        joinCode: created.joinCode,
        displayName: name,
      );
      assert(joined.hasSession(), 'JoinSession returned no session');
      assert(
        joined.session.sessionId == sessionId,
        'join landed on another session',
      );
      clients[joined.session.viewerMemberId] = client;
      print('$name joined; ${joined.session.members.length} member(s).');
    }
    assert(clients.length == 4, 'expected 4 players, saw ${clients.length}');

    var ownerView = await readSession(alice);
    final selected = await alice.selectGame(
      sessionId,
      heartsRules(),
      options: ApplyOptions(
        expectedStateVersion: ownerView.stateVersion,
        authorityEpoch: ownerView.authorityEpoch,
      ),
    );
    assert(selected.hasSession(), 'SelectGame returned no session');
    ownerView = selected.session;
    assert(
      ownerView.stateVersion > session.stateVersion,
      'select did not advance the state version',
    );
    print(
      'Selected Hearts (rules v1, target 100) '
      'at state ${ownerView.stateVersion}.',
    );

    // Seat every member in join order: Alice 1, Bob 2, Carol 3, Dave 4.
    // A member already in its seat is left alone.
    var seatNumber = 0;
    for (final memberId in clients.keys) {
      seatNumber++;
      final seated = ownerView.members
          .where((member) => member.memberId == memberId)
          .firstOrNull
          ?.seatNumber;
      if (seated != seatNumber) {
        final response = await alice.setSeat(
          sessionId,
          memberId,
          seatNumber,
          options: ApplyOptions(
            expectedStateVersion: ownerView.stateVersion,
            authorityEpoch: ownerView.authorityEpoch,
          ),
        );
        assert(response.hasSession(), 'SetSeat returned no session');
        ownerView = response.session;
      }
    }
    print('Seated ${clients.length} players.');

    final cursorBeforeHand = ownerView.eventCursor;
    final started = await alice.startHand(
      sessionId,
      options: ApplyOptions(
        expectedStateVersion: ownerView.stateVersion,
        authorityEpoch: ownerView.authorityEpoch,
      ),
    );
    assert(started.hasSession(), 'StartHand returned no session');
    ownerView = started.session;
    assert(ownerView.hasActiveHand(), 'StartHand dealt no hand');
    final handId = ownerView.activeHand.handId;
    print('Started hand $handId at state ${ownerView.stateVersion}.');

    // Four passes of three cards, then thirteen tricks of four cards.
    for (var turn = 0; turn < 56; turn++) {
      // Fetch the acting member's projection: legal choices are private.
      final actorId = ownerView.activeHand.actingMemberId;
      final actor = clients[actorId];
      assert(actor != null, 'acting member $actorId is not a player');
      final view = actor == alice ? ownerView : await readSession(actor!);
      assert(view.hasActiveHand(), 'no hand in play on turn $turn');
      final hand = view.activeHand;
      assert(
        hand.legalActions.isNotEmpty,
        'acting member has no legal action on turn $turn',
      );
      final legal = hand.legalActions.first;
      final HeartsCommand hearts;
      if (legal.hasPassCards()) {
        final selection = legal.passCards;
        final passed = selection.eligibleCards
            .take(selection.minCards)
            .toList();
        hearts = HeartsCommand(passCards: CardList(cards: passed));
        print('Turn $turn: passes ${passed.length} card(s).');
      } else if (legal.hasPlayCards()) {
        final playCard = chooseHeartsCard(legal.playCards.eligibleCards);
        hearts = HeartsCommand(playCard: playCard);
        print('Turn $turn: plays a card.');
      } else {
        throw StateError('unexpected legal action ${legal.whichAction()}');
      }
      final played = await actor!.applyCommand(
        ApplyCommandRequest(
          sessionId: sessionId,
          requestId: newRequestId(),
          expectedStateVersion: view.stateVersion,
          authorityEpoch: view.authorityEpoch,
          expectedTurnToken: Int64.ZERO,
          act: TurnCommand(handId: handId, hearts: hearts),
        ),
      );
      assert(played.hasSession(), 'ApplyCommand returned no session');
      ownerView = actor == alice ? played.session : await readSession(alice);
    }
    assert(
      !ownerView.activeHand.hasActingMemberId(),
      'the hand must finish after 56 moves',
    );
    print('Played 56 moves; the hand is finished.');

    final endResponse = await alice.endHand(
      sessionId,
      options: ApplyOptions(
        expectedStateVersion: ownerView.stateVersion,
        authorityEpoch: ownerView.authorityEpoch,
      ),
    );
    assert(endResponse.hasSession(), 'EndHand returned no session');
    final settled = endResponse.session;
    // Throw (not assert): the documented `dart run` invocation does not
    // enable assertions, so a silent pass here would hide an unsettled hand.
    if (!settled.gameScores.any((score) => score.points != Int64.ZERO)) {
      throw StateError(
        'expected settled Hearts points, saw ${settled.gameScores}',
      );
    }
    print(
      'Settled: ${settled.gameScores.map((score) => score.points).join(', ')}.',
    );

    var sawHandStart = false;
    var reachedSettlement = false;
    final completedCursor = await alice.pollEvents(
      sessionId,
      afterCursor: cursorBeforeHand,
      pollInterval: const Duration(milliseconds: 200),
      timeout: const Duration(seconds: 5),
      onEvent: (event) {
        sawHandStart |= event.whichEvent() == EventView_Event.handStarted;
        reachedSettlement = event.cursor == settled.eventCursor;
        return !reachedSettlement;
      },
    );
    // Throw (not assert): the documented `dart run` invocation does not
    // enable assertions, so a poll that times out before settlement must
    // fail loudly instead of printing success.
    if (!sawHandStart || !reachedSettlement) {
      throw StateError(
        'polling must read from the hand start to settlement',
      );
    }
    if (completedCursor != settled.eventCursor) {
      throw StateError(
        'poll completed at $completedCursor, '
        'expected ${settled.eventCursor}',
      );
    }
    print('Polled to cursor $completedCursor (settlement reached).');

    print(
      'Hearts starter example passed: '
      'four players joined and settled a full hand.',
    );
  } finally {
    for (final client in clients.values) {
      client.close();
    }
  }
}
