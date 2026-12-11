import 'package:material_ui/material_ui.dart';

import '../theme/dekki_theme.dart';
import 'dekki_sheets.dart';

/// Visual style for a pill action button inside [DekkiActionBar].
enum DekkiActionVariant { filled, tonal, outlined, danger }

/// Specification for a single action button inside [DekkiActionBar].
@immutable
class DekkiActionSpec {
  const DekkiActionSpec({
    required this.label,
    required this.onPressed,
    this.variant = DekkiActionVariant.filled,
    this.flex = 1,
    this.requiresTurn = true,
    this.toggled,
  });

  final String label;
  final VoidCallback? onPressed;
  final DekkiActionVariant variant;
  final int flex;

  /// Toggle state for an action that switches something on and off
  /// (the lobby Ready button), announced to screen readers. Null (the
  /// default) is a plain action with no toggled state; without this a
  /// toggle whose only visible change is its variant reads the same
  /// in both states (#115).
  final bool? toggled;

  /// Whether a table must give the viewer the turn to allow this action.
  final bool requiresTurn;
}

/// Specification for the tappable small help text beside an action button.
@immutable
class DekkiHelpSpec {
  const DekkiHelpSpec({
    required this.shortText,
    required this.sheetTitle,
    required this.sheetBody,
  });

  final String shortText;
  final String sheetTitle;
  final String sheetBody;
}

/// Reusable pill action bar with optional tappable small help text (`ⓘ`)
/// that opens a bottom sheet with the full explanation.
class DekkiActionBar extends StatefulWidget {
  const DekkiActionBar({required this.actions, this.help, super.key});

  final List<DekkiActionSpec> actions;
  final DekkiHelpSpec? help;

  @override
  State<DekkiActionBar> createState() => _DekkiActionBarState();
}

class _DekkiActionBarState extends State<DekkiActionBar> {
  final FocusNode _helpFocusNode = FocusNode(debugLabel: 'DekkiActionBarHelp');

  @override
  void dispose() {
    _helpFocusNode.dispose();
    super.dispose();
  }

  Future<void> _openHelpSheet(BuildContext context, DekkiHelpSpec help) {
    final textTheme = Theme.of(context).textTheme;
    final scheme = Theme.of(context).colorScheme;
    return showDekkiBottomSheet<void>(
      context: context,
      title: help.sheetTitle,
      openerFocusNode: _helpFocusNode,
      bodyBuilder: (sheetContext) {
        return Text(
          help.sheetBody,
          style: textTheme.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final help = widget.help;

    return Row(
      children: [
        for (var i = 0; i < widget.actions.length; i++) ...[
          if (i > 0) const SizedBox(width: 8),
          Expanded(
            flex: widget.actions[i].flex * (help != null ? 3 : 1),
            child: _buildButton(context, scheme, widget.actions[i]),
          ),
        ],
        if (help != null) ...[
          const SizedBox(width: 8),
          Expanded(
            flex: 2,
            child: Semantics(
              button: true,
              // The InkWell below is excluded from semantics, so this
              // node must carry the enabled flag and tap action itself
              // or assistive tech can focus the help but not activate
              // it (#115).
              enabled: true,
              onTap: () => _openHelpSheet(context, help),
              label: '${help.shortText}. ${help.sheetTitle}',
              excludeSemantics: true,
              child: InkWell(
                focusNode: _helpFocusNode,
                borderRadius: BorderRadius.circular(8),
                onTap: () => _openHelpSheet(context, help),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 4,
                      vertical: 4,
                    ),
                    child: Row(
                      children: [
                        Expanded(
                          child: Text(
                            help.shortText,
                            style: TextStyle(
                              fontFamily: DekkiTheme.fontFamily,
                              fontSize: 11,
                              height: 1.3,
                              fontWeight: FontWeight.w500,
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ),
                        const SizedBox(width: 4),
                        Container(
                          width: 18,
                          height: 18,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            border: Border.all(color: scheme.outline),
                          ),
                          alignment: Alignment.center,
                          child: Text(
                            'i',
                            style: TextStyle(
                              fontFamily: DekkiTheme.fontFamily,
                              fontSize: 10,
                              fontWeight: FontWeight.w700,
                              color: scheme.onSurfaceVariant,
                              height: 1,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }

  Widget _buildButton(
    BuildContext context,
    ColorScheme scheme,
    DekkiActionSpec spec,
  ) {
    final child = Text(
      spec.label,
      textAlign: TextAlign.center,
      maxLines: 2,
      overflow: TextOverflow.ellipsis,
    );

    final button = switch (spec.variant) {
      DekkiActionVariant.filled => FilledButton(
        onPressed: spec.onPressed,
        child: child,
      ),
      DekkiActionVariant.tonal => FilledButton.tonal(
        onPressed: spec.onPressed,
        child: child,
      ),
      DekkiActionVariant.outlined => OutlinedButton(
        onPressed: spec.onPressed,
        child: child,
      ),
      DekkiActionVariant.danger => FilledButton(
        onPressed: spec.onPressed,
        style: FilledButton.styleFrom(
          backgroundColor: scheme.error,
          foregroundColor: scheme.onError,
        ),
        child: child,
      ),
    };

    final toggled = spec.toggled;
    if (toggled == null) return button;
    // A toggle action is one button node carrying its state, as with
    // the Big Two group chips (#636): the visible button keeps its
    // look and touch handling, excluded from semantics so the state
    // is not announced on a second, stateless stop.
    return Semantics(
      button: true,
      enabled: spec.onPressed != null,
      toggled: toggled,
      label: spec.label,
      onTap: spec.onPressed,
      child: ExcludeSemantics(child: button),
    );
  }
}
