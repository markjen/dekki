import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/dekki_theme.dart';

/// Key-value row rendered inside a [DekkiDetailsSheet].
@immutable
class DekkiDetailRow {
  const DekkiDetailRow({
    required this.label,
    required this.value,
    this.tabular = true,
    this.onTap,
  });

  final String label;
  final String value;
  final bool tabular;
  final VoidCallback? onTap;
}

/// Reusable bottom sheet shell with grab handle, header, autofocused Close
/// button, Escape-key dismissal, and reduced-motion support.
///
/// The sheet is announced to screen readers once, by its route-scoping
/// semantics node, labelled [semanticLabel] when given and [title]
/// otherwise; the visible title text is excluded from semantics so it
/// is not announced a second time while traversing the sheet. A
/// [semanticLabel] therefore replaces the title announcement and
/// should still name the sheet (e.g. "Priya details" for the title
/// "Priya"). The subtitle, when present, keeps its own node.
class DekkiSheetContainer extends StatelessWidget {
  const DekkiSheetContainer({
    required this.title,
    required this.body,
    required this.onClose,
    this.subtitle,
    this.leading,
    this.semanticLabel,
    this.closeFocusNode,
    super.key,
  });

  final String title;
  final String? subtitle;
  final Widget? leading;
  final Widget body;
  final VoidCallback onClose;
  final String? semanticLabel;
  final FocusNode? closeFocusNode;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        const SingleActivator(LogicalKeyboardKey.escape): onClose,
      },
      child: FocusTraversalGroup(
        child: Semantics(
          scopesRoute: true,
          explicitChildNodes: true,
          label: semanticLabel ?? title,
          child: SafeArea(
            top: false,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(20, 10, 20, 20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Center(
                    child: ExcludeSemantics(
                      child: Container(
                        width: 32,
                        height: 4,
                        decoration: BoxDecoration(
                          color: scheme.outlineVariant,
                          borderRadius: BorderRadius.circular(999),
                        ),
                      ),
                    ),
                  ),
                  const SizedBox(height: 14),
                  Row(
                    children: [
                      if (leading != null) ...[
                        leading!,
                        const SizedBox(width: 12),
                      ],
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            // The route node above already announces
                            // the title (or its semanticLabel
                            // replacement); excluding the visible text
                            // keeps a screen reader from meeting the
                            // same title again as a plain text node.
                            ExcludeSemantics(
                              child: Text(
                                title,
                                style: textTheme.titleMedium?.copyWith(
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                            ),
                            if (subtitle != null && subtitle!.isNotEmpty) ...[
                              const SizedBox(height: 2),
                              Text(
                                subtitle!,
                                style: textTheme.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                      const SizedBox(width: 8),
                      IconButton(
                        focusNode: closeFocusNode,
                        autofocus: true,
                        onPressed: onClose,
                        tooltip: 'Close',
                        icon: const Icon(Icons.close),
                      ),
                    ],
                  ),
                  const SizedBox(height: 12),
                  body,
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Opens a modal Material 3 bottom sheet with focus management:
/// - Moves focus to the Close button on open.
/// - Makes background content inert via the modal barrier.
/// - Closes on Escape.
/// - Returns focus to [openerFocusNode] after dismissal.
Future<T?> showDekkiBottomSheet<T>({
  required BuildContext context,
  required String title,
  required WidgetBuilder bodyBuilder,
  String? subtitle,
  Widget? leading,
  String? semanticLabel,
  FocusNode? openerFocusNode,
}) async {
  final result = await showModalBottomSheet<T>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    barrierLabel: 'Dismiss $title',
    sheetAnimationStyle: context.reduceMotion
        ? AnimationStyle.noAnimation
        : null,
    builder: (sheetContext) {
      return DekkiSheetContainer(
        title: title,
        subtitle: subtitle,
        leading: leading,
        semanticLabel: semanticLabel ?? title,
        onClose: () => Navigator.of(sheetContext).pop(),
        body: bodyBuilder(sheetContext),
      );
    },
  );
  if (openerFocusNode != null && openerFocusNode.canRequestFocus) {
    openerFocusNode.requestFocus();
  }
  return result;
}

/// Opens a game-aware player details bottom sheet matching `docs/ui-design.md`.
Future<void> showDekkiDetailsSheet({
  required BuildContext context,
  required String playerName,
  required String initials,
  required List<DekkiDetailRow> rows,
  String? statusSummary,
  int avatarColorIndex = 0,
  List<Widget> actions = const <Widget>[],
  FocusNode? openerFocusNode,
}) {
  final colors = context.dekkiColors;

  return showDekkiBottomSheet<void>(
    context: context,
    title: playerName,
    subtitle: statusSummary,
    semanticLabel: '$playerName details',
    openerFocusNode: openerFocusNode,
    leading: ExcludeSemantics(
      child: Container(
        width: 42,
        height: 42,
        decoration: BoxDecoration(
          color: colors.avatarColorAt(avatarColorIndex),
          shape: BoxShape.circle,
        ),
        alignment: Alignment.center,
        child: Text(
          initials,
          style: const TextStyle(
            fontFamily: DekkiTheme.fontFamily,
            fontSize: 15,
            fontWeight: FontWeight.w700,
            color: Colors.white,
          ),
        ),
      ),
    ),
    bodyBuilder: (sheetContext) {
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < rows.length; i++) ...[
            if (i > 0) const SizedBox(height: 8),
            _DekkiDetailRowView(row: rows[i]),
          ],
          if (actions.isNotEmpty) ...[
            const SizedBox(height: 16),
            Wrap(spacing: 8, runSpacing: 8, children: actions),
          ],
        ],
      );
    },
  );
}

/// One [DekkiDetailRow] in the details sheet.
///
/// A tappable row is announced as a single enabled button carrying
/// label and value together: the [Semantics] node owns the button
/// role, enabled flag, label, and tap action, and the row's own
/// semantics (the [InkWell] and the two texts) are excluded so a
/// screen reader does not meet them as separate plain-text nodes
/// (#115). A plain row stays plain text with no button role.
class _DekkiDetailRowView extends StatelessWidget {
  const _DekkiDetailRowView({required this.row});

  final DekkiDetailRow row;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final onTap = row.onTap;
    final content = InkWell(
      onTap: onTap,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: onTap == null ? 0 : kMinInteractiveDimension,
        ),
        child: Row(
          children: [
            Expanded(
              child: Text(
                row.label,
                style: textTheme.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ),
            const SizedBox(width: 12),
            Text(
              row.value,
              textAlign: TextAlign.end,
              style: row.tabular
                  ? DekkiTheme.tabular(
                      textTheme.bodyMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    )
                  : textTheme.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
            ),
            if (onTap != null) ...[
              const SizedBox(width: 4),
              Icon(Icons.chevron_right, color: scheme.onSurfaceVariant),
            ],
          ],
        ),
      ),
    );
    if (onTap == null) return content;
    return Semantics(
      button: true,
      enabled: true,
      label: '${row.label}\n${row.value}',
      onTap: onTap,
      excludeSemantics: true,
      child: content,
    );
  }
}
