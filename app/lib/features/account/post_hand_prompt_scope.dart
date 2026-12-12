/// Publishes the post-hand sign-in prompt to the table surface (#88).
///
/// The app root owns the account controller and the provider gating
/// (the same guest-only, provider-configured rule as the Home and
/// History entry points), but tables are opened through several
/// builders — the Table tab, a pushed invite route, a Nearby table —
/// so the prompt travels through this scope above the navigator,
/// like `HoldToPeekScope`, instead of through each builder. A null
/// [promptBuilder] means the prompt is not offered: signed in, no
/// provider enabled and configured, or no account controller yet.
/// The table decides when a hand has just ended and owns dismissal;
/// the builder receives that dismissal callback.
library;

import 'package:material_ui/material_ui.dart';

/// Builds the quiet post-hand prompt; [onDismiss] hides it for the
/// hand that just ended.
typedef PostHandPromptBuilder = Widget Function(
  BuildContext context,
  VoidCallback onDismiss,
);

class PostHandSignInScope extends InheritedWidget {
  const PostHandSignInScope({
    required this.promptBuilder,
    required super.child,
    super.key,
  });

  final PostHandPromptBuilder? promptBuilder;

  /// The prompt builder, or null when no scope is above [context]
  /// (tests and previews) or the prompt is not offered.
  static PostHandPromptBuilder? of(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<PostHandSignInScope>()
      ?.promptBuilder;

  @override
  bool updateShouldNotify(PostHandSignInScope oldWidget) =>
      oldWidget.promptBuilder != promptBuilder;
}
