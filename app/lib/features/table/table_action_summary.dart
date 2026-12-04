import '../../api/gen/dekki/card/v1/common.pb.dart' show Card;
import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/holdem.pbenum.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';
import 'table_private_hand.dart' show tablePlayingCard;

/// Summarizes completed public actions. Only play and reveal events
/// supply card faces to the announcement.
String? tableActionSummary(EventView event, SessionView session) {
  switch (event.whichEvent()) {
    case EventView_Event.cardsPlayed:
      final play = event.cardsPlayed;
      final playedCards = _publicCardNames(play.cards, fallback: 'cards');
      return '${_playerName(session, play.memberId)} played $playedCards';
    case EventView_Event.cardsRevealed:
      final reveal = event.cardsRevealed;
      final revealedCards = _publicCardNames(reveal.cards, fallback: 'a card');
      return '${_playerName(session, reveal.memberId)} revealed $revealedCards';
    case EventView_Event.wager:
      final wager = event.wager;
      final action = switch (wager.kind) {
        BetKind.BET_KIND_CHECK => 'checked',
        BetKind.BET_KIND_CALL => 'called',
        BetKind.BET_KIND_BET => 'bet',
        BetKind.BET_KIND_RAISE => 'raised',
        BetKind.BET_KIND_FOLD => 'folded',
        BetKind.BET_KIND_ALL_IN => 'went all-in',
        _ => null,
      };
      return action == null
          ? null
          : '${_playerName(session, wager.memberId)} $action';
    case EventView_Event.handCompleted:
      return 'Hand completed';
    default:
      return null;
  }
}

String _publicCardNames(List<Card> cards, {required String fallback}) {
  final names = cards
      .map(tablePlayingCard)
      .nonNulls
      .map((card) => card.accessibleName)
      .join(', ');
  return names.isEmpty ? fallback : names;
}

String _playerName(SessionView session, String memberId) {
  for (final member in session.members) {
    if (member.memberId == memberId && member.displayName.isNotEmpty) {
      return member.displayName;
    }
  }
  return 'A player';
}
