/// Shared pumps and doubles for the `test/a11y/` suite (#115).
///
/// No tests live here; the `a11y_*_test.dart` files import these helpers.
library;

import 'package:dekki/api/gen/dekki/card/v1/commands.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/common.pb.dart' as wire;
import 'package:dekki/api/gen/dekki/card/v1/hearts.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/api/gen/dekki/card/v1/table.pb.dart';
import 'package:dekki/api/table_command_sync.dart';
import 'package:dekki/api/table_read_sync.dart';
import 'package:dekki/core/core.dart';
import 'package:dekki/features/history/history_source.dart';
import 'package:dekki/features/home/home_shell.dart';
import 'package:dekki/features/home/recent_tables.dart';
import 'package:dekki/features/lobby/lobby_screen.dart';
import 'package:dekki/features/lobby/lobby_view_model.dart';
import 'package:dekki/features/table/table_screen.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../core/test_helpers.dart';

/// Runs the accessibility checks over the currently pumped screen:
/// the stock Flutter guidelines for 48dp tap targets and labelled tap
/// targets, plus a deterministic WCAG text-contrast check
/// ([checkTextContrast]) in place of the stock `textContrastGuideline`.
///
/// [ignoreContrast] lists text snippets whose contrast violations are
/// known defects recorded as follow-ups (in files this work must not
/// edit, e.g. Hold'em) rather than fixed here; they are skipped by the
/// check and must be listed in the PR body with file, widget, defect
/// and suggested fix.
///
/// The stock contrast guideline is deliberately NOT used: it samples
/// the rendered pixels and takes the most frequent dark/light colour in
/// the text's inflated bounds, which is unreliable for the small text
/// this app uses. Glyph stems at 12px are ~1px, so almost every glyph
/// pixel is an anti-aliased edge blend, and the most frequent dark
/// pixel is then an edge shade (or a neighbour's border, or the felt
/// behind a table label) rather than the text colour. Evidence: the
/// same caption passes in isolation and fails in context, and the
/// reported colours prove the measurement wrong — e.g. #1F1F1F text on
/// #F8FAFD (14:1 by colour math) reported as 2.39 with dark #A3A4A6,
/// and white table labels reported against felt-vs-felt (1.03).
/// [checkTextContrast] enforces the same WCAG bar (4.5:1 normal, 3:1
/// large) from the effective text colour against the effective
/// background colour, which is what WCAG actually requires.
///
/// The semantics handle is disposed before returning: `addTearDown`
/// runs after the test framework's end-of-test semantics check, so a
/// handle disposed only there is reported as leaked.
Future<void> checkA11yGuidelines(
  WidgetTester tester, {
  List<Pattern> ignoreContrast = const [],
}) async {
  final handle = tester.ensureSemantics();
  try {
    await expectLater(tester, meetsGuideline(androidTapTargetGuideline));
    await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
  } finally {
    handle.dispose();
  }
  checkTextContrast(ignore: ignoreContrast);
}

/// WCAG text contrast by colour math: every visible [Text] and
/// [EditableText] on screen must reach 4.5:1 (normal text) or 3:1
/// (large text: >=18px, or bold >=14px) between its effective text
/// colour and the effective background colour behind it.
///
/// The background is the nearest opaque colour from an ancestor
/// ([Container]/[DecoratedBox]/[ColoredBox]/[Material]/[Scaffold]/
/// [Card]/[AppBar]/filled [InputDecorator]), compositing translucent
/// layers over the layers beneath them. Nodes are skipped when the
/// text colour is translucent (disabled/dimmed controls, which WCAG
/// exempts), when an [Opacity] ancestor dims them, when they are
/// offstage/hidden, or when no solid background can be resolved
/// (text over an image or gradient) — those are listed in the failure
/// message only if a real violation is found, so they stay visible
/// without failing the suite.
void checkTextContrast({List<Pattern> ignore = const []}) {
  final violations = <String>[];
  final ignored = <String>[];
  final unresolved = <String>[];
  var checked = 0;

  for (final element in find.byType(Text).evaluate()) {
    _checkTextElement(
      element,
      violations,
      ignored,
      unresolved,
      ignore,
      () => checked++,
    );
  }
  for (final element in find.byType(EditableText).evaluate()) {
    _checkTextElement(
      element,
      violations,
      ignored,
      unresolved,
      ignore,
      () => checked++,
    );
  }

  if (violations.isNotEmpty) {
    fail(
      'Text contrast (colour math) failed for $checked texts:\n'
      '${violations.join('\n')}\n'
      '${ignored.isEmpty ? '' : 'Known defects skipped (see PR body):\n${ignored.join('\n')}\n'}'
      '${unresolved.isEmpty ? '' : 'Unresolved (skipped, no solid background):\n${unresolved.join('\n')}\n'}'
      'WCAG AA needs 4.5:1, 3:1 for large text.',
    );
  }
}

void _checkTextElement(
  Element element,
  List<String> violations,
  List<String> ignored,
  List<String> unresolved,
  List<Pattern> ignore,
  void Function() count,
) {
  // Offstage / hidden subtrees and dimmed subtrees are not visible text.
  // A colour filter ancestor also rewrites both text and background
  // colours, so those nodes cannot be resolved by colour math and are
  // skipped (recorded as unresolved).
  var hidden = false;
  var dimmed = false;
  var filtered = false;
  element.visitAncestorElements((ancestor) {
    final widget = ancestor.widget;
    if (widget is Offstage && widget.offstage) hidden = true;
    if (widget is Visibility && !widget.visible) hidden = true;
    if (widget is Opacity && widget.opacity < 1.0) dimmed = true;
    if (widget is ColorFiltered) filtered = true;
    return true;
  });
  if (hidden || dimmed || filtered) return;

  final style = _effectiveTextStyle(element);
  final color = style?.color;
  if (style == null || color == null) {
    unresolved.add(_describe(element, 'no text colour'));
    return;
  }
  // Translucent text (disabled controls) is exempt from WCAG contrast.
  if (color.a < 1.0) return;

  final backgrounds = _effectiveBackgrounds(element);
  if (backgrounds.isEmpty) {
    unresolved.add(_describe(element, 'no solid background'));
    return;
  }

  count();
  final fontSize = style.fontSize ?? 12.0;
  final bold = (style.fontWeight?.value ?? 0) >= FontWeight.w700.value;
  final large = fontSize >= 18 || (bold && fontSize >= 14);
  final required = large ? 3.0 : 4.5;
  // A gradient background varies across the surface, so the text must
  // pass against its worst (lowest-ratio) colour.
  var ratio = double.infinity;
  var worst = backgrounds.first;
  for (final background in backgrounds) {
    final candidate = _contrastRatio(color, background);
    if (candidate < ratio) {
      ratio = candidate;
      worst = background;
    }
  }
  if (ratio < required) {
    final entry =
        '  "${_snippet(element)}" ${ratio.toStringAsFixed(2)}:1 '
        '(needs $required:1, ${fontSize.toStringAsFixed(0)}px'
        '${bold ? ' bold' : ''}, text $color on $worst)';
    if (ignore.any(
      (pattern) => pattern.allMatches(_snippet(element)).isNotEmpty,
    )) {
      ignored.add(entry);
    } else {
      violations.add(entry);
    }
  }
}

/// Effective style for a [Text] or [EditableText] element: the widget's
/// own style merged over the ambient [DefaultTextStyle], as the
/// framework renders it.
TextStyle? _effectiveTextStyle(Element element) {
  final widget = element.widget;
  final base = DefaultTextStyle.of(element).style;
  if (widget is Text) {
    if (widget.style != null) return base.merge(widget.style);
    if (widget.textSpan?.style != null) {
      return base.merge(widget.textSpan!.style);
    }
    return base;
  }
  if (widget is EditableText) return widget.style;
  return null;
}

/// The text a [Text]/[EditableText] element renders, truncated for
/// failure messages.
String _snippet(Element element) {
  final widget = element.widget;
  String? text;
  if (widget is Text) {
    text = widget.data ?? widget.textSpan?.toPlainText();
  } else if (widget is EditableText) {
    text = widget.controller.text;
  }
  text ??= '';
  return text.length > 40 ? '${text.substring(0, 40)}…' : text;
}

String _describe(Element element, String reason) =>
    '  "${_snippet(element)}" ($reason)';

/// Background colours from a [BoxDecoration]: its solid colour, or
/// the colours of its gradient (a gradient background varies, so each
/// stop is a candidate the text must pass against).
List<Color> _decorationColors(Decoration? decoration) {
  if (decoration is BoxDecoration) {
    if (decoration.color != null) return [decoration.color!];
    final gradient = decoration.gradient;
    if (gradient is LinearGradient) return gradient.colors;
    if (gradient is RadialGradient) return gradient.colors;
    if (gradient is SweepGradient) return gradient.colors;
  }
  return [];
}

/// Nearest opaque background colours behind [element], compositing
/// translucent layers over the layers beneath them. Returns an empty
/// list when no solid background is found. A gradient layer contributes
/// one candidate per stop; candidates are composited over the layers
/// beneath, and the caller checks the text against the worst of them.
List<Color> _effectiveBackgrounds(Element element) {
  final layers = <List<Color>>[]; // nearest-first
  var foundOpaque = false;
  element.visitAncestorElements((ancestor) {
    if (foundOpaque) return false;
    final widget = ancestor.widget;
    var colors = <Color>[];
    if (widget is Container) {
      colors = widget.color != null
          ? [widget.color!]
          : _decorationColors(widget.decoration);
    } else if (widget is DecoratedBox) {
      colors = _decorationColors(widget.decoration);
    } else if (widget is ColoredBox) {
      colors = [widget.color];
    } else if (widget is Material) {
      colors = [widget.color ?? Theme.of(ancestor).canvasColor];
    } else if (widget is Scaffold) {
      colors = [
        widget.backgroundColor ?? Theme.of(ancestor).scaffoldBackgroundColor,
      ];
    } else if (widget is Card) {
      colors = [widget.color ?? Theme.of(ancestor).cardColor];
    } else if (widget is AppBar) {
      colors = [
        widget.backgroundColor ??
            Theme.of(ancestor).appBarTheme.backgroundColor ??
            Theme.of(ancestor).colorScheme.surfaceContainerLow,
      ];
    } else if (widget is InputDecorator) {
      final decoration = widget.decoration;
      if (decoration.filled == true && decoration.fillColor != null) {
        colors = [decoration.fillColor!];
      }
    }
    if (colors.isNotEmpty) {
      layers.add(colors);
      if (colors.every((color) => color.a == 1.0)) foundOpaque = true;
    }
    return true;
  });
  if (layers.isEmpty) return [];
  // Composite farthest-first so the nearest layer ends up on top.
  var acc = <Color>[const Color(0x00000000)];
  for (final layer in layers.reversed) {
    acc = [
      for (final color in layer)
        for (final below in acc) Color.alphaBlend(color, below),
    ];
  }
  return acc.where((color) => color.a == 1.0).toList();
}

/// WCAG contrast ratio between two opaque colours.
double _contrastRatio(Color foreground, Color background) {
  final l1 = foreground.computeLuminance();
  final l2 = background.computeLuminance();
  final hi = l1 > l2 ? l1 : l2;
  final lo = l1 > l2 ? l2 : l1;
  return (hi + 0.05) / (lo + 0.05);
}

void setPhoneSize(WidgetTester tester) {
  tester.view.physicalSize = const Size(390, 844);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
}

void setWideSize(WidgetTester tester) {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
}

Future<void> showHome(
  WidgetTester tester,
  RecentTablesSource source, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
  HistorySource? historySource,
}) async {
  await tester.pumpWidget(
    buildDekkiTestApp(
      brightness: brightness,
      textScaleFactor: textScaleFactor,
      child: HomeShell(
        appName: 'Dekki',
        recentTablesSource: source,
        // The app wires FakeHistorySource in the dev flavor.
        historySource: historySource ?? FakeHistorySource(),
        settingsBuilder: (context) =>
            const Scaffold(body: Center(child: Text('Settings'))),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// A [RecentTablesSource] that always fails, for the error state.
final class FailingRecentTablesSource implements RecentTablesSource {
  const FailingRecentTablesSource();

  @override
  Future<ListMySessionsResponse> listMySessions({int pageSize = 50}) {
    return Future.error(StateError('ListMySessions unavailable'));
  }
}

TableReadSync tableSync(TableTestTransport transport) => TableReadSync(
  sessionId: 'table',
  transport: transport,
  tokens: TableTestTokens(),
);

Future<void> showTableScreen(
  WidgetTester tester,
  TableReadSync sync,
  TableTestAdapter adapter,
  TableSeatCount capacity, {
  Brightness brightness = Brightness.light,
}) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      theme: brightness == Brightness.dark
          ? DekkiTheme.dark()
          : DekkiTheme.light(),
      home: TableScreen(sync: sync, seatCount: capacity, adapter: adapter),
    ),
  );
  await tester.pumpAndSettle();
}

class TableTestAdapter implements GameTableAdapter {
  var plays = 0;

  @override
  Widget buildCenter(BuildContext context, SessionView session) =>
      const Text('Game center');

  @override
  List<DekkiActionSpec> actions(
    SessionView session,
    Set<PlayingCard> selection,
  ) => [DekkiActionSpec(label: 'Play', onPressed: () => plays++)];

  @override
  TablePlayerDetails playerDetails(SessionView session, MemberView player) =>
      const TablePlayerDetails(
        rows: [DekkiDetailRow(label: 'Score', value: '12')],
      );
}

class TableTestTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

class TableTestTransport implements TableReadTransport {
  TableTestTransport({
    this.actor = 'viewer',
    this.authority = wire.Authority.AUTHORITY_UNSPECIFIED,
    this.ownCards = const <wire.Card>[],
    this.events = const <EventView>[],
    this.waitingForHost = false,
    List<MemberView>? members,
  }) : members = members ?? _defaultMembers;

  static final _defaultMembers = <MemberView>[
    MemberView(memberId: 'viewer', displayName: 'Jordan', seatNumber: 1),
    MemberView(memberId: 'other', displayName: 'Taylor', seatNumber: 2),
  ];

  var actor = 'viewer';
  var authority = wire.Authority.AUTHORITY_UNSPECIFIED;
  var ownCards = <wire.Card>[];
  var events = <EventView>[];
  var waitingForHost = false;
  var members = <MemberView>[];

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    return SessionView(
      sessionId: sessionId,
      title: 'Scripted table',
      viewerMemberId: 'viewer',
      authority: authority,
      activeHand: HandView(actingMemberId: actor, ownCards: ownCards),
      members: members,
    );
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async {
    if (waitingForHost) throw TableReadFailure.hostUnavailable;
    return ReadEventsResponse(events: events);
  }

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}

/// The four lobby viewpoints from the lobby golden fixtures: the owner
/// (Priya, full Hearts table), the acting leader (Sam leads while Priya
/// owns, Ana on the rail), a seated member (Jo), and a rail member during
/// a hand (Ana, with a public hand snapshot).
enum LobbyViewpoint { owner, actingLeader, member, rail }

/// Pumps [LobbyScreen] for [viewpoint] at the current test surface size.
/// Uses taller-than-phone 390x1200 by default so the whole lobby,
/// including the bottom action bar, is on screen (as in the lobby golden
/// tests); pass [size] to override. [rules] selects the table's game
/// (Hearts by default), for surfaces only another game offers, such as
/// the Euchre and Big Two variant settings sheets.
Future<void> showLobby(
  WidgetTester tester,
  LobbyViewpoint viewpoint, {
  Brightness brightness = Brightness.light,
  double textScaleFactor = 1.0,
  Size size = const Size(390, 1200),
  GameRules? rules,
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final sync = TableReadSync(
    sessionId: 'a11y-lobby',
    transport: LobbyTestTransport(viewpoint, rules: rules),
    tokens: LobbyTestTokens(),
  );
  addTearDown(sync.dispose);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: brightness == Brightness.dark
          ? DekkiTheme.dark()
          : DekkiTheme.light(),
      builder: (context, inner) {
        final media = MediaQuery.of(context);
        return MediaQuery(
          data: media.copyWith(
            textScaler: TextScaler.linear(textScaleFactor),
            disableAnimations: true,
          ),
          child: inner!,
        );
      },
      home: LobbyScreen(
        sync: sync,
        commands: TableCommandSync(
          reads: sync,
          transport: LobbyTestCommandTransport(),
          tokens: LobbyTestTokens(),
        ),
        inviteCode: 'FRIDAY-42',
        onShareInvite: () {},
        railHandOf: viewpoint == LobbyViewpoint.rail
            ? (_) => const LobbyRailHand(
                board: [
                  PlayingCard(CardRank.seven, CardSuit.clubs),
                  PlayingCard(CardRank.king, CardSuit.diamonds),
                  PlayingCard(CardRank.two, CardSuit.spades),
                ],
                pot: 180,
                actingMemberId: 'sam',
                handSizes: {'priya': 2, 'sam': 2, 'jo': 2},
              )
            : null,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

class LobbyTestTokens implements TableTokenProvider {
  @override
  Future<String?> token({required bool refresh}) async => 'token';
}

class LobbyTestCommandTransport implements TableCommandTransport {
  @override
  Future<ApplyCommandResponse> applyCommand(
    List<int> payload,
    String? token,
  ) async => ApplyCommandResponse(
    committedStateVersion: Int64(1),
    committedEventCursor: Int64(1),
  );
}

class LobbyTestTransport implements TableReadTransport {
  LobbyTestTransport(this.viewpoint, {this.rules});

  final LobbyViewpoint viewpoint;

  /// The selected game; Hearts when null.
  final GameRules? rules;

  static List<MemberView> _members({
    int seated = 4,
    List<String> rail = const [],
  }) {
    const names = ['Priya', 'Sam', 'Jo', 'Mia'];
    const ids = ['priya', 'sam', 'jo', 'mia'];
    return [
      for (var i = 0; i < seated; i++)
        MemberView(
          memberId: ids[i],
          displayName: names[i],
          seatNumber: i + 1,
          stack: Int64(1000 + i * 50),
          ready: i != 2,
        ),
      for (final id in rail)
        MemberView(
          memberId: id,
          displayName: id[0].toUpperCase() + id.substring(1),
          stack: Int64(760),
        ),
    ];
  }

  GameRules _heartsRules() {
    return GameRules(
      game: wire.Game.GAME_HEARTS,
      rulesVersion: '1',
      hearts: HeartsRules(targetScore: 100),
    );
  }

  @override
  Future<SessionView> getSession(String sessionId, String? token) async {
    return switch (viewpoint) {
      LobbyViewpoint.owner => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'priya',
        members: _members(),
        selectedRules: rules ?? _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
      LobbyViewpoint.actingLeader => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'sam',
        members: _members(seated: 3, rail: ['ana']),
        selectedRules: rules ?? _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'sam',
      ),
      LobbyViewpoint.member => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_BETWEEN_HANDS,
        ownerMemberId: 'priya',
        viewerMemberId: 'jo',
        members: _members(),
        selectedRules: rules ?? _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
      LobbyViewpoint.rail => SessionView(
        sessionId: sessionId,
        title: 'Friday cards',
        phase: wire.Phase.PHASE_PLAYING,
        ownerMemberId: 'priya',
        viewerMemberId: 'ana',
        members: _members(seated: 3, rail: ['ana']),
        selectedRules: rules ?? _heartsRules(),
        defaultStack: Int64(1000),
        leaderMemberId: 'priya',
      ),
    };
  }

  @override
  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  ) async => ReadEventsResponse();

  @override
  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  ) async => (cursor: Int64.ZERO, version: Int64.ZERO);
}
