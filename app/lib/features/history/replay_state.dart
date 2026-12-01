import 'package:dekki/api/gen/dekki/card/v1/history.pb.dart';
import 'package:dekki/core/models/playing_card.dart';
import 'package:dekki/features/table/table_private_hand.dart';

/// The public table state a replay has shown so far.
///
/// Accumulated purely from the [EventView]s the API returned, in order.
/// Only card faces the server populated are kept: `visibleCards` on a
/// deal (the viewer's own cards) and `cards` on a reveal. Every other
/// member is tracked by dealt count only, so the viewer renders
/// face-down backs for them — never faces the API did not return.
class ReplayState {
  const ReplayState({
    this.boardCards = const [],
    this.ownCards = const [],
    this.dealtCounts = const {},
    this.revealedCards = const {},
    this.completed,
  });

  /// Board cards revealed so far, in reveal order.
  final List<PlayingCard> boardCards;

  /// The viewer's own cards, exactly as the API's `visibleCards` gave
  /// them. Empty when the replay has not dealt the viewer any faces.
  final List<PlayingCard> ownCards;

  /// Cards dealt per member, by member ID. Counts only — no faces.
  final Map<String, int> dealtCounts;

  /// Cards shown at showdown per member, by member ID.
  final Map<String, List<PlayingCard>> revealedCards;

  /// The hand's completion summary once the `HandCompleted` event has
  /// been applied.
  final HandSummary? completed;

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
    final faces = dealt.visibleCards
        .map(tablePlayingCard)
        .whereType<PlayingCard>()
        .toList();
    return copyWith(
      dealtCounts: counts,
      ownCards: faces.isEmpty ? ownCards : faces,
    );
  }

  ReplayState copyWith({
    List<PlayingCard>? boardCards,
    List<PlayingCard>? ownCards,
    Map<String, int>? dealtCounts,
    Map<String, List<PlayingCard>>? revealedCards,
    HandSummary? completed,
  }) {
    return ReplayState(
      boardCards: boardCards ?? this.boardCards,
      ownCards: ownCards ?? this.ownCards,
      dealtCounts: dealtCounts ?? this.dealtCounts,
      revealedCards: revealedCards ?? this.revealedCards,
      completed: completed ?? this.completed,
    );
  }

  /// Folds [events] up to [upTo] (exclusive) into the starting state.
  static ReplayState fold(List<EventView> events, int upTo) {
    var state = const ReplayState();
    for (var i = 0; i < upTo && i < events.length; i++) {
      state = state.apply(events[i]);
    }
    return state;
  }
}
