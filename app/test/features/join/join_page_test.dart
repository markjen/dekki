import 'dart:async';

import 'package:dekki/features/join/invite_resolution.dart';
import 'package:dekki/features/join/join_page.dart';
import 'package:dekki/features/lobby/report_name_validation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';

class _TestResolver implements InviteResolver {
  _TestResolver(this.outcomes, {this.pending});

  final Map<String, InviteResolution> outcomes;
  final Future<void>? pending;
  int calls = 0;

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    calls++;
    final pending = this.pending;
    if (pending != null) await pending;
    return outcomes[canonicalCode] ??
        const InviteNotResolved(InviteFailure.inactive);
  }
}

/// Fails with [first], then answers from [outcomes].
class _FlakyResolver implements InviteResolver {
  _FlakyResolver(this.first, this.outcomes);

  final InviteResolution first;
  final Map<String, InviteResolution> outcomes;
  var _firstCall = true;

  @override
  Future<InviteResolution> resolveInvite(String canonicalCode) async {
    if (_firstCall) {
      _firstCall = false;
      return first;
    }
    return outcomes[canonicalCode] ??
        const InviteNotResolved(InviteFailure.inactive);
  }
}

class _TestJoiner implements TableJoiner {
  _TestJoiner({
    this.failure,
    this.exception,
    this.pending,
    this.failFirst = false,
  });

  final InviteFailure? failure;

  /// A full exception to throw, for failures that carry more than a
  /// [failure] (a server name rejection, #579).
  final InviteException? exception;
  final Future<void>? pending;

  /// Fail with `unavailable` on the first call only, then succeed.
  final bool failFirst;
  int calls = 0;
  String? lastCode;
  String? lastName;
  final requestIds = <String?>[];

  @override
  Future<JoinedTable> joinTable({
    required String canonicalCode,
    required String displayName,
    String? requestId,
  }) async {
    calls++;
    lastCode = canonicalCode;
    lastName = displayName;
    requestIds.add(requestId);
    final pending = this.pending;
    if (pending != null) await pending;
    if (failFirst && calls == 1) {
      throw const InviteException(InviteFailure.unavailable);
    }
    if (exception != null) throw exception!;
    if (failure != null) throw InviteException(failure!);
    return const JoinedTable(sessionId: 'friday-cards', title: 'Friday cards');
  }
}

const _preview = TablePreview(
  code: 'K7QX-4MND',
  title: 'Friday cards',
  hostName: 'Priya',
  gameLabel: 'Hold\'em',
  seatedCount: 5,
  seatTotal: 6,
);

Future<void> _pumpJoinPage(
  WidgetTester tester, {
  InviteResolver? resolver,
  TableJoiner? joiner,
  String? initialCode,
  ValueChanged<JoinedTable>? onJoined,
}) async {
  await tester.pumpWidget(
    buildDekkiTestApp(
      child: JoinPage(
        initialCode: initialCode,
        inviteResolver: resolver ?? _TestResolver(const {}),
        tableJoiner: joiner ?? _TestJoiner(),
        onJoined: onJoined,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> _enterCode(WidgetTester tester, String code) async {
  await tester.enterText(find.byType(TextField), code);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('invalid format shows an error and never resolves', (
    tester,
  ) async {
    final resolver = _TestResolver(const {});
    await _pumpJoinPage(tester, resolver: resolver);

    await _enterCode(tester, 'invalid');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    expect(find.text('Enter an 8-character invite code.'), findsOneWidget);
    expect(resolver.calls, 0);
  });

  testWidgets('normalizes a pasted code and shows the preview', (tester) async {
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
    );

    await _enterCode(tester, 'k7qx 4mnd');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    expect(find.text('Friday cards'), findsOneWidget);
    expect(
      find.text('Hosted by Priya · Hold\'em · 5 of 6 seated'),
      findsOneWidget,
    );
    expect(find.text('Your name at this table'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('inactive code shows one message and keeps the code editable', (
    tester,
  ) async {
    await _pumpJoinPage(tester);

    await _enterCode(tester, 'K7QX-4MNB');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    expect(
      find.text(
        'This code isn\u2019t active. It may be mistyped, rotated or '
        'expired. Ask the host for a new link.',
      ),
      findsOneWidget,
    );
    expect(find.text('Try again'), findsOneWidget);
    // The code stays in the field for editing.
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'K7QX-4MNB');
  });

  testWidgets('ignores repeated invite actions before controls rebuild', (
    tester,
  ) async {
    final resolveRequest = Completer<void>();
    final joinRequest = Completer<void>();
    final resolver = _TestResolver({
      'K7QX-4MND': const InviteResolved(_preview),
    }, pending: resolveRequest.future);
    final joiner = _TestJoiner(pending: joinRequest.future);
    await _pumpJoinPage(tester, resolver: resolver, joiner: joiner);

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.tap(find.text('Preview invite'));
    await tester.pump();
    expect(resolver.calls, 1);

    resolveRequest.complete();
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.tap(find.text('Join table'));
    await tester.tap(find.text('Edit code'));
    await tester.pump();
    expect(joiner.calls, 1);
    expect(find.text('Your name at this table'), findsOneWidget);

    joinRequest.complete();
    await tester.pumpAndSettle();
    expect(find.text('You joined Friday cards as Rowan.'), findsOneWidget);
  });

  testWidgets('rate-limited code shows the same message as inactive', (
    tester,
  ) async {
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({
        'K7QX-4MND': const InviteNotResolved(InviteFailure.rateLimited),
      }),
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Ask the host for a new link'), findsOneWidget);
    expect(find.text('Friday cards'), findsNothing);
  });

  testWidgets('online failure keeps the code and retries', (tester) async {
    await _pumpJoinPage(
      tester,
      resolver: _FlakyResolver(
        const InviteNotResolved(InviteFailure.unavailable),
        {'K7QX-4MND': const InviteResolved(_preview)},
      ),
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Couldn\u2019t reach Dekki'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'K7QX-4MND');

    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('Friday cards'), findsOneWidget);
  });

  testWidgets('a deep link lands on the preview', (tester) async {
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      initialCode: 'k7qx-4mnd',
    );

    expect(find.text('Friday cards'), findsOneWidget);
    expect(find.text('Join table'), findsOneWidget);
  });

  testWidgets('join needs a name, then confirms and reports the join', (
    tester,
  ) async {
    final joiner = _TestJoiner();
    JoinedTable? joined;
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: joiner,
      onJoined: (table) => joined = table,
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();
    expect(find.text('Enter a display name.'), findsOneWidget);
    expect(joined, isNull);

    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    expect(joiner.lastCode, 'K7QX-4MND');
    expect(joiner.lastName, 'Rowan');
    expect(joined?.title, 'Friday cards');
    expect(
      find.textContaining('You joined Friday cards as Rowan'),
      findsOneWidget,
    );
    expect(find.text('Done'), findsOneWidget);
  });

  testWidgets(
    'invalid display name shows the reason, then a corrected name joins',
    (tester) async {
      final joiner = _TestJoiner();
      JoinedTable? joined;
      await _pumpJoinPage(
        tester,
        resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
        joiner: joiner,
        onJoined: (table) => joined = table,
      );

      await _enterCode(tester, 'K7QX-4MND');
      await tester.tap(find.text('Preview invite'));
      await tester.pumpAndSettle();

      // Too long: rejected inline, never sent to the join handler.
      await tester.enterText(find.byType(TextField), 'a' * 33);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Join table'));
      await tester.pumpAndSettle();

      expect(find.text('Keep it under 32 characters.'), findsOneWidget);
      expect(joiner.calls, 0);
      expect(joined, isNull);
      // The preview and the entered name stay put for correction.
      expect(find.text('Friday cards'), findsOneWidget);
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.controller?.text, 'a' * 33);

      await tester.enterText(find.byType(TextField), 'Rowan');
      await tester.pumpAndSettle();
      await tester.tap(find.text('Join table'));
      await tester.pumpAndSettle();

      expect(joiner.lastCode, 'K7QX-4MND');
      expect(joiner.lastName, 'Rowan');
      expect(joined?.title, 'Friday cards');
      expect(
        find.textContaining('You joined Friday cards as Rowan'),
        findsOneWidget,
      );
      expect(find.text('Done'), findsOneWidget);
    },
  );

  testWidgets('join failure online keeps the name for retry', (tester) async {
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: _TestJoiner(failure: InviteFailure.unavailable),
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Your code and name are saved'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'Rowan');
    expect(find.text('Friday cards'), findsOneWidget);
  });

  testWidgets('a server name rejection shows on the name field', (
    tester,
  ) async {
    final joiner = _TestJoiner(
      exception: const InviteException(
        InviteFailure.invalidName,
        nameKind: NameKind.displayName,
        nameRejection: NameRejection.reservedWord,
      ),
    );
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: joiner,
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    // The rejection lands on the name field — not the connectivity
    // note — and the player stays on the preview to fix it (#579).
    expect(
      find.text('That name looks like Dekki or support \u2014 pick another.'),
      findsOneWidget,
    );
    expect(find.textContaining('Couldn\u2019t reach Dekki'), findsNothing);
    expect(find.text('Friday cards'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'Rowan');
    expect(joiner.calls, 1);
  });

  testWidgets('retry after a lost join response reuses the request_id', (
    tester,
  ) async {
    final joiner = _TestJoiner(failFirst: true);
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: joiner,
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Your code and name are saved'), findsOneWidget);

    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    // Same request_id on the retry: the server replays the original
    // receipt instead of joining a second time.
    expect(joiner.calls, 2);
    expect(joiner.requestIds[0], isNotNull);
    expect(joiner.requestIds[1], joiner.requestIds[0]);
    expect(
      find.textContaining('You joined Friday cards as Rowan'),
      findsOneWidget,
    );
  });

  testWidgets('retry after a known join rejection mints a fresh request_id', (
    tester,
  ) async {
    final joiner = _TestJoiner(failure: InviteFailure.inactive);
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: joiner,
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    // A known rejection sends the player back to the code step; the
    // outcome is known, so the next join is a fresh attempt.
    expect(find.textContaining('Ask the host for a new link'), findsOneWidget);

    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    expect(joiner.calls, 2);
    expect(joiner.requestIds[0], isNotNull);
    expect(joiner.requestIds[1], isNotNull);
    expect(joiner.requestIds[1], isNot(joiner.requestIds[0]));
  });

  testWidgets('join failure inactive returns to the editable code', (
    tester,
  ) async {
    await _pumpJoinPage(
      tester,
      resolver: _TestResolver({'K7QX-4MND': const InviteResolved(_preview)}),
      joiner: _TestJoiner(failure: InviteFailure.inactive),
    );

    await _enterCode(tester, 'K7QX-4MND');
    await tester.tap(find.text('Preview invite'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Rowan');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Join table'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Ask the host for a new link'), findsOneWidget);
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.controller?.text, 'K7QX-4MND');
  });
}
