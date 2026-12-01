// Starter example: create a Hearts table and play with a trivial bot (#96).
//
// Run against the in-process server (the interop CI job does exactly this):
//
//   DEKKI_AUTH_MODE=test cargo run --locked -p dekki-service --features test-principal
//   dart run example/hearts_bot.dart
//
// The example uses only the public API: CreateSession, GetRuleCatalog,
// ApplyCommand (select game, start hand) and ReadEvents polling, with the
// trivial bot from lib/src/hearts_bot.dart.
//
// One step is blocked on the server today, and the example asserts the
// blocker instead of pretending it works:
// - joining with a second player answers `unimplemented` until invites land
//   (#60).
// Playing a card is live since the #73 game-flow slice landed, but no cards
// are dealt yet: a hand needs two seated members and the second member
// cannot join until #60, so the hand start is refused and the play below is
// rejected with `invalid_argument` (no hand, so no hand_id). When the hand
// view deals cards, the bot submits its own pick; until then it demonstrates
// the call shape with the canonical opening lead (2 of clubs), which the
// server refuses before validating the play.

import 'dart:io';

import 'package:dekki/dekki.dart';
import 'package:dekki/src/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/src/gen/dekki/card/v1/hearts.pb.dart';
import 'package:fixnum/fixnum.dart';

void expectUnimplemented(Object error, String blocker) {
  assert(error is DekkiException, 'expected a DekkiException, got $error');
  final e = error as DekkiException;
  assert(e.httpStatus == 501, 'expected HTTP 501, got ${e.httpStatus}');
  assert(
    e.code == 'unimplemented',
    'expected code unimplemented, got ${e.code}',
  );
  assert(e.message.contains(blocker), 'expected $blocker in ${e.message}');
  assert(e.errorInfo?.domain == 'dekki.card.v1');
}

void expectInvalidArgument(Object error, String message) {
  assert(error is DekkiException, 'expected a DekkiException, got $error');
  final e = error as DekkiException;
  assert(e.httpStatus == 400, 'expected HTTP 400, got ${e.httpStatus}');
  assert(
    e.code == 'invalid_argument',
    'expected code invalid_argument, got ${e.code}',
  );
  assert(e.message.contains(message), 'expected $message in ${e.message}');
  assert(e.errorInfo?.domain == 'dekki.card.v1');
}

Future<void> main() async {
  final env = Platform.environment;
  final url = Uri.parse(env['DEKKI_URL'] ?? 'http://127.0.0.1:8080');
  final alice = DekkiClient(
    baseUrl: url,
    token: env['DEKKI_TOKEN'] ?? 'test:alice',
  );
  final bob = DekkiClient(
    baseUrl: url,
    token: env['DEKKI_BOB_TOKEN'] ?? 'test:bob',
  );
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
    final sessionId = session.sessionId;
    print('Created session $sessionId.');
    print(
      created.joinCode.isEmpty
          ? 'Join code is empty: invites land with #60.'
          : 'Join code: ${created.joinCode}',
    );

    final selected = await alice.selectGame(
      sessionId,
      heartsRules(),
      options: ApplyOptions(
        expectedStateVersion: session.stateVersion,
        authorityEpoch: session.authorityEpoch,
      ),
    );
    assert(selected.committedStateVersion > session.stateVersion);
    print(
      'Selected Hearts (rules v1, target 100) '
      'at state ${selected.committedStateVersion}.',
    );

    var handStarted = false;
    var handStateVersion = selected.committedStateVersion;
    var handAuthorityEpoch = selected.hasSession()
        ? selected.session.authorityEpoch
        : Int64.ZERO;
    try {
      final started = await alice.startHand(
        sessionId,
        options: ApplyOptions(
          expectedStateVersion: selected.committedStateVersion,
          authorityEpoch: selected.hasSession()
              ? selected.session.authorityEpoch
              : Int64.ZERO,
        ),
      );
      handStarted = true;
      handStateVersion = started.committedStateVersion;
      handAuthorityEpoch = started.hasSession()
          ? started.session.authorityEpoch
          : Int64.ZERO;
      print('Started a hand at state ${started.committedStateVersion}.');
    } on DekkiException catch (e) {
      // A hand needs at least two seated members. The creator is not
      // seated yet (seating landed with #218, but this starter does not
      // seat members), and a second member cannot join until invites land
      // (#60): assert that blocker and continue with the steps that work.
      assert(e.code == 'failed_precondition', 'unexpected code ${e.code}');
      assert(e.message.contains('not enough seated members'), e.message);
      print(
        'Hand start blocked as expected: ${e.message} '
        '(join lands with #60).',
      );
    }

    final firstPage = await alice.readEvents(sessionId);
    final kinds = firstPage.events.map((event) => event.whichEvent()).toList();
    assert(
      kinds.contains(EventView_Event.gameSelected),
      'missing game_selected, saw $kinds',
    );
    if (handStarted) {
      assert(
        kinds.contains(EventView_Event.handStarted),
        'missing hand_started, saw $kinds',
      );
    }
    print('Read ${firstPage.events.length} event(s): $kinds.');

    // Poll until the timeout fires, collecting what the poll delivers.
    final seen = <String>[];
    final lastCursor = await alice.pollEvents(
      sessionId,
      afterCursor: firstPage.nextCursor,
      pollInterval: const Duration(milliseconds: 200),
      timeout: const Duration(milliseconds: 1200),
      onEvent: (event) {
        seen.add('${event.cursor}:${event.whichEvent().name}');
        return true;
      },
    );
    print('Polled to cursor $lastCursor (${seen.length} new event(s)).');

    // Join is blocked on the server until #60: assert the blocker.
    try {
      await bob.joinSession(joinCode: created.joinCode, displayName: 'Bob');
      assert(false, 'JoinSession unexpectedly succeeded');
    } catch (error) {
      expectUnimplemented(error, '#60');
      assert(
        (error as DekkiException).errorInfo?.metadata['method'] ==
            'Unimplemented',
      );
      print('Join blocked as expected: ${(error as DekkiException).message}');
    }

    // Play a card. With no cards dealt yet the bot demonstrates the call
    // with the canonical opening lead; once hands are dealt it plays its
    // own pick. No hand is dealt in this run (the hand start needs a
    // second seated member, blocked on #60), so the server rejects the
    // play: hand_id is required.
    final view = await alice.getSession(sessionId);
    final ownCards = view.hasSession() && view.session.hasActiveHand()
        ? view.session.activeHand.ownCards
        : <Card>[];
    final handId = view.hasSession() && view.session.hasActiveHand()
        ? view.session.activeHand.handId
        : '';
    final playCard = ownCards.isNotEmpty
        ? chooseHeartsCard(ownCards)
        : card(Rank.RANK_TWO, Suit.SUIT_CLUBS);
    print(
      ownCards.isNotEmpty
          ? 'Bot holds ${ownCards.map(formatCard).join(' ')} '
                'and plays ${formatCard(playCard)}.'
          : 'No cards dealt yet (a second member cannot join until #60); '
                'demonstrating the play call with 2♣.',
    );
    try {
      await alice.applyCommand(
        ApplyCommandRequest(
          sessionId: sessionId,
          requestId: newRequestId(),
          expectedStateVersion: handStateVersion,
          authorityEpoch: handAuthorityEpoch,
          expectedTurnToken: Int64.ZERO,
          act: TurnCommand(
            handId: handId,
            hearts: HeartsCommand(playCard: playCard),
          ),
        ),
      );
      assert(false, 'playing a card unexpectedly succeeded');
    } catch (error) {
      expectInvalidArgument(error, 'hand_id is required');
      assert(
        (error as DekkiException).errorInfo?.metadata['method'] ==
            'ApplyCommand',
      );
      print(
        'Card play rejected as expected: ${(error as DekkiException).message}',
      );
    }

    print(
      'Hearts starter example passed '
      '(lifecycle live; join blocked, play rejected without a hand, see above).',
    );
  } finally {
    alice.close();
    bob.close();
  }
}
