import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('ErrorInfo encodes and decodes cleanly', () {
    final original = ErrorInfo(
      reason: ErrorReason.ERROR_REASON_STALE_VERSION,
      domain: 'dekki.card.v1',
      metadata: {'expected_version': '4', 'actual_version': '5'},
    );

    final decoded = ErrorInfo.fromBuffer(original.writeToBuffer());
    expect(decoded, equals(original));
    expect(decoded.reason, equals(ErrorReason.ERROR_REASON_STALE_VERSION));
  });

  test('ApplyCommandRequest with per-game TurnCommand slot roundtrips', () {
    final request = ApplyCommandRequest(
      sessionId: 'sess_1',
      requestId: 'req_1',
      expectedStateVersion: Int64(3),
      authorityEpoch: Int64(1),
      expectedTurnToken: Int64(2),
      act: TurnCommand(
        handId: 'hand_1',
        hearts: HeartsCommand(
          playCard: Card(rank: Rank.RANK_TWO, suit: Suit.SUIT_CLUBS),
        ),
      ),
    );

    final decoded = ApplyCommandRequest.fromBuffer(request.writeToBuffer());
    expect(decoded, equals(request));
    expect(decoded.act.hearts.playCard.rank, equals(Rank.RANK_TWO));
  });
}
