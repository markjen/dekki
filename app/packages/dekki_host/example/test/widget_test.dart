import 'package:dekki_host_example/main.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('example app shows the start and stop buttons', (tester) async {
    await tester.pumpWidget(const MyApp());
    expect(find.text('Start host'), findsOneWidget);
    expect(find.text('Stop host'), findsOneWidget);
    expect(find.byType(FilledButton), findsNWidgets(2));
  });
}
