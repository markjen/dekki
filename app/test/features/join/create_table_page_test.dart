import 'dart:async';

import 'package:dekki/features/home/create_table_page.dart';
import 'package:dekki/features/join/invite_resolution.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

class _TestCreator implements TableCreator {
  _TestCreator({this.failure, this.pending});

  final InviteFailure? failure;
  final Future<void>? pending;
  String? lastTitle;
  TableMode? lastMode;
  String? lastDisplayName;
  int calls = 0;

  @override
  Future<CreatedTable> createTable({
    required String title,
    required TableMode mode,
    required String displayName,
  }) async {
    calls++;
    lastTitle = title;
    lastMode = mode;
    lastDisplayName = displayName;
    final pending = this.pending;
    if (pending != null) await pending;
    if (failure != null) throw InviteException(failure!);
    return CreatedTable(
      sessionId: 'friday-cards',
      title: title,
      joinCode: 'K7QX-4MND',
      mode: mode,
    );
  }
}

Future<void> _pumpCreatePage(
  WidgetTester tester, {
  TableCreator? creator,
}) async {
  await tester.pumpWidget(
    buildDekkiTestApp(
      child: CreateTablePage(tableCreator: creator ?? _TestCreator()),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('creates with the entered name and lands on the invite', (
    tester,
  ) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.lastTitle, 'Friday cards');
    expect(creator.lastMode, TableMode.online);
    // The share invite shows the code and the QR for the link.
    expect(find.text('K7QX-4MND'), findsOneWidget);
    expect(find.text('Share link'), findsOneWidget);
    expect(find.text('Copy code'), findsOneWidget);
    expect(
      find.text('Scan to join · works for Nearby tables too'),
      findsOneWidget,
    );
  });

  testWidgets('blank name uses the default title', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.lastTitle, defaultTableTitle);
    expect(find.text(defaultTableTitle), findsOneWidget);
  });

  testWidgets('Nearby explains #31 and does not create', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.tap(find.text('Nearby'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(
      find.textContaining('Nearby tables arrive with #31'),
      findsOneWidget,
    );
    // Still on the create page, values intact.
    expect(find.text('Online'), findsOneWidget);
    expect(find.text('Nearby'), findsOneWidget);
  });

  testWidgets('over-long table name is rejected before creating', (
    tester,
  ) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'x' * 65);
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(find.text('Keep it under 64 characters.'), findsOneWidget);
  });

  testWidgets('locks the create form until the pending request fails', (
    tester,
  ) async {
    final request = Completer<void>();
    final creator = _TestCreator(
      pending: request.future,
      failure: InviteFailure.unavailable,
    );
    await _pumpCreatePage(tester, creator: creator);

    final createButton = find.widgetWithText(FilledButton, 'Create table');
    await tester.tap(createButton);
    await tester.tap(createButton);
    await tester.pump();

    final modeSelector = find.byType(SegmentedButton<TableMode>);
    final pendingMode = tester.widget<SegmentedButton<TableMode>>(modeSelector);
    expect(pendingMode.onSelectionChanged, isNull);
    expect(pendingMode.selected, {TableMode.online});
    expect(creator.calls, 1);
    expect(creator.lastMode, TableMode.online);

    request.complete();
    await tester.pumpAndSettle();
    expect(find.text('Try again'), findsOneWidget);
    await tester.tap(find.text('Nearby'));
    await tester.pumpAndSettle();
    expect(tester.widget<SegmentedButton<TableMode>>(modeSelector).selected, {
      TableMode.nearby,
    });
  });

  testWidgets('reserved host name is rejected before creating', (tester) async {
    final creator = _TestCreator();
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.enterText(find.byType(TextField).last, 'admin');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(creator.calls, 0);
    expect(
      find.text('That name looks like Dekki or support \u2014 pick another.'),
      findsOneWidget,
    );
  });

  testWidgets('online failure keeps the values for retry', (tester) async {
    final creator = _TestCreator(failure: InviteFailure.unavailable);
    await _pumpCreatePage(tester, creator: creator);

    await tester.enterText(find.byType(TextField).first, 'Friday cards');
    await tester.tap(find.widgetWithText(FilledButton, 'Create table'));
    await tester.pumpAndSettle();

    expect(
      find.textContaining('Your table name and choices are saved'),
      findsOneWidget,
    );
    expect(find.text('Try again'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField).first);
    expect(field.controller?.text, 'Friday cards');

    // Retry still calls create with the same values.
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(creator.calls, 2);
    expect(creator.lastTitle, 'Friday cards');
  });
}
