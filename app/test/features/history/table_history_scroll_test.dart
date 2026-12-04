import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/history/table_history_page.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

void main() {
  testWidgets('restores separate Hands and Chips scroll offsets', (
    tester,
  ) async {
    const sessionId = 'long-history';
    final source = FakeHistorySource(
      handsBySession: {
        sessionId: [
          for (var i = 20; i > 0; i--)
            HandSummary(handId: 'hand-$i', handNumber: Int64(i)),
        ],
      },
      entriesBySession: {
        sessionId: [
          for (var i = 20; i > 0; i--)
            ChipEntry(entryId: 'entry-$i', balanceAfter: Int64(i)),
        ],
      },
    );
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: TableHistoryPage(
          source: source,
          session: SessionSummary(sessionId: sessionId, title: 'Long history'),
        ),
      ),
    );
    await tester.pumpAndSettle();

    double scrollOffset() =>
        tester.state<ScrollableState>(find.byType(Scrollable)).position.pixels;

    await tester.drag(find.byType(ListView), const Offset(0, -440));
    await tester.pumpAndSettle();
    final handsOffset = scrollOffset();
    expect(handsOffset, greaterThan(0));

    await tester.tap(find.text('Chips'));
    await tester.pumpAndSettle();
    expect(scrollOffset(), 0);
    await tester.drag(find.byType(ListView), const Offset(0, -240));
    await tester.pumpAndSettle();
    final chipsOffset = scrollOffset();
    expect(chipsOffset, greaterThan(0));
    expect(chipsOffset, isNot(handsOffset));

    await tester.tap(find.text('Hands'));
    await tester.pumpAndSettle();
    expect(scrollOffset(), handsOffset);

    await tester.tap(find.text('Chips'));
    await tester.pumpAndSettle();
    expect(scrollOffset(), chipsOffset);
  });
}
