import 'package:dekki/dekki.dart';
import 'package:fixnum/fixnum.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:test/test.dart';

class _PagedClient extends DekkiClient {
  _PagedClient() : super(baseUrl: Uri.parse('http://localhost'));

  @override
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) async {
    final events = [21, 22, 23]
        .map(Int64.new)
        .where((cursor) => cursor > (afterCursor ?? Int64.ZERO))
        .map((cursor) => EventView(cursor: cursor));
    return ReadEventsResponse(events: events, nextCursor: Int64(23));
  }
}

class _SlowPageClient extends DekkiClient {
  _SlowPageClient() : super(baseUrl: Uri.parse('http://localhost'));

  int reads = 0;

  @override
  Future<ReadEventsResponse> readEvents(
    String sessionId, {
    Int64? afterCursor,
    int limit = 100,
  }) async {
    expect(++reads, 1, reason: 'The timeout should prevent another read');
    await Future<void>.delayed(const Duration(milliseconds: 120));
    return ReadEventsResponse(
      events: [EventView(cursor: Int64(21))],
      nextCursor: Int64(21),
      hasMore: true,
    );
  }
}

void main() {
  test('pollEvents resumes with the next undelivered event', () async {
    final client = _PagedClient();
    addTearDown(client.close);
    final seen = <Int64>[];
    final stoppedAt = await client.pollEvents(
      'session',
      afterCursor: Int64(20),
      onEvent: (event) {
        seen.add(event.cursor);
        return false;
      },
    );
    expect(stoppedAt, Int64(21));

    final finishedAt = await client.pollEvents(
      'session',
      afterCursor: stoppedAt,
      onEvent: (event) {
        seen.add(event.cursor);
        return event.cursor < Int64(23);
      },
    );
    expect(seen, [Int64(21), Int64(22), Int64(23)]);
    expect(finishedAt, Int64(23));
  });

  test('an expired poll timeout returns the starting cursor', () async {
    final client = _SlowPageClient();
    addTearDown(client.close);
    final cursor = await client.pollEvents(
      'session',
      afterCursor: Int64(20),
      timeout: Duration.zero,
      onEvent: (_) => fail('Unexpected event after the timeout'),
    );
    expect(client.reads, 0);
    expect(cursor, Int64(20));
  });

  test(
    'pollEvents delivers an in-flight page and stops before reading more',
    () async {
      final client = _SlowPageClient();
      addTearDown(client.close);
      final seen = <Int64>[];
      final cursor = await client.pollEvents(
        'session',
        afterCursor: Int64(20),
        timeout: const Duration(milliseconds: 100),
        onEvent: (event) {
          seen.add(event.cursor);
          return true;
        },
      );
      expect(client.reads, 1);
      expect(seen, [Int64(21)]);
      expect(cursor, Int64(21));
    },
  );

  test(
    'setReady, setSeat, act, endHand, leaveSession, rotateInvite, archive, restore, resetChips, moveDeal, setDefaultStack, removeMember, adjustStack and bulkAdjustStack send the same commands as the TS helpers',
    () async {
      final sent = <({Uri url, ApplyCommandRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test:alice',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: ApplyCommandRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            ApplyCommandResponse().writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      await client.setReady(
        'table',
        true,
        options: ApplyOptions(
          requestId: 'ready-request',
          expectedStateVersion: Int64(6),
          authorityEpoch: Int64(3),
        ),
      );
      await client.setReady('table', false);
      await client.setSeat(
        'table',
        'member-2',
        2,
        options: ApplyOptions(
          requestId: 'seat-request',
          expectedStateVersion: Int64(7),
          authorityEpoch: Int64(3),
        ),
      );
      await client.setSeat('table', 'member-2', null);
      await client.act(
        'table',
        TurnCommand(
          handId: 'hand-1',
          hearts: HeartsCommand(playCard: card(Rank.RANK_TWO, Suit.SUIT_CLUBS)),
        ),
        options: ApplyOptions(
          requestId: 'act-request',
          expectedStateVersion: Int64(8),
          authorityEpoch: Int64(3),
          expectedTurnToken: Int64(5),
        ),
      );
      await client.act(
        'table',
        TurnCommand(
          handId: 'hand-1',
          hearts: HeartsCommand(
            playCard: card(Rank.RANK_THREE, Suit.SUIT_CLUBS),
          ),
        ),
      );
      await client.endHand(
        'table',
        options: ApplyOptions(
          requestId: 'settle-request',
          expectedStateVersion: Int64(9),
        ),
      );

      await client.leaveSession(
        'table',
        options: ApplyOptions(
          requestId: 'leave-request',
          expectedStateVersion: Int64(10),
          authorityEpoch: Int64(3),
        ),
      );
      await client.leaveSession('table');
      await client.rotateInvite(
        'table',
        options: ApplyOptions(
          requestId: 'rotate-request',
          expectedStateVersion: Int64(11),
          authorityEpoch: Int64(3),
        ),
      );
      await client.rotateInvite('table');
      await client.archive(
        'table',
        options: ApplyOptions(
          requestId: 'archive-request',
          expectedStateVersion: Int64(12),
          authorityEpoch: Int64(3),
        ),
      );
      await client.archive('table');
      await client.restore(
        'table',
        options: ApplyOptions(
          requestId: 'restore-request',
          expectedStateVersion: Int64(12),
          authorityEpoch: Int64(3),
        ),
      );
      await client.restore('table');
      await client.resetChips(
        'table',
        options: ApplyOptions(
          requestId: 'reset-chips-request',
          expectedStateVersion: Int64(12),
          authorityEpoch: Int64(3),
        ),
      );
      await client.resetChips('table');
      await client.moveDeal(
        'table',
        3,
        options: ApplyOptions(
          requestId: 'move-deal-request',
          expectedStateVersion: Int64(13),
          authorityEpoch: Int64(3),
        ),
      );
      await client.moveDeal('table', 1);
      await client.setDefaultStack(
        'table',
        Int64(1000),
        options: ApplyOptions(
          requestId: 'set-default-stack-request',
          expectedStateVersion: Int64(14),
          authorityEpoch: Int64(3),
        ),
      );
      await client.setDefaultStack('table', Int64(500));
      await client.removeMember(
        'table',
        'member-3',
        options: ApplyOptions(
          requestId: 'remove-member-request',
          expectedStateVersion: Int64(15),
          authorityEpoch: Int64(3),
        ),
      );
      await client.removeMember('table', 'member-4');
      await client.adjustStack(
        'table',
        'member-5',
        Int64(250),
        'rebuy',
        AdjustKind.ADJUST_KIND_GRANT,
        options: ApplyOptions(
          requestId: 'adjust-stack-request',
          expectedStateVersion: Int64(16),
          authorityEpoch: Int64(3),
        ),
      );
      await client.adjustStack(
        'table',
        'member-6',
        Int64(-100),
        'correction',
        AdjustKind.ADJUST_KIND_CORRECTION,
      );
      await client.bulkAdjustStack(
        'table',
        [
          AdjustStack(
            memberId: 'member-5',
            delta: Int64(250),
            reason: 'rebuy',
            kind: AdjustKind.ADJUST_KIND_GRANT,
          ),
          AdjustStack(
            memberId: 'member-6',
            delta: Int64(-50),
            reason: 'rake fix',
            kind: AdjustKind.ADJUST_KIND_REMOVAL,
          ),
        ],
        options: ApplyOptions(
          requestId: 'bulk-adjust-stack-request',
          expectedStateVersion: Int64(17),
          authorityEpoch: Int64(3),
        ),
      );
      await client.bulkAdjustStack('table', [
        AdjustStack(
          memberId: 'member-7',
          delta: Int64(100),
          reason: 'correction',
          kind: AdjustKind.ADJUST_KIND_CORRECTION,
        ),
      ]);

      expect(sent, hasLength(27));
      for (final entry in sent) {
        expect(
          entry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/ApplyCommand',
        );
      }
      final readied = sent[0].request;
      expect(readied.sessionId, 'table');
      expect(readied.requestId, 'ready-request');
      expect(readied.expectedStateVersion, Int64(6));
      expect(readied.authorityEpoch, Int64(3));
      expect(readied.whichCommand(), ApplyCommandRequest_Command.setReady);
      expect(readied.setReady.ready, isTrue);

      // Clearing readiness sends ready=false (not an omitted command),
      // with a generated request ID.
      final unreadied = sent[1].request;
      expect(unreadied.whichCommand(), ApplyCommandRequest_Command.setReady);
      expect(unreadied.setReady.ready, isFalse);
      expect(unreadied.requestId, isNotEmpty);

      final seated = sent[2].request;
      expect(seated.sessionId, 'table');
      expect(seated.requestId, 'seat-request');
      expect(seated.expectedStateVersion, Int64(7));
      expect(seated.authorityEpoch, Int64(3));
      expect(seated.whichCommand(), ApplyCommandRequest_Command.setSeat);
      expect(seated.setSeat.memberId, 'member-2');
      expect(seated.setSeat.hasSeatNumber(), isTrue);
      expect(seated.setSeat.seatNumber, 2);

      // A null seat number moves the member back to the rail: the proto
      // field is omitted, and an omitted request ID is generated rather
      // than sent empty.
      final railed = sent[3].request;
      expect(railed.whichCommand(), ApplyCommandRequest_Command.setSeat);
      expect(railed.setSeat.memberId, 'member-2');
      expect(railed.setSeat.hasSeatNumber(), isFalse);
      expect(railed.requestId, isNotEmpty);
      expect(railed.expectedStateVersion, Int64.ZERO);
      expect(railed.authorityEpoch, Int64.ZERO);

      // A turn action carries its hand and per-game slot; the turn token
      // is passed through for a timeout action and defaults to 0 (no
      // check) for ordinary play, with a generated request ID.
      final acted = sent[4].request;
      expect(acted.sessionId, 'table');
      expect(acted.requestId, 'act-request');
      expect(acted.expectedStateVersion, Int64(8));
      expect(acted.authorityEpoch, Int64(3));
      expect(acted.expectedTurnToken, Int64(5));
      expect(acted.whichCommand(), ApplyCommandRequest_Command.act);
      expect(acted.act.handId, 'hand-1');
      expect(acted.act.hearts.playCard.rank, Rank.RANK_TWO);
      expect(acted.act.hearts.playCard.suit, Suit.SUIT_CLUBS);

      final ordinary = sent[5].request;
      expect(ordinary.whichCommand(), ApplyCommandRequest_Command.act);
      expect(ordinary.requestId, isNotEmpty);
      expect(ordinary.expectedTurnToken, Int64.ZERO);
      expect(ordinary.act.hearts.playCard.rank, Rank.RANK_THREE);

      final settled = sent[6].request;
      expect(settled.requestId, 'settle-request');
      expect(settled.expectedStateVersion, Int64(9));
      expect(settled.whichCommand(), ApplyCommandRequest_Command.endHand);

      final left = sent[7].request;
      expect(left.sessionId, 'table');
      expect(left.requestId, 'leave-request');
      expect(left.expectedStateVersion, Int64(10));
      expect(left.authorityEpoch, Int64(3));
      expect(left.whichCommand(), ApplyCommandRequest_Command.leaveSession);
      expect(left.hasLeaveSession(), isTrue);

      // Default options still send the leave command, with a generated
      // request ID rather than an empty one.
      final leftDefault = sent[8].request;
      expect(
        leftDefault.whichCommand(),
        ApplyCommandRequest_Command.leaveSession,
      );
      expect(leftDefault.requestId, isNotEmpty);
      expect(leftDefault.expectedStateVersion, Int64.ZERO);

      final rotated = sent[9].request;
      expect(rotated.sessionId, 'table');
      expect(rotated.requestId, 'rotate-request');
      expect(rotated.expectedStateVersion, Int64(11));
      expect(rotated.authorityEpoch, Int64(3));
      expect(rotated.whichCommand(), ApplyCommandRequest_Command.rotateInvite);
      expect(rotated.hasRotateInvite(), isTrue);

      // Default options still send the rotate command, with a generated
      // request ID rather than an empty one.
      final rotatedDefault = sent[10].request;
      expect(
        rotatedDefault.whichCommand(),
        ApplyCommandRequest_Command.rotateInvite,
      );
      expect(rotatedDefault.requestId, isNotEmpty);
      expect(rotatedDefault.expectedStateVersion, Int64.ZERO);

      final archived = sent[11].request;
      expect(archived.sessionId, 'table');
      expect(archived.requestId, 'archive-request');
      expect(archived.expectedStateVersion, Int64(12));
      expect(archived.authorityEpoch, Int64(3));
      expect(archived.whichCommand(), ApplyCommandRequest_Command.archive);
      expect(archived.hasArchive(), isTrue);

      // Default options still send the archive command, with a generated
      // request ID rather than an empty one.
      final archivedDefault = sent[12].request;
      expect(
        archivedDefault.whichCommand(),
        ApplyCommandRequest_Command.archive,
      );
      expect(archivedDefault.requestId, isNotEmpty);
      expect(archivedDefault.expectedStateVersion, Int64.ZERO);

      final restored = sent[13].request;
      expect(restored.sessionId, 'table');
      expect(restored.requestId, 'restore-request');
      expect(restored.expectedStateVersion, Int64(12));
      expect(restored.authorityEpoch, Int64(3));
      expect(restored.whichCommand(), ApplyCommandRequest_Command.restore);
      expect(restored.hasRestore(), isTrue);

      // Default options still send the restore command, with a generated
      // request ID rather than an empty one.
      final restoredDefault = sent[14].request;
      expect(
        restoredDefault.whichCommand(),
        ApplyCommandRequest_Command.restore,
      );
      expect(restoredDefault.requestId, isNotEmpty);
      expect(restoredDefault.expectedStateVersion, Int64.ZERO);

      final reset = sent[15].request;
      expect(reset.sessionId, 'table');
      expect(reset.requestId, 'reset-chips-request');
      expect(reset.expectedStateVersion, Int64(12));
      expect(reset.authorityEpoch, Int64(3));
      expect(reset.whichCommand(), ApplyCommandRequest_Command.resetChips);
      expect(reset.hasResetChips(), isTrue);

      // Default options still send the resetChips command, with a generated
      // request ID rather than an empty one.
      final resetDefault = sent[16].request;
      expect(
        resetDefault.whichCommand(),
        ApplyCommandRequest_Command.resetChips,
      );
      expect(resetDefault.requestId, isNotEmpty);
      expect(resetDefault.expectedStateVersion, Int64.ZERO);

      final moved = sent[17].request;
      expect(moved.sessionId, 'table');
      expect(moved.requestId, 'move-deal-request');
      expect(moved.expectedStateVersion, Int64(13));
      expect(moved.authorityEpoch, Int64(3));
      expect(moved.whichCommand(), ApplyCommandRequest_Command.moveDeal);
      expect(moved.hasMoveDeal(), isTrue);
      expect(moved.moveDeal.seatNumber, 3);

      // Default options still send the moveDeal command, with a generated
      // request ID rather than an empty one.
      final movedDefault = sent[18].request;
      expect(
        movedDefault.whichCommand(),
        ApplyCommandRequest_Command.moveDeal,
      );
      expect(movedDefault.moveDeal.seatNumber, 1);
      expect(movedDefault.requestId, isNotEmpty);
      expect(movedDefault.expectedStateVersion, Int64.ZERO);

      final defaulted = sent[19].request;
      expect(defaulted.sessionId, 'table');
      expect(defaulted.requestId, 'set-default-stack-request');
      expect(defaulted.expectedStateVersion, Int64(14));
      expect(defaulted.authorityEpoch, Int64(3));
      expect(
        defaulted.whichCommand(),
        ApplyCommandRequest_Command.setDefaultStack,
      );
      expect(defaulted.setDefaultStack, Int64(1000));

      // Default options still send the setDefaultStack command, with a
      // generated request ID rather than an empty one.
      final defaultedDefault = sent[20].request;
      expect(
        defaultedDefault.whichCommand(),
        ApplyCommandRequest_Command.setDefaultStack,
      );
      expect(defaultedDefault.setDefaultStack, Int64(500));
      expect(defaultedDefault.requestId, isNotEmpty);
      expect(defaultedDefault.expectedStateVersion, Int64.ZERO);

      final removed = sent[21].request;
      expect(removed.sessionId, 'table');
      expect(removed.requestId, 'remove-member-request');
      expect(removed.expectedStateVersion, Int64(15));
      expect(removed.authorityEpoch, Int64(3));
      expect(
        removed.whichCommand(),
        ApplyCommandRequest_Command.removeMember,
      );
      expect(removed.hasRemoveMember(), isTrue);
      expect(removed.removeMember.memberId, 'member-3');

      // Default options still send the removeMember command, with a
      // generated request ID rather than an empty one.
      final removedDefault = sent[22].request;
      expect(
        removedDefault.whichCommand(),
        ApplyCommandRequest_Command.removeMember,
      );
      expect(removedDefault.removeMember.memberId, 'member-4');
      expect(removedDefault.requestId, isNotEmpty);
      expect(removedDefault.expectedStateVersion, Int64.ZERO);

      final adjusted = sent[23].request;
      expect(adjusted.sessionId, 'table');
      expect(adjusted.requestId, 'adjust-stack-request');
      expect(adjusted.expectedStateVersion, Int64(16));
      expect(adjusted.authorityEpoch, Int64(3));
      expect(
        adjusted.whichCommand(),
        ApplyCommandRequest_Command.adjustStack,
      );
      expect(adjusted.hasAdjustStack(), isTrue);
      expect(adjusted.adjustStack.memberId, 'member-5');
      expect(adjusted.adjustStack.delta, Int64(250));
      expect(adjusted.adjustStack.reason, 'rebuy');
      expect(adjusted.adjustStack.kind, AdjustKind.ADJUST_KIND_GRANT);

      // Default options still send the adjustStack command, with a
      // generated request ID rather than an empty one.
      final adjustedDefault = sent[24].request;
      expect(
        adjustedDefault.whichCommand(),
        ApplyCommandRequest_Command.adjustStack,
      );
      expect(adjustedDefault.adjustStack.memberId, 'member-6');
      expect(adjustedDefault.adjustStack.delta, Int64(-100));
      expect(adjustedDefault.adjustStack.reason, 'correction');
      expect(
        adjustedDefault.adjustStack.kind,
        AdjustKind.ADJUST_KIND_CORRECTION,
      );
      expect(adjustedDefault.requestId, isNotEmpty);
      expect(adjustedDefault.expectedStateVersion, Int64.ZERO);

      final bulkAdjusted = sent[25].request;
      expect(bulkAdjusted.sessionId, 'table');
      expect(bulkAdjusted.requestId, 'bulk-adjust-stack-request');
      expect(bulkAdjusted.expectedStateVersion, Int64(17));
      expect(bulkAdjusted.authorityEpoch, Int64(3));
      expect(
        bulkAdjusted.whichCommand(),
        ApplyCommandRequest_Command.bulkAdjustStack,
      );
      expect(bulkAdjusted.hasBulkAdjustStack(), isTrue);
      expect(bulkAdjusted.bulkAdjustStack.adjustments, hasLength(2));
      final grant = bulkAdjusted.bulkAdjustStack.adjustments[0];
      expect(grant.memberId, 'member-5');
      expect(grant.delta, Int64(250));
      expect(grant.reason, 'rebuy');
      expect(grant.kind, AdjustKind.ADJUST_KIND_GRANT);
      final removal = bulkAdjusted.bulkAdjustStack.adjustments[1];
      expect(removal.memberId, 'member-6');
      expect(removal.delta, Int64(-50));
      expect(removal.reason, 'rake fix');
      expect(removal.kind, AdjustKind.ADJUST_KIND_REMOVAL);

      // Default options still send the bulkAdjustStack command, with a
      // generated request ID rather than an empty one.
      final bulkAdjustedDefault = sent[26].request;
      expect(
        bulkAdjustedDefault.whichCommand(),
        ApplyCommandRequest_Command.bulkAdjustStack,
      );
      expect(bulkAdjustedDefault.bulkAdjustStack.adjustments, hasLength(1));
      final only = bulkAdjustedDefault.bulkAdjustStack.adjustments.single;
      expect(only.memberId, 'member-7');
      expect(only.delta, Int64(100));
      expect(only.reason, 'correction');
      expect(only.kind, AdjustKind.ADJUST_KIND_CORRECTION);
      expect(bulkAdjustedDefault.requestId, isNotEmpty);
      expect(bulkAdjustedDefault.expectedStateVersion, Int64.ZERO);
    },
  );

  test(
    'listMySessions pages the caller sessions like the TS helper',
    () async {
      final sent = <({Uri url, ListMySessionsRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test:alice',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: ListMySessionsRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            ListMySessionsResponse(
              sessions: [
                SessionSummary(
                  sessionId: 'table-1',
                  title: 'Friday Hearts',
                  phase: Phase.PHASE_BETWEEN_HANDS,
                  updatedAtUnixMs: Int64(1234),
                ),
              ],
              nextPageToken: 'next-page',
            ).writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final page = await client.listMySessions(
        pageToken: 'page-2',
        pageSize: 2,
      );
      expect(page.sessions, hasLength(1));
      final summary = page.sessions.single;
      expect(summary.sessionId, 'table-1');
      expect(summary.title, 'Friday Hearts');
      expect(summary.phase, Phase.PHASE_BETWEEN_HANDS);
      expect(summary.updatedAtUnixMs, Int64(1234));
      expect(page.nextPageToken, 'next-page');

      // Default options read the first page at the default size.
      await client.listMySessions();

      expect(sent, hasLength(2));
      for (final entry in sent) {
        expect(
          entry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/ListMySessions',
        );
      }
      expect(sent[0].request.pageToken, 'page-2');
      expect(sent[0].request.pageSize, 2);
      expect(sent[1].request.pageToken, isEmpty);
      expect(sent[1].request.pageSize, 50);
    },
  );

  test(
    'listHands pages a session hands like the TS helper',
    () async {
      final sent = <({Uri url, ListHandsRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test-token',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: ListHandsRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            ListHandsResponse(
              hands: [
                HandSummary(
                  handId: 'hand-9',
                  handNumber: Int64(9),
                  outcome: HandOutcome.HAND_OUTCOME_PLAYED,
                  gameRunId: 'run-1',
                  completedAtUnixMs: Int64(5678),
                ),
              ],
              nextPageToken: 'next-page',
            ).writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final page = await client.listHands(
        'table-1',
        pageToken: 'page-2',
        pageSize: 2,
      );
      expect(page.hands, hasLength(1));
      final summary = page.hands.single;
      expect(summary.handId, 'hand-9');
      expect(summary.handNumber, Int64(9));
      expect(summary.outcome, HandOutcome.HAND_OUTCOME_PLAYED);
      expect(summary.gameRunId, 'run-1');
      expect(summary.completedAtUnixMs, Int64(5678));
      expect(page.nextPageToken, 'next-page');

      // Default options read the first page at the default size.
      await client.listHands('table-1');

      expect(sent, hasLength(2));
      for (final entry in sent) {
        expect(
          entry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/ListHands',
        );
        expect(entry.request.sessionId, 'table-1');
      }
      expect(sent[0].request.pageToken, 'page-2');
      expect(sent[0].request.pageSize, 2);
      expect(sent[1].request.pageToken, isEmpty);
      expect(sent[1].request.pageSize, 50);
    },
  );

  test(
    'getHand fetches a hand summary and event page like the TS helper',
    () async {
      final sent = <({Uri url, GetHandRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test-token',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: GetHandRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            GetHandResponse(
              hand: HandSummary(
                handId: 'hand-9',
                handNumber: Int64(9),
                outcome: HandOutcome.HAND_OUTCOME_PLAYED,
                gameRunId: 'run-1',
                completedAtUnixMs: Int64(5678),
              ),
              events: [EventView(cursor: Int64(41))],
              nextPageToken: 'next-page',
            ).writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final page = await client.getHand(
        'table-1',
        'hand-9',
        pageToken: 'page-2',
        pageSize: 2,
      );
      expect(page.hand.handId, 'hand-9');
      expect(page.hand.handNumber, Int64(9));
      expect(page.hand.outcome, HandOutcome.HAND_OUTCOME_PLAYED);
      expect(page.events.single.cursor, Int64(41));
      expect(page.nextPageToken, 'next-page');

      // Default options read the first page at the default size.
      await client.getHand('table-1', 'hand-9');

      expect(sent, hasLength(2));
      for (final entry in sent) {
        expect(
          entry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/GetHand',
        );
        expect(entry.request.sessionId, 'table-1');
        expect(entry.request.handId, 'hand-9');
      }
      expect(sent[0].request.pageToken, 'page-2');
      expect(sent[0].request.pageSize, 2);
      expect(sent[1].request.pageToken, isEmpty);
      expect(sent[1].request.pageSize, 50);
    },
  );

  test(
    'listChipEntries pages a session ledger like the TS helper',
    () async {
      final sent = <({Uri url, ListChipEntriesRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test-token',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: ListChipEntriesRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            ListChipEntriesResponse(
              entries: [
                ChipEntry(
                  entryId: 'entry-7',
                  sessionId: 'table-1',
                  handId: 'hand-9',
                  memberId: 'member-2',
                  delta: Int64(-25),
                  balanceAfter: Int64(975),
                  reason: 'settlement',
                  kind: ChipEntryKind.CHIP_ENTRY_KIND_AWARD,
                  eventCursor: Int64(41),
                ),
              ],
              nextPageToken: 'next-page',
            ).writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final page = await client.listChipEntries(
        'table-1',
        pageToken: 'page-2',
        pageSize: 2,
      );
      expect(page.entries, hasLength(1));
      final entry = page.entries.single;
      expect(entry.entryId, 'entry-7');
      expect(entry.sessionId, 'table-1');
      expect(entry.handId, 'hand-9');
      expect(entry.memberId, 'member-2');
      expect(entry.delta, Int64(-25));
      expect(entry.balanceAfter, Int64(975));
      expect(entry.reason, 'settlement');
      expect(entry.kind, ChipEntryKind.CHIP_ENTRY_KIND_AWARD);
      expect(entry.eventCursor, Int64(41));
      expect(page.nextPageToken, 'next-page');

      // Default options read the first page at the default size.
      await client.listChipEntries('table-1');

      expect(sent, hasLength(2));
      for (final sentEntry in sent) {
        expect(
          sentEntry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/ListChipEntries',
        );
        expect(sentEntry.request.sessionId, 'table-1');
      }
      expect(sent[0].request.pageToken, 'page-2');
      expect(sent[0].request.pageSize, 2);
      expect(sent[1].request.pageToken, isEmpty);
      expect(sent[1].request.pageSize, 50);
    },
  );

  test(
    'reportName reports a member or the title like the TS helper',
    () async {
      final sent = <({Uri url, ReportNameRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        token: 'test-token',
        httpClient: MockClient((request) async {
          sent.add((
            url: request.url,
            request: ReportNameRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            ReportNameResponse(reportId: 'report-3').writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final report = await client.reportName(
        sessionId: 'table-1',
        reportedMemberId: 'member-2',
        reason: ReportReason.REPORT_REASON_OFFENSIVE_NAME,
        detail: 'see chat',
        requestId: 'req-1',
      );
      expect(report.reportId, 'report-3');

      // Omitting the member targets the table title; the request ID and
      // detail default to a generated ID and empty text.
      await client.reportName(
        sessionId: 'table-1',
        reason: ReportReason.REPORT_REASON_SPAM,
      );

      expect(sent, hasLength(2));
      for (final sentEntry in sent) {
        expect(
          sentEntry.url.toString(),
          'http://localhost/dekki.card.v1.CardTableService/ReportName',
        );
        expect(sentEntry.request.sessionId, 'table-1');
      }
      expect(sent[0].request.requestId, 'req-1');
      expect(sent[0].request.reportedMemberId, 'member-2');
      expect(
        sent[0].request.reason,
        ReportReason.REPORT_REASON_OFFENSIVE_NAME,
      );
      expect(sent[0].request.detail, 'see chat');
      expect(sent[1].request.requestId, isNotEmpty);
      expect(sent[1].request.reportedMemberId, isEmpty);
      expect(sent[1].request.reason, ReportReason.REPORT_REASON_SPAM);
      expect(sent[1].request.detail, isEmpty);
    },
  );

  test(
    'blockMember and unblockMember send member IDs like the TS helpers',
    () async {
      final blockSent = <({Uri url, BlockMemberRequest request})>[];
      final unblockSent = <({Uri url, UnblockMemberRequest request})>[];
      final client = DekkiClient(
        baseUrl: Uri.parse('http://localhost'),
        httpClient: MockClient((request) async {
          if (request.url.path.endsWith('/BlockMember')) {
            blockSent.add((
              url: request.url,
              request: BlockMemberRequest.fromBuffer(request.bodyBytes),
            ));
            return http.Response.bytes(
              BlockMemberResponse(blocked: true).writeToBuffer(),
              200,
            );
          }
          unblockSent.add((
            url: request.url,
            request: UnblockMemberRequest.fromBuffer(request.bodyBytes),
          ));
          return http.Response.bytes(
            UnblockMemberResponse(blocked: false).writeToBuffer(),
            200,
          );
        }),
      );
      addTearDown(client.close);

      final blocked = await client.blockMember(
        sessionId: 'table-1',
        memberId: 'member-2',
        requestId: 'req-1',
      );
      expect(blocked.blocked, isTrue);

      // The request ID defaults to a generated ID.
      final unblocked = await client.unblockMember(
        sessionId: 'table-1',
        memberId: 'member-2',
      );
      expect(unblocked.blocked, isFalse);

      expect(blockSent, hasLength(1));
      expect(
        blockSent[0].url.toString(),
        'http://localhost/dekki.card.v1.CardTableService/BlockMember',
      );
      expect(blockSent[0].request.requestId, 'req-1');
      expect(blockSent[0].request.sessionId, 'table-1');
      expect(blockSent[0].request.memberId, 'member-2');

      expect(unblockSent, hasLength(1));
      expect(
        unblockSent[0].url.toString(),
        'http://localhost/dekki.card.v1.CardTableService/UnblockMember',
      );
      expect(unblockSent[0].request.requestId, isNotEmpty);
      expect(unblockSent[0].request.sessionId, 'table-1');
      expect(unblockSent[0].request.memberId, 'member-2');
    },
  );

  test('entry point exports the command and error surface types', () {
    // A direct applyCommand caller (like the Hearts example) builds these
    // without importing generated paths; DekkiException.details is ErrorInfo.
    final request = ApplyCommandRequest(
      sessionId: 'table',
      act: TurnCommand(
        handId: 'hand-1',
        hearts: HeartsCommand(
          passCards: CardList(cards: [card(Rank.RANK_TWO, Suit.SUIT_CLUBS)]),
        ),
      ),
    );
    expect(request.whichCommand(), ApplyCommandRequest_Command.act);
    expect(request.act.hearts.passCards.cards, hasLength(1));
    expect(SetReady(ready: true).ready, isTrue);
    final detail = ErrorInfo(domain: 'dekki.card.v1');
    expect(detail.domain, 'dekki.card.v1');
  });
}
