import 'package:dekki/features/join/invite_sharing.dart';
import 'package:dekki/features/join/share_invite_page.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../../core/test_helpers.dart';

class _RecordingSharer implements InviteSharer {
  _RecordingSharer({this.firstFailure});

  final Exception? firstFailure;
  String? lastTitle;
  String? lastCode;
  Uri? lastLinkBase;
  int calls = 0;

  @override
  Future<void> shareInvite({
    required String tableTitle,
    required String canonicalCode,
    Uri? linkBase,
  }) async {
    calls++;
    lastTitle = tableTitle;
    lastCode = canonicalCode;
    lastLinkBase = linkBase;
    final firstFailure = this.firstFailure;
    if (calls == 1 && firstFailure != null) throw firstFailure;
  }
}

void main() {
  test('share message carries name, link and code', () {
    expect(
      inviteShareMessage(
        tableTitle: 'Friday cards',
        canonicalCode: 'K7QX-4MND',
      ),
      "Join my Dekki table 'Friday cards': "
      'https://play.dekki.games/j/K7QX-4MND '
      'or enter code K7QX-4MND in the app.',
    );
  });

  test('share message uses the configured link base (#540)', () {
    expect(
      inviteShareMessage(
        tableTitle: 'Friday cards',
        canonicalCode: 'K7QX-4MND',
        linkBase: Uri.parse('https://play.staging.dekki.games'),
      ),
      "Join my Dekki table 'Friday cards': "
      'https://play.staging.dekki.games/j/K7QX-4MND '
      'or enter code K7QX-4MND in the app.',
    );
  });

  testWidgets('share page shows code, QR and host, and shares', (tester) async {
    final sharer = _RecordingSharer();
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
          hostName: 'Priya',
          sharer: sharer,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('K7QX-4MND'), findsOneWidget);
    expect(find.byType(QrImageView), findsOneWidget);
    // The QR encodes the join link, carried as the semantics
    // identifier; its label names the image instead of reading the
    // URL out (#115).
    final semantics = tester.ensureSemantics();
    expect(
      find.bySemanticsIdentifier('https://play.dekki.games/j/K7QX-4MND'),
      findsOneWidget,
    );
    semantics.dispose();
    expect(find.text('Priya (you)'), findsOneWidget);
    expect(find.text('Host'), findsOneWidget);

    await tester.tap(find.text('Share link'));
    await tester.pumpAndSettle();
    expect(sharer.calls, 1);
    expect(sharer.lastTitle, 'Friday cards');
    expect(sharer.lastCode, 'K7QX-4MND');
  });

  testWidgets('share page QR has a white background in the dark theme (#731)', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildDekkiTestApp(
        brightness: Brightness.dark,
        child: const ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Without an explicit background the dark QR modules sit on the
    // dark theme background and the code can't be seen or scanned.
    final qr = tester.widget<QrImageView>(find.byType(QrImageView));
    expect(qr.backgroundColor, Colors.white);
  });

  testWidgets('share page QR and share use the configured link base (#540)', (
    tester,
  ) async {
    final sharer = _RecordingSharer();
    final staging = Uri.parse('https://play.staging.dekki.games');
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
          sharer: sharer,
          linkBase: staging,
        ),
      ),
    );
    await tester.pumpAndSettle();

    final semantics = tester.ensureSemantics();
    expect(
      find.bySemanticsIdentifier(
        'https://play.staging.dekki.games/j/K7QX-4MND',
      ),
      findsOneWidget,
    );
    semantics.dispose();

    await tester.tap(find.text('Share link'));
    await tester.pumpAndSettle();
    expect(sharer.calls, 1);
    expect(sharer.lastLinkBase, staging);
  });

  testWidgets('Share link failure leaves the code available and can retry', (
    tester,
  ) async {
    final sharer = _RecordingSharer(
      firstFailure: PlatformException(code: 'share-unavailable'),
    );
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
          sharer: sharer,
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Share link'));
    await tester.pumpAndSettle();
    expect(
      find.text('Couldn’t open sharing. Copy the code or try again.'),
      findsOneWidget,
    );
    expect(find.text('Copy code'), findsOneWidget);
    expect(find.text('K7QX-4MND'), findsOneWidget);
    expect(find.byType(QrImageView), findsOneWidget);

    await tester.tap(find.text('Share link'));
    await tester.pumpAndSettle();
    expect(sharer.calls, 2);
    expect(sharer.lastCode, 'K7QX-4MND');
  });

  testWidgets('Copy code copies the code to the clipboard', (tester) async {
    var copiedText = '';
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          if (call.method == 'Clipboard.setData') {
            copiedText = (call.arguments as Map)['text'] as String;
          }
          return null;
        });
    addTearDown(
      () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null),
    );

    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Copy code'));
    await tester.pumpAndSettle();

    expect(copiedText, 'K7QX-4MND');
    expect(find.text('Code copied'), findsOneWidget);
  });

  testWidgets('Copy code reports a denied clipboard write', (tester) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        throw PlatformException(code: 'clipboard-denied');
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await tester.pumpWidget(
      buildDekkiTestApp(
        child: const ShareInvitePage(
          tableTitle: 'Friday cards',
          canonicalCode: 'K7QX-4MND',
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Copy code'));
    await tester.pumpAndSettle();
    expect(find.text('Couldn’t copy the code. Try again.'), findsOneWidget);
    expect(find.text('Code copied'), findsNothing);
    expect(find.text('K7QX-4MND'), findsOneWidget);
  });
}
