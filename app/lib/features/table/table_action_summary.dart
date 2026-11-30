import '../../api/gen/dekki/card/v1/history.pb.dart';
import '../../api/gen/dekki/card/v1/holdem.pbenum.dart';
import '../../api/gen/dekki/card/v1/table.pb.dart';

/// Summarizes completed public actions without reading any card faces.
String? tableActionSummary(EventView event, SessionView session) {
  switch (event.whichEvent()) {
    case EventView_Event.cardsPlayed:
      return '${_playerName(session, event.cardsPlayed.memberId)} played cards';
    case EventView_Event.cardsRevealed:
      return '${_playerName(session, event.cardsRevealed.memberId)} revealed a card';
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

String _playerName(SessionView session, String memberId) {
  for (final member in session.members) {
    if (member.memberId == memberId && member.displayName.isNotEmpty) {
      return member.displayName;
    }
  }
  return 'A player';
}
