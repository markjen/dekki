import 'package:dekki/features/account/account.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('dependents rebuild only when the prompt offer appears or '
      'disappears, not on a fresh builder closure (#88)', (tester) async {
    var builds = 0;
    PostHandPromptBuilder? seen;
    final dependent = Builder(
      builder: (context) {
        builds++;
        seen = PostHandSignInScope.of(context);
        return const SizedBox.shrink();
      },
    );

    Future<void> pump(PostHandPromptBuilder? builder) async {
      await tester.pumpWidget(
        MaterialApp(
          home: PostHandSignInScope(promptBuilder: builder, child: dependent),
        ),
      );
    }

    await pump(null);
    expect(builds, 1);
    expect(seen, isNull);

    // The offer appears: dependents rebuild and see the builder.
    PostHandPromptBuilder builderA() =>
        (context, onDismiss) => const SizedBox.shrink();
    await pump(builderA());
    expect(builds, 2);
    expect(seen, isNotNull);

    // A fresh closure for the same offer (what the app root
    // builds on every rebuild) must not rebuild dependents.
    await pump(builderA());
    expect(builds, 2);

    // The offer is withdrawn (sign-in): dependents rebuild and
    // the prompt goes away from an open table.
    await pump(null);
    expect(builds, 3);
    expect(seen, isNull);

    // Still not offered: no rebuild.
    await pump(null);
    expect(builds, 3);
  });
}
