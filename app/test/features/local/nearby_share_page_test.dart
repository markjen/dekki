import 'package:dekki/features/local/nearby_host.dart';
import 'package:dekki/features/local/nearby_share_page.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

const _fp = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const _info = LocalHostInfo(
  port: 8443,
  fingerprint: _fp,
  localCode: 'ABCD-EFGH',
);

Future<void> _pump(
  WidgetTester tester,
  Future<List<String>> Function() addresses,
) async {
  await tester.pumpWidget(
    MaterialApp(
      home: NearbySharePage(
        tableTitle: 'Friday',
        joinCode: 'K7QX-4MND',
        host: _info,
        addresses: addresses,
        hostName: 'Ada',
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('shows the pairing QR for the LAN address and both codes', (
    tester,
  ) async {
    await _pump(tester, () async => ['192.168.1.10', '10.0.0.2']);
    final qr = tester.widget<QrImageView>(
      find.byKey(const ValueKey('nearby-share-qr')),
    );
    expect(qr, isNotNull);
    expect(
      find.text('ABCD-EFGH'),
      findsOneWidget,
      reason: 'the host code finds the table without scanning',
    );
    expect(find.text('K7QX-4MND'), findsOneWidget);
    await tester.scrollUntilVisible(find.text('Ada (you)'), 200);
    expect(find.text('Ada (you)'), findsOneWidget);
  });

  testWidgets('without a LAN address it asks for Wi-Fi and can check again', (
    tester,
  ) async {
    var calls = 0;
    await _pump(tester, () async {
      calls++;
      return calls == 1 ? const <String>[] : ['192.168.1.10'];
    });
    expect(
      find.byKey(const ValueKey('nearby-share-no-network')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('nearby-share-qr')), findsNothing);
    await tester.tap(find.text('Check again'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('nearby-share-qr')), findsOneWidget);
  });
}
