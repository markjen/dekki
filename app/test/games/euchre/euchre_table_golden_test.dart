import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/test_helpers.dart';
import 'euchre_test_fakes.dart';

void main() {
  setUpAll(loadBundledRobotoFonts);

  final cases = <({String name, Brightness brightness})>[
    for (final name in [
      'call',
      'call_round2',
      'discard',
      'trick',
      'score',
      'alone',
    ])
      for (final brightness in Brightness.values)
        (name: name, brightness: brightness),
  ];

  for (final tc in cases) {
    testWidgets('euchre golden (${tc.name}, ${tc.brightness.name})', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.reset);

      final scenario = switch (tc.name) {
        'call' => euchreRoundOneScenario(),
        'call_round2' => euchreRoundTwoScenario(),
        // The discard screen names the picked-up upcard, which the
        // adapter only knows if it saw the upcard on the table first.
        'discard' => euchreRoundOneScenario(),
        'trick' => euchreTrickScenario(),
        'score' => euchreScoreScenario(),
        'alone' => euchreRoundOneScenario(),
        _ => throw StateError('unknown golden ${tc.name}'),
      };
      final server = EuchreFakeServer(
        session: scenario.session,
        euchre: scenario.view,
      );
      final harness = await showEuchreTable(
        tester,
        server,
        brightness: tc.brightness,
      );
      if (tc.name == 'discard') {
        final discard = euchreDiscardScenario();
        server.session = discard.session;
        server.euchre = discard.view;
        await harness.reads.refresh();
        await tester.pumpAndSettle();
      }
      if (tc.name == 'alone') {
        await tester.tap(find.byType(Switch));
        await tester.pumpAndSettle();
      }

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/euchre_${tc.name}_${tc.brightness.name}_1x.png',
        ),
      );
    });
  }
}
