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
the owner. Per-member presence is the projection's `MemberView.away`
mark (#75): the lobby shows "Owner · Away" / "On the rail · Away" and
explains a filling-seats start gate by who is waiting and who is away,
but never claims a member is "Connected" — `away == false` does not
prove it. Service-side presence maintenance (leadership moving to an
acting leader while the owner is away) remains open on #87; until it
lands the projected leader is the owner in practice, and an away leader
reads as away rather than as about to start. Remaining projection gaps
are recorded in `lobby_view_model.dart`, not guessed at in the UI.
