import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/features/table/table_private_hand.dart';

/// The public table state a replay has shown so far.
///
/// Accumulated purely from the [EventView]s the API returned, in order.
/// Only card faces the server populated are kept: `visibleCards` on the
/// viewer's own deal, `cards` on a play, and `cards` on a reveal. Every
/// other member is tracked by dealt count only, so the viewer renders
/// face-down backs for them — never faces the API did not return.
///
/// The viewer is the member whose deal carries `visibleCards`: the
/// server populates them only for the receiving player
/// (api/dekki/card/v1/history.proto). There is no viewer identity on
/// the API or in the app to thread in from upstream, so the viewer is
/// derived from the folded events themselves (see [fold]); faces on
/// any other member's deal are never adopted as the viewer's own cards.
class ReplayState {
  const ReplayState({
    this.boardCards = const [],
    this.ownCards = const [],
    this.dealtCounts = const {},
    this.playedCards = const {},
    this.revealedCards = const {},
    this.completed,
    this.viewerMemberId,
  });

  /// Board cards revealed so far, in reveal order.
  final List<PlayingCard> boardCards;

  /// The viewer's own cards, exactly as the API's `visibleCards` gave
  /// them for the viewer's deal. Empty when the replay has not dealt
  /// the viewer any faces.
  final List<PlayingCard> ownCards;

  /// Cards dealt per member, by member ID. Counts only — no faces.
  final Map<String, int> dealtCounts;

  /// Cards played face-up per member, by member ID, in play order.
  ///
  /// A play is the public face a trick-taking hand returns
  /// (`CardsPlayed` is the trick zone in the server's replay
  /// projection); without folding it, a Hearts/Big Two/Euchre replay
  /// felt shows only an empty board while the step text names the
  /// played faces. Plays accumulate: the replay carries no
  /// trick-complete event to clear them by, so this is every face
  /// played up to the folded step, not a claim about the current
  /// trick.
  final Map<String, List<PlayingCard>> playedCards;

  /// Cards shown at showdown per member, by member ID.
  final Map<String, List<PlayingCard>> revealedCards;

  /// The hand's completion summary once the `HandCompleted` event has
  /// been applied.
  final HandSummary? completed;

  /// The member whose dealt faces these are — the member of the first
  /// deal in the folded events carrying non-empty `visibleCards`.
  /// Null when no folded deal carried faces.
  final String? viewerMemberId;

  /// Returns the state after applying [event], or this state unchanged
  /// for events that carry no public table state.
  ReplayState apply(EventView event) {
    return switch (event.whichEvent()) {
      EventView_Event.boardRevealed => copyWith(
        boardCards: [
          ...boardCards,
          ...event.boardRevealed.cards
              .map(tablePlayingCard)
              .whereType<PlayingCard>(),
        ],
      ),
      EventView_Event.cardsDealt => _applyDealt(event.cardsDealt),
      EventView_Event.cardsPlayed => copyWith(
        playedCards: {
          ...playedCards,
          event.cardsPlayed.memberId: [
            ...?playedCards[event.cardsPlayed.memberId],
            ...event.cardsPlayed.cards
                .map(tablePlayingCard)
                .whereType<PlayingCard>(),
          ],
        },
      ),
      EventView_Event.cardsRevealed => copyWith(
        revealedCards: {
          ...revealedCards,
          event.cardsRevealed.memberId: event.cardsRevealed.cards
              .map(tablePlayingCard)
              .whereType<PlayingCard>()
              .toList(),
        },
      ),
      EventView_Event.handCompleted => copyWith(
        completed: event.handCompleted.summary,
      ),
      _ => this,
    };
  }

  ReplayState _applyDealt(CardsDealt dealt) {
    final counts = Map<String, int>.of(dealtCounts);
    counts[dealt.memberId] = dealt.count;
    // Faces are the viewer's own only when this deal is the viewer's.
    // Without a known viewer, or on any other member's deal, faces are
    // never adopted as own cards: a future projection (#55) returning
    // another member's faces must not silently show them as "Your
    // cards".
    final isViewer = viewerMemberId != null && dealt.memberId == viewerMemberId;
    final faces = isViewer
        ? dealt.visibleCards
              .map(tablePlayingCard)
              .whereType<PlayingCard>()
              .toList()
        : const <PlayingCard>[];
    return copyWith(
      dealtCounts: counts,
      ownCards: faces.isEmpty ? ownCards : faces,
    );
  }

  ReplayState copyWith({
    List<PlayingCard>? boardCards,
    List<PlayingCard>? ownCards,
    Map<String, int>? dealtCounts,
    Map<String, List<PlayingCard>>? playedCards,
    Map<String, List<PlayingCard>>? revealedCards,
    HandSummary? completed,
    String? viewerMemberId,
  }) {
    return ReplayState(
      boardCards: boardCards ?? this.boardCards,
      ownCards: ownCards ?? this.ownCards,
      dealtCounts: dealtCounts ?? this.dealtCounts,
      playedCards: playedCards ?? this.playedCards,
      revealedCards: revealedCards ?? this.revealedCards,
      completed: completed ?? this.completed,
      viewerMemberId: viewerMemberId ?? this.viewerMemberId,
    );
  }

  /// Folds [events] up to [upTo] (exclusive) into the starting state.
  ///
  /// The viewer is derived from the folded prefix unless [viewerMemberId]
  /// is given explicitly: the member of the first deal carrying
  /// non-empty `visibleCards` (see [viewerMemberIdOf]).
  static ReplayState fold(
    List<EventView> events,
    int upTo, {
    String? viewerMemberId,
  }) {
    final limit = upTo.clamp(0, events.length);
    final viewer = viewerMemberId ?? viewerMemberIdOf(events, limit);
    var state = ReplayState(viewerMemberId: viewer);
    for (var i = 0; i < limit; i++) {
      state = state.apply(events[i]);
    }
    return state;
  }

  /// The member of the first deal in [events] (up to [upTo], when given)
  /// carrying non-empty `visibleCards`, or null when no deal carries
  /// faces. The server populates `visibleCards` only for the receiving
  /// player, so that member is the viewer.
  static String? viewerMemberIdOf(List<EventView> events, [int? upTo]) {
    final limit = (upTo ?? events.length).clamp(0, events.length);
    for (var i = 0; i < limit; i++) {
      final event = events[i];
      if (event.whichEvent() == EventView_Event.cardsDealt &&
          event.cardsDealt.visibleCards.isNotEmpty) {
        return event.cardsDealt.memberId;
      }
    }
    return null;
  }
}
