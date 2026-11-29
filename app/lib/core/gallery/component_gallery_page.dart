import 'package:material_ui/material_ui.dart';

import '../models/playing_card.dart';
import '../theme/dekki_theme.dart';
import '../widgets/dekki_action_bar.dart';
import '../widgets/dekki_hand_fan.dart';
import '../widgets/dekki_seat.dart';
import '../widgets/dekki_sheets.dart';
import '../widgets/dekki_status_banner.dart';
import '../widgets/playing_card_widget.dart';

/// Dev-flavor-only gallery route for visually reviewing every design-system
/// component against `docs/ui-mockups/index.html`.
class ComponentGalleryPage extends StatefulWidget {
  const ComponentGalleryPage({
    this.initialThemeMode = DekkiThemeMode.auto,
    this.onThemeModeChanged,
    super.key,
  });

  /// Route name registered only in the `dev` flavor.
  static const String routeName = '/gallery';

  final DekkiThemeMode initialThemeMode;
  final ValueChanged<DekkiThemeMode>? onThemeModeChanged;

  @override
  State<ComponentGalleryPage> createState() => _ComponentGalleryPageState();
}

class _ComponentGalleryPageState extends State<ComponentGalleryPage> {
  late DekkiThemeMode _themeMode;
  bool _staleFelt = false;

  Set<PlayingCard> _heartsSelected = <PlayingCard>{
    const PlayingCard(CardRank.queen, CardSuit.spades),
  };
  Set<PlayingCard> _euchreSelected = <PlayingCard>{};

  final FocusNode _seatFocusNode = FocusNode(debugLabel: 'GallerySeatFocus');

  static const List<PlayingCard> _heartsHand = <PlayingCard>[
    PlayingCard(CardRank.ace, CardSuit.clubs),
    PlayingCard(CardRank.nine, CardSuit.clubs),
    PlayingCard(CardRank.four, CardSuit.clubs),
    PlayingCard(CardRank.king, CardSuit.diamonds),
    PlayingCard(CardRank.ten, CardSuit.diamonds),
    PlayingCard(CardRank.six, CardSuit.diamonds),
    PlayingCard(CardRank.ace, CardSuit.hearts),
    PlayingCard(CardRank.jack, CardSuit.hearts),
    PlayingCard(CardRank.seven, CardSuit.hearts),
    PlayingCard(CardRank.three, CardSuit.hearts),
    PlayingCard(CardRank.queen, CardSuit.spades),
    PlayingCard(CardRank.eight, CardSuit.spades),
    PlayingCard(CardRank.two, CardSuit.spades),
  ];

  static const List<PlayingCard> _euchreHand = <PlayingCard>[
    PlayingCard(CardRank.ace, CardSuit.clubs),
    PlayingCard(CardRank.king, CardSuit.diamonds),
    PlayingCard(CardRank.jack, CardSuit.hearts),
    PlayingCard(CardRank.ten, CardSuit.spades),
    PlayingCard(CardRank.nine, CardSuit.spades),
  ];

  @override
  void initState() {
    super.initState();
    _themeMode = widget.initialThemeMode;
  }

  @override
  void dispose() {
    _seatFocusNode.dispose();
    super.dispose();
  }

  void _setThemeMode(DekkiThemeMode mode) {
    setState(() {
      _themeMode = mode;
    });
    widget.onThemeModeChanged?.call(mode);
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final passRemaining = 3 - _heartsSelected.length;

    return Scaffold(
      appBar: AppBar(title: const Text('Dekki Component Gallery')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Text('Theme (Light / Auto / Dark)', style: textTheme.titleMedium),
          const SizedBox(height: 8),
          SegmentedButton<DekkiThemeMode>(
            segments: const [
              ButtonSegment(value: DekkiThemeMode.light, label: Text('Light')),
              ButtonSegment(value: DekkiThemeMode.auto, label: Text('Auto')),
              ButtonSegment(value: DekkiThemeMode.dark, label: Text('Dark')),
            ],
            selected: <DekkiThemeMode>{_themeMode},
            onSelectionChanged: (selection) => _setThemeMode(selection.first),
          ),
          const SizedBox(height: 20),
          Text('Status banners', style: textTheme.titleMedium),
          const SizedBox(height: 8),
          const DekkiStatusBanner.sending(),
          const SizedBox(height: 6),
          const DekkiStatusBanner.stale(),
          const SizedBox(height: 6),
          const DekkiStatusBanner.waitingForHost(),
          const SizedBox(height: 20),
          Row(
            children: [
              Expanded(
                child: Text('Felt & Seats', style: textTheme.titleMedium),
              ),
              FilterChip(
                label: const Text('Stale felt'),
                selected: _staleFelt,
                onSelected: (value) => setState(() => _staleFelt = value),
              ),
            ],
          ),
          const SizedBox(height: 8),
          ClipRRect(
            borderRadius: BorderRadius.circular(16),
            child: DekkiFeltSurface(
              stale: _staleFelt,
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 16,
                ),
                child: Wrap(
                  spacing: 12,
                  runSpacing: 12,
                  alignment: WrapAlignment.center,
                  children: [
                    DekkiSeat(
                      playerName: 'Priya',
                      initials: 'P',
                      avatarColorIndex: 1,
                      cardCount: 2,
                      status: SeatStatus.toAct,
                      isDealer: true,
                      betAmount: 60,
                      focusNode: _seatFocusNode,
                      onTap: () => showDekkiDetailsSheet(
                        context: context,
                        playerName: 'Priya',
                        initials: 'P',
                        avatarColorIndex: 1,
                        statusSummary: 'to act · 2 cards · bet 60 · dealer',
                        openerFocusNode: _seatFocusNode,
                        rows: const [
                          DekkiDetailRow(label: 'Stack', value: '1,240'),
                          DekkiDetailRow(label: 'Bet this street', value: '60'),
                        ],
                      ),
                    ),
                    const DekkiSeat(
                      playerName: 'Sam',
                      initials: 'S',
                      avatarColorIndex: 2,
                      cardCount: 2,
                      status: SeatStatus.folded,
                    ),
                    const DekkiSeat(
                      playerName: 'Jo',
                      initials: 'J',
                      avatarColorIndex: 3,
                      cardCount: 2,
                      status: SeatStatus.allIn,
                      betAmount: 420,
                    ),
                    const DekkiSeat(
                      playerName: 'Mia',
                      initials: 'M',
                      avatarColorIndex: 4,
                      cardCount: 2,
                      status: SeatStatus.away,
                    ),
                    const DekkiSeat(
                      playerName: 'Leo',
                      initials: 'L',
                      avatarColorIndex: 5,
                      cardCount: 2,
                      compact: true,
                      betAmount: 30,
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 20),
          Text('Cards', style: textTheme.titleMedium),
          const SizedBox(height: 12),
          const Wrap(
            spacing: 12,
            runSpacing: 12,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              DekkiPlayingCard(
                card: PlayingCard(CardRank.ace, CardSuit.clubs),
                state: PlayingCardVisualState.playable,
              ),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.king, CardSuit.hearts),
                state: PlayingCardVisualState.unplayable,
              ),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.queen, CardSuit.spades),
                state: PlayingCardVisualState.selected,
                showSelectedCheck: true,
              ),
              DekkiPlayingCard(faceDown: true),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.ten, CardSuit.diamonds),
                size: PlayingCardSize.small,
              ),
              DekkiPlayingCard(
                card: PlayingCard(CardRank.ace, CardSuit.spades),
                size: PlayingCardSize.large,
              ),
            ],
          ),
          const SizedBox(height: 20),
          Text(
            'Hand fan — 13 cards (drag-to-select, max 3)',
            style: textTheme.titleMedium,
          ),
          const SizedBox(height: 4),
          Text(
            '${_heartsSelected.length} of 3 selected',
            style: DekkiTheme.tabular(textTheme.bodySmall),
          ),
          const SizedBox(height: 16),
          DekkiHandFan(
            cards: _heartsHand,
            selectedCards: _heartsSelected,
            maxSelection: 3,
            onSelectionChanged: (next) =>
                setState(() => _heartsSelected = next),
          ),
          const SizedBox(height: 20),
          Text(
            'Hand fan — 5 cards (tap-only, no drag)',
            style: textTheme.titleMedium,
          ),
          const SizedBox(height: 8),
          DekkiHandFan(
            cards: _euchreHand,
            selectedCards: _euchreSelected,
            maxSelection: 1,
            onSelectionChanged: (next) =>
                setState(() => _euchreSelected = next),
          ),
          const SizedBox(height: 20),
          Text('Action bar & help sheet', style: textTheme.titleMedium),
          const SizedBox(height: 8),
          DekkiActionBar(
            actions: [
              DekkiActionSpec(
                label: passRemaining == 0
                    ? 'Pass 3 cards'
                    : 'Pick $passRemaining more',
                onPressed: passRemaining == 0 ? () {} : null,
              ),
            ],
            help: const DekkiHelpSpec(
              shortText: 'Pass left · 3 cards',
              sheetTitle: 'Passing in Hearts',
              sheetBody:
                  'Before the first trick, pick three cards to pass to the '
                  'player on your left. Press and slide across the fan to '
                  'select multiple cards.',
            ),
          ),
          const SizedBox(height: 24),
        ],
      ),
    );
  }
}
