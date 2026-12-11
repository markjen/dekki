/// Hearts exit, automated slice (#110): four clients play a full
/// Hearts hand against a local server in CI.
///
/// The local server is the embedded host (the `dekki_host` plugin,
/// SQLite-backed in its data directory), the same harness as
/// `embedded_host_test.dart`. Four paired clients create and join one
/// table, select Hearts, take seats 1-4, and play the hand to
/// completion from the server's legal actions: four passes of three
/// cards, then thirteen tricks of four cards. Ending the hand
/// settles it: the seat with the lowest hand score (fewest points
/// taken; a moon-shooter scores -26) is credited one run point.
///
/// Hidden-card boundary: every decision is made from the acting
/// client's own `GetSession` projection only — its `ownCards` and the
/// `legalActions` the server offers that viewer. No client reads
/// another seat's cards; the only cross-client checks are that the
/// four dealt hands are disjoint (no card dealt twice or leaked into
/// two views) and that all four settled views agree on the scores.
///
/// Run on an emulator or simulator from `app/`:
///
/// ```sh
/// flutter test integration_test/hearts_full_hand_test.dart
/// ```
///
/// The mobile-native workflow runs this on the Android emulator and
/// the iOS simulator alongside `embedded_host_test.dart`. The manual
/// mixed-device run (#110) is separate and remains open.
library;

import 'dart:convert';
import 'dart:io' show Directory, HttpClient;

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki_host/dekki_host.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';
import 'package:integration_test/integration_test.dart';
import 'package:protobuf/protobuf.dart' show GeneratedMessage;

/// A non-200 Connect response: the HTTP status and the decoded error
/// body, so a failure names the server's refusal.
final class _ConnectError implements Exception {
  _ConnectError(this.status, this.body);

  final int status;

  final String body;

  @override
  String toString() => '_ConnectError($status): $body';
}

/// A test-only HTTPS client for one embedded host: the host's
/// certificate is self-signed, so the client accepts it on loopback.
/// Fingerprint pinning of the host identity is covered by
/// `embedded_host_test.dart`, not repeated here.
final class _HostClient {
  final http.Client _client = IOClient(
    HttpClient()..badCertificateCallback = (_, _, _) => true,
  );

  void close() => _client.close();

  Future<String> pair(Uri base, String code, String subject) async {
    final response = await _client.post(
      base.resolve('/local/v1/pair'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode(<String, String>{'code': code, 'subject': subject}),
    );
    if (response.statusCode != 200) {
      throw _ConnectError(response.statusCode, response.body);
    }
    final body = jsonDecode(response.body);
    final credential = (body as Map<String, Object?>)['credential'];
    return credential! as String;
  }

  Future<T> rpc<T extends GeneratedMessage>(
    Uri base,
    String credential,
    String method,
    GeneratedMessage request,
    T Function(List<int> bytes) decode,
  ) async {
    final response = await _client.post(
      base.resolve('/dekki.card.v1.CardTableService/$method'),
      headers: {
        'Content-Type': 'application/proto',
        'Connect-Protocol-Version': '1',
        'Authorization': 'Bearer $credential',
      },
      body: request.writeToBuffer(),
    );
    if (response.statusCode != 200) {
      throw _ConnectError(response.statusCode, response.body);
    }
    return decode(response.bodyBytes);
  }
}

String _requestId(int n) {
  final hex = n.toRadixString(16).padLeft(32, '0');
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-'
      '${hex.substring(20, 32)}';
}

/// Penalty points a card is worth in Hearts: hearts 1, queen of
/// spades 13 (mirrors `clients/dart` `heartsPoints`).
int _points(Card card) {
  if (card.suit == Suit.SUIT_HEARTS) {
    return 1;
  }
  if (card.suit == Suit.SUIT_SPADES && card.rank == Rank.RANK_QUEEN) {
    return 13;
  }
  return 0;
}

/// Pick a legal card to play: the lowest card that scores no points,
/// else the lowest card. The server's `eligibleCards` already encode
/// follow-suit and first-trick rules, so any choice from that list is
/// legal; this only keeps the bot's play sane.
Card _chooseCard(List<Card> eligible) {
  final sorted = List<Card>.of(eligible)
    ..sort((a, b) => a.rank.value.compareTo(b.rank.value));
  return sorted.firstWhere(
    (card) => _points(card) == 0,
    orElse: () => sorted.first,
  );
}

String _cardKey(Card card) => '${card.suit.value}:${card.rank.value}';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('four clients play a full Hearts hand on the embedded host', (
    _,
  ) async {
    final dir = Directory.systemTemp.createTempSync('dekki_hearts_hand_');
    final client = _HostClient();
    final host = DekkiHost();
    HostSession? session;
    try {
      session = await host.start(dataDir: dir.path);
      expect(session.port, greaterThan(0));
      final base = Uri.parse('https://127.0.0.1:${session.port}');

      // Four distinct paired clients: Alice creates the table, the
      // other three join with her invite code.
      const names = ['Alice', 'Bob', 'Carol', 'Dave'];
      final credentials = <String, String>{};
      for (final name in names) {
        credentials[name] = await client.pair(
          base,
          session.localCode,
          name.toLowerCase(),
        );
      }
      expect(credentials.values.toSet(), hasLength(4));

      var nextRequest = 0;
      late final String sessionId;
      Future<SessionView> view(String credential) async {
        final response = await client.rpc<GetSessionResponse>(
          base,
          credential,
          'GetSession',
          GetSessionRequest()..sessionId = sessionId,
          GetSessionResponse.fromBuffer,
        );
        return response.session;
      }

      final created = await client.rpc<CreateSessionResponse>(
        base,
        credentials['Alice']!,
        'CreateSession',
        CreateSessionRequest()
          ..requestId = _requestId(++nextRequest)
          ..title = 'Hearts exit'
          ..displayName = 'Alice',
        CreateSessionResponse.fromBuffer,
      );
      sessionId = created.session.sessionId;
      expect(sessionId, isNotEmpty);
      expect(created.joinCode, isNotEmpty);
      // Member id -> that member's credential, in join order.
      final players = <String, String>{
        created.session.viewerMemberId: credentials['Alice']!,
      };
      for (final name in names.skip(1)) {
        final joined = await client.rpc<JoinSessionResponse>(
          base,
          credentials[name]!,
          'JoinSession',
          JoinSessionRequest()
            ..requestId = _requestId(++nextRequest)
            ..joinCode = created.joinCode
            ..displayName = name,
          JoinSessionResponse.fromBuffer,
        );
        expect(joined.session.sessionId, sessionId);
        players[joined.session.viewerMemberId] = credentials[name]!;
      }
      expect(players, hasLength(4));

      Future<SessionView> send(
        String credential,
        ApplyCommandRequest request,
      ) async {
        final current = await view(credential);
        final response = await client.rpc<ApplyCommandResponse>(
          base,
          credential,
          'ApplyCommand',
          request
            ..sessionId = sessionId
            ..requestId = _requestId(++nextRequest)
            ..expectedStateVersion = current.stateVersion
            ..authorityEpoch = current.authorityEpoch
            ..expectedTurnToken = Int64.ZERO,
          ApplyCommandResponse.fromBuffer,
        );
        return response.session;
      }

      final alice = credentials['Alice']!;
      var ownerView = await send(
        alice,
        ApplyCommandRequest()
          ..selectGame = (GameRules()
            ..game = Game.GAME_HEARTS
            ..rulesVersion = '1'
            ..hearts = (HeartsRules()..targetScore = 100)),
      );
      expect(ownerView.selectedRules.game, Game.GAME_HEARTS);

      // Seat every member in join order: Alice 1, Bob 2, Carol 3,
      // Dave 4. A member already in its seat is left alone.
      var seatNumber = 0;
      for (final memberId in players.keys) {
        seatNumber++;
        final seated = ownerView.members
            .where((member) => member.memberId == memberId)
            .firstOrNull
            ?.seatNumber;
        if (seated != seatNumber) {
          ownerView = await send(
            alice,
            ApplyCommandRequest()
              ..setSeat = (SeatChange()
                ..memberId = memberId
                ..seatNumber = seatNumber),
          );
        }
      }
      expect(
        ownerView.members.map((member) => member.seatNumber).toSet(),
        <int>{1, 2, 3, 4},
      );

      ownerView = await send(alice, ApplyCommandRequest()..startHand = Empty());
      expect(ownerView.hasActiveHand(), isTrue);
      final handId = ownerView.activeHand.handId;
      expect(handId, isNotEmpty);

      // The deal: each viewer sees exactly its own thirteen cards,
      // and no card appears in two views.
      final dealt = <String>{};
      for (final credential in players.values) {
        final dealtView = await view(credential);
        final own = dealtView.activeHand.ownCards;
        expect(own, hasLength(13));
        for (final card in own) {
          expect(
            dealt.add(_cardKey(card)),
            isTrue,
            reason: 'card ${_cardKey(card)} dealt to two viewers',
          );
        }
      }
      expect(dealt, hasLength(52));

      // Four passes of three cards, then thirteen tricks of four
      // cards: 56 moves, each decided from the acting client's own
      // projection and the legal actions offered to that viewer.
      final seatByMember = <String, int>{
        for (final member in ownerView.members)
          member.memberId: member.seatNumber,
      };
      var passes = 0;
      var plays = 0;
      // Every card played to a trick is public, so the hand score
      // can be reconstructed from the plays alone and checked
      // against the settlement below.
      final played = <(int, Card)>[];
      while (ownerView.activeHand.hasActingMemberId()) {
        expect(
          passes + plays,
          lessThan(56),
          reason: 'hand did not finish after 56 moves',
        );
        final actorId = ownerView.activeHand.actingMemberId;
        final actor = players[actorId];
        expect(actor, isNotNull, reason: 'acting member is not a player');
        final actorView = await view(actor!);
        final hand = actorView.activeHand;
        expect(hand.handId, handId);
        expect(hand.actingMemberId, actorId);
        expect(
          hand.legalActions,
          isNotEmpty,
          reason: 'acting member has no legal action',
        );
        final legal = hand.legalActions.first;
        final HeartsCommand hearts;
        if (legal.hasPassCards()) {
          final selection = legal.passCards;
          expect(selection.minCards, 3);
          expect(selection.maxCards, 3);
          final passed = selection.eligibleCards
              .take(selection.minCards)
              .toList();
          expect(passed, hasLength(3));
          // Eligible cards must come from the viewer's own hand.
          final ownKeys = hand.ownCards.map(_cardKey).toSet();
          for (final card in passed) {
            expect(ownKeys, contains(_cardKey(card)));
          }
          hearts = HeartsCommand(passCards: CardList(cards: passed));
          passes++;
        } else if (legal.hasPlayCards()) {
          final eligible = legal.playCards.eligibleCards;
          expect(eligible, isNotEmpty);
          final ownKeys = hand.ownCards.map(_cardKey).toSet();
          for (final card in eligible) {
            expect(ownKeys, contains(_cardKey(card)));
          }
          final card = _chooseCard(eligible);
          hearts = HeartsCommand(playCard: card);
          played.add((seatByMember[actorId]!, card));
          plays++;
        } else {
          fail('unexpected legal action ${legal.whichAction()}');
        }
        await send(
          actor,
          ApplyCommandRequest()
            ..act = (TurnCommand()
              ..handId = handId
              ..hearts = hearts),
        );
        ownerView = await view(alice);
      }
      expect(passes, 4);
      expect(plays, 52);

      expect(ownerView.activeHand.stage, 'complete');
      for (final credential in players.values) {
        final completeView = await view(credential);
        expect(completeView.activeHand.ownCards, isEmpty);
      }

      // Reconstruct the hand scores from the public plays: each
      // trick goes to the highest card of the led suit, hearts are
      // 1 point and the queen of spades 13, so a normal hand sums
      // to 26; taking all 26 shoots the moon (-26, others 0)
      // (docs/rules/hearts.md).
      expect(played, hasLength(52));
      expect(played.map((play) => _cardKey(play.$2)).toSet(), hasLength(52));
      final taken = List<int>.filled(4, 0);
      for (var trick = 0; trick < 13; trick++) {
        final cards = played.sublist(trick * 4, trick * 4 + 4);
        expect(cards.map((play) => play.$1).toSet(), <int>{1, 2, 3, 4});
        final ledSuit = cards.first.$2.suit;
        var winner = cards.first;
        for (final play in cards.skip(1)) {
          if (play.$2.suit == ledSuit &&
              play.$2.rank.value > winner.$2.rank.value) {
            winner = play;
          }
        }
        taken[winner.$1 - 1] += cards.fold<int>(
          0,
          (sum, play) => sum + _points(play.$2),
        );
      }
      expect(taken.fold<int>(0, (sum, points) => sum + points), 26);
      final handScores = taken.contains(26)
          ? [for (final points in taken) points == 26 ? -26 : 0]
          : taken;
      // The hand winner is the lowest hand score, ties to the
      // lowest seat (the service's run-point rule).
      var winningSeat = 1;
      for (var seat = 2; seat <= 4; seat++) {
        if (handScores[seat - 1] < handScores[winningSeat - 1]) {
          winningSeat = seat;
        }
      }
      final winningMember = seatByMember.entries
          .firstWhere((entry) => entry.value == winningSeat)
          .key;

      // Ending the hand settles it: exactly the hand winner is
      // credited one run point, everyone else stays at zero.
      final settled = await send(
        alice,
        ApplyCommandRequest()..endHand = Empty(),
      );
      expect(settled.phase, Phase.PHASE_BETWEEN_HANDS);
      expect(settled.gameScores, hasLength(4));
      final pointsByMember = <String, int>{};
      for (final score in settled.gameScores) {
        expect(score.memberIds, hasLength(1));
        pointsByMember[score.memberIds.single] = score.points.toInt();
      }
      expect(pointsByMember, <String, int>{
        for (final memberId in players.keys)
          memberId: memberId == winningMember ? 1 : 0,
      });

      // Every client's settled view agrees on the scores.
      for (final credential in players.values) {
        final settledView = await view(credential);
        expect(settledView.phase, Phase.PHASE_BETWEEN_HANDS);
        final seen = <String, int>{
          for (final score in settledView.gameScores)
            score.memberIds.single: score.points.toInt(),
        };
        expect(seen, pointsByMember);
      }
    } finally {
      client.close();
      if (session != null) {
        await session.stop();
      }
      if (dir.existsSync()) {
        dir.deleteSync(recursive: true);
      }
    }
  }, timeout: const Timeout(Duration(minutes: 2)));
}
