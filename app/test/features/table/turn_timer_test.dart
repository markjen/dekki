import 'package:dekki/features/table/turn_timer.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  test('formatTurnRemaining rounds up and caps at Time\'s up', () {
    expect(formatTurnRemaining(const Duration(seconds: 90)), '1:30 left');
    expect(formatTurnRemaining(const Duration(seconds: 5)), '0:05 left');
    expect(formatTurnRemaining(const Duration(seconds: 60)), '1:00 left');
    expect(
      formatTurnRemaining(const Duration(milliseconds: 59999)),
      '1:00 left',
    );
    expect(
      formatTurnRemaining(const Duration(hours: 1, minutes: 2, seconds: 3)),
      '1:02:03 left',
    );
    expect(formatTurnRemaining(Duration.zero), "Time's up");
    expect(formatTurnRemaining(const Duration(seconds: -1)), "Time's up");
  });

  testWidgets('counts down once a second and freezes at Time\'s up', (
    tester,
  ) async {
    var now = DateTime(2026, 6, 1, 12);
    final deadline = now.add(const Duration(seconds: 90));
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: TurnTimer(deadline: deadline, clock: () => now),
        ),
      ),
    );
    expect(find.text('1:30 left'), findsOneWidget);

    now = now.add(const Duration(seconds: 5));
    await tester.pump(const Duration(seconds: 5));
    expect(find.text('1:25 left'), findsOneWidget);

    now = now.add(const Duration(seconds: 85));
    await tester.pump(const Duration(seconds: 85));
    expect(find.text("Time's up"), findsOneWidget);
  });
}
