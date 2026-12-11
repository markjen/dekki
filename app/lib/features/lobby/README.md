Pre-hand table lobby, seating, and ready controls (owned by #87).

- `lobby_view_model.dart` — pure derivation from one `SessionView`:
  seats, rail, leader, start gate with its reason, Share invite
  visibility, game label and settings summary, and the rail hand snapshot.
- `game_settings.dart` — per-game settings for Choose game and the
  `GameRules` each choice sends with `select_game`.
- `lobby_screen.dart` — the lobby screen over `TableReadSync` /
  `TableCommandSync`: seat list with the ★ leader, rail, Share invite
  until seats fill, Start hand / Ready, Choose game with settings inline,
  table menu (leader: Chips, Move deal, End hand during a hand; owner:
  rotate invite, archive; everyone: leave), and the rail view during a
  hand (public plays only).
- `report_name_validation.dart` — display-name and table-title
  validation for the report flow (#71).

No TLA+ model is needed for this feature: it presents modelled state and
sends the commands #56/#58/#63 already model. The current leader comes
from the projection's `leader_member_id` (#570), never approximated as
the owner. Gaps where the #73 projection does not yet deliver what the
mockups show (per-member presence, Hold'em seat count on the wire, the
live hand view for the rail) are recorded in `lobby_view_model.dart`
and the #87 PR, not guessed at in the UI.
