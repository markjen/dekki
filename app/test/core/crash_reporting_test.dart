import 'package:dekki/core/crash_reporting.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('scrubCrashText', () {
    test('removes cards, codes and tokens', () {
      const jwt =
          'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c';
      final scrubbed = scrubCrashText(
        'hole cards A♠ K♦ 10♥, share code 011Z-2ABY, bare 011Z2ABY, '
        'auth Bearer abc123def and $jwt',
      );
      expect(scrubbed, isNot(contains('♠')));
      expect(scrubbed, isNot(contains('♦')));
      expect(scrubbed, isNot(contains('♥')));
      expect(scrubbed, isNot(contains('011Z')));
      expect(scrubbed, isNot(contains('abc123def')));
      expect(scrubbed, isNot(contains('eyJhbGciOi')));
      expect(redactedCard.allMatches(scrubbed).length, 3);
      expect(redactedCode.allMatches(scrubbed).length, 2);
      expect(scrubbed, contains('Bearer $redactedToken'));
      expect(scrubbed, contains(redactedJwt));
    });

    test('removes ASCII card faces but keeps prose', () {
      expect(
        scrubCrashText('played QS and 10H, as good as it gets'),
        'played $redactedCard and $redactedCard, as good as it gets',
      );
    });

    test('leaves ordinary text alone', () {
      for (final plain in <String>[
        'Friday game',
        'CreateSession ok',
        'DARKNESS falls',
      ]) {
        expect(scrubCrashText(plain), plain);
      }
    });

    test('is idempotent', () {
      final once = scrubCrashText('A♠ 011Z-2ABY Bearer secret');
      expect(scrubCrashText(once), once);
    });
  });

  group('scrubCrashContext', () {
    test('redacts denylisted keys wholesale and scrubs the rest', () {
      final scrubbed = scrubCrashContext({
        'displayName': 'Owner',
        'inviteCode': '011Z-2ABY',
        'authToken': 'hunter2',
        'tableId': 'table-1',
        'detail': 'showed A♠ at seat 1',
        'handNo': 3,
        // Non-string values are stringified and scrubbed, so an object
        // carrying a card cannot leak through the sink's interpolation.
        'shown': ['A♠', 'K♦'],
        'note': null,
      });
      expect(scrubbed['displayName'], redactedToken);
      expect(scrubbed['inviteCode'], redactedToken);
      expect(scrubbed['authToken'], redactedToken);
      expect(scrubbed['tableId'], 'table-1');
      expect(scrubbed['detail'], contains(redactedCard));
      expect(scrubbed['handNo'], '3');
      expect(scrubbed['shown'], contains(redactedCard));
      expect(scrubbed['shown'], isNot(contains('♠')));
      expect(scrubbed['note'], isNull);
    });
  });

  group('CrashReporter', () {
    test('records only scrubbed payloads', () {
      final recorded = <Map<String, Object?>>[];
      final reporter = CrashReporter(sink: _RecordingSink(recorded.add));
      reporter.report(
        Exception('failed with A♠ and code 011Z-2ABY'),
        StackTrace.fromString('at table Bearer hunter2'),
        context: {'displayName': 'Owner', 'tableId': 'table-1'},
      );
      expect(recorded, hasLength(1));
      final payload = recorded.single;
      final error = payload['error'] as String;
      expect(error, contains(redactedCard));
      expect(error, contains(redactedCode));
      expect(error, isNot(contains('A♠')));
      expect(error, isNot(contains('011Z')));
      expect(payload['stackTrace'], isNot(contains('hunter2')));
      final context = payload['context'] as Map<String, Object?>;
      expect(context['displayName'], redactedToken);
      expect(context['tableId'], 'table-1');
    });
  });
}

class _RecordingSink implements CrashSink {
  _RecordingSink(this.onRecord);

  final void Function(Map<String, Object?> record) onRecord;

  @override
  void record({
    required String error,
    required String stackTrace,
    required Map<String, Object?> context,
  }) {
    onRecord({'error': error, 'stackTrace': stackTrace, 'context': context});
  }
}
