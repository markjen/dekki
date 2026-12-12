Hand history, replay viewer, and ledger history UI (owned by #99).

## Files

- `history_source.dart` — the `HistorySource` seam over the #86 APIs
  (`ListMySessions`, `ListHands`, `GetHand`, `ListChipEntries`), the
  `GrpcHistorySource` adapter over the generated client, the
  `FakeHistorySource` (dev flavor + tests), and the
  `UnavailableHistorySource` fallback for a shell built without a
  history source.
- `history_formatting.dart` — pure display helpers: game names, dates,
  chip deltas, ledger titles, hand grouping, replay step descriptions.
- `replay_state.dart` — pure fold of replay `EventView`s into the public
  table state shown on the felt. Only faces the API returned are kept.
- `history_page.dart` — the History tab: resumable and archived tables,
  paginated, with empty and error states.
- `table_history_page.dart` — one table's Hands (grouped by game and
  date) and Chips (running balance with reason and linked hand).
- `hand_replay_page.dart` — step-through replay viewer. Read-only: it
  reuses the shared table framework (`DekkiFeltSurface`,
  `DekkiPlayingCard`) with no actions and no live sync, and shows only
  what the API returns — the viewer's own cards from `visibleCards`,
  played cards in trick-taking games, counts with face-down backs for
  everyone else, revealed cards at showdown.
- `history_views.dart` — shared empty/error/load-more views.

## Seams and limits

- All four history RPCs are implemented server-side. `ListMySessions`
  uses the account index added in #257, and `GetHand` replays through
  the #55 visibility function. The app wires the live source in
  staging/prod (`TableServiceInviteServices` implements
  `HistorySource` over the authenticated table-service client; see
  `app/lib/app.dart`) and `FakeHistorySource` in the dev flavor. A
  participant's own dealt cards still depend on authoritative
  card-movement recording in game flow (#73, via #86): until then the
  replay shows the public faces the API returns and counts for the
  rest, with no client-side reveal.
- The history API carries no member display names, so actors are
  labelled by member ID throughout. A member directory (or names in
  the hand response) is a follow-up.
- Live rejoin from a resumable table is owned by the table flow
  (#73/#80); tapping a table here opens its history. A full
  `TableScreen` reuse for replay would need a replay-backed
  `TableReadSync` and is out of scope for this slice.

No TLA+ model: presentation only, no game rules or shared/durable
state change.
