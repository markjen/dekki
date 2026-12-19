# API reference

Every RPC and message in `dekki.card.v1` and `dekki.nearby.v1`, with the
proto file it lives in. Field-level detail is in the proto doc comments;
messages in `table.proto`, `history.proto`, `account.proto` and
`big_two.proto` do not have proto comments yet — those are a follow-up
to #105 (see [compatibility](compatibility.md#changelog)) — but they
are documented here.

## `CardTableService` — `api/dekki/card/v1/service.proto`

One service for cloud and local play. Every RPC is a Connect unary
`POST /dekki.card.v1.CardTableService/<Method>` and requires
`Authorization: Bearer <token>` — except `GetRuleCatalog`, which is
unauthenticated.

| RPC | Request | Response | Notes |
| --- | --- | --- | --- |
| `CreateSession` | `CreateSessionRequest` | `CreateSessionResponse` | Create a table as its owner. Idempotent on `request_id`. |
| `ResolveInvite` | `ResolveInviteRequest` | `ResolveInviteResponse` | Resolve a join code to its title without joining. |
| `JoinSession` | `JoinSessionRequest` | `JoinSessionResponse` | Join with a join code. |
| `GetRuleCatalog` | `GetRuleCatalogRequest` | `GetRuleCatalogResponse` | The rule catalog. No authentication or membership required. Currently the interop fixture. |
| `GetSession` | `GetSessionRequest` | `GetSessionResponse` | The authorized view of one session. Members only. |
| `ApplyCommand` | `ApplyCommandRequest` | `ApplyCommandResponse` | Apply one command, atomically and idempotently. |
| `ReadEvents` | `ReadEventsRequest` | `ReadEventsResponse` | Events after a cursor; a stale cursor returns a snapshot. |
| `ReportName` | `ReportNameRequest` | `ReportNameResponse` | Report a display name or table title (#71). |
| `BlockMember` | `BlockMemberRequest` | `BlockMemberResponse` | Block a member, per-account (#71). |
| `UnblockMember` | `UnblockMemberRequest` | `UnblockMemberResponse` | Unblock a member (#71). |
| `ListMySessions` | `ListMySessionsRequest` | `ListMySessionsResponse` | The caller's sessions, resumable and archived (history-only for a member who left), in session-ID order. |
| `ListHands` | `ListHandsRequest` | `ListHandsResponse` | Hand summaries for one session. |
| `GetHand` | `GetHandRequest` | `GetHandResponse` | One hand's summary and events. |
| `ListChipEntries` | `ListChipEntriesRequest` | `ListChipEntriesResponse` | Chip ledger entries for one session. |

## Sessions, invites and members — `api/dekki/card/v1/table.proto`

- **`GameRules`** — `game`, `rules_version` (string, e.g. `"1"`), and
  exactly one of `hold_em`, `hearts`, `big_two`, `euchre`. Pins the
  game and rules version for a run.
- **`CreateSessionRequest`** — `request_id` (idempotency key), `title`,
  `display_name` (the creator's name at the table).
- **`CreateSessionResponse`** — `session` (the view) and `join_code`
  (the minted code, owner only).
- **`ResolveInviteRequest`** — `join_code`.
- **`ResolveInviteResponse`** — `title` and `authority` (cloud or
  local) of the table the code opens.
- **`JoinSessionRequest`** — `request_id`, `join_code`, `display_name`.
- **`JoinSessionResponse`** — `session`.
- **`GetRuleCatalogRequest`** — empty.
- **`GetRuleCatalogResponse`** — `options`, one `RuleOption` per game.
- **`RuleOption`** — `defaults` (`GameRules`), `min_players`,
  `max_players`, `uses_betting`.
- **`GetSessionRequest`** — `session_id`.
- **`GetSessionResponse`** — `session`.
- **`ReportReason`** — `UNSPECIFIED`, `OFFENSIVE_NAME`,
  `IMPERSONATION`, `SPAM`, `OTHER`.
- **`ReportNameRequest`** — `request_id`, `session_id`,
  `reported_member_id` (empty means the report targets the table title),
  `reason`, `detail` (free text, at most 500 characters).
- **`ReportNameResponse`** — `report_id`.
- **`BlockMemberRequest`** — `request_id`, `session_id`, `member_id`
  (the member to block; they may already have left or been removed).
  Blocking is per-account: it hides the blocked member from the
  caller's Recent tables and refuses shared new tables in either
  direction, without removing anyone already seated.
- **`BlockMemberResponse`** — `blocked` (the resulting state).
- **`UnblockMemberRequest`** — `request_id`, `session_id`, `member_id`.
- **`UnblockMemberResponse`** — `blocked` (the resulting state).
- **`SessionView`** — `session_id`, `title`, `state_version`,
  `event_cursor`, `authority_epoch`, `authority`, `phase`,
  `owner_member_id`, `viewer_member_id`, `members`, `selected_rules`,
  `active_hand`, `join_code` (owner only),
  `default_stack`, `game_run_id`, `game_scores`, `leader_member_id`,
  `saved_run_scores`, and `turn_timer_seconds` — the host turn-timer
  table setting (#581): 15, 30, 60 or 120 seconds per turn, absent
  when the timer is off (the default). It is the setting the next
  deal pins, not a deadline; a running turn's deadline is
  `HandView.turn_deadline_unix_ms`; `chip_limits` (below); and
  `computer_seats` — the one-based seat numbers held by computer
  players, in seat order; those seats hold no member, so they never
  appear in `members`. Empty from older servers.
- **`ChipLimits`** — `table_maximum` (the largest stack a host grant
  may leave), `ceiling` (the most chips the table may ever issue) and
  `issued` (chips issued so far), so a client can explain an
  over-limit grant before sending it. Absent from older servers.
- **`MemberView`** — `member_id`, `display_name`, `seat_number`
  (absent on the rail), `stack`, `ready`, `blocked_by_viewer`
  (whether the viewer blocked this member, #71; the reverse is never
  revealed).
- **`HandView`** — `hand_id`, `rules`, `stage`, `acting_member_id`,
  `acting_seat_number` (the acting player's table seat, member or
  computer, so clients can ring that seat; absent when nobody is to
  act and from older servers),
  `own_cards`, `board`, `current_play`, `legal_actions`, `pots`,
  `shuffle_commitment` (commitment only, never the order),
  `street_commitments`, `scores`, `game_run_id`. The `stage` vocabulary
  is per game: Hearts `passing` / `playing` / `complete`; Euchre
  `bid-round-one` / `bid-round-two` / `dealer-discard` /
  `declare-alone` / `play` / `complete`; Big Two `playing` /
  `complete`; Hold'em `preflop` / `flop` / `turn` / `river` /
  `complete`. `turn_deadline_unix_ms` is absent until the host timer
  lands (#75) — absent means "no timer", never an invented deadline.
  Hold'em also fills `folded_member_ids` (members who folded this hand,
  in seat order) and, while the hand is in play, `hand_contributions`
  (each dealt-in member's total chips put in this hand, blinds
  included; mid-street these can exceed the pot total by the current
  street's uncalled excess, which the pots leave out). Once the hand is
  complete `hand_contributions` is empty and each pot names its
  `winner_member_ids` (#367). Other games leave all three empty.
- **`LegalAction`** — exactly one of `play_cards`, `pass_cards`,
  `pass_turn`, `choose_trump`, `discard`, `check`, `call`, `wager`,
  `fold`, `all_in`. The generic per-game view of a legal action; the
  per-game views carry the same actions with game-specific detail.

## Commands — `api/dekki/card/v1/commands.proto`

- **`ApplyCommandRequest`** — `session_id`, `request_id`,
  `expected_state_version`, `authority_epoch`, `expected_turn_token`
  (0 = no turn-token check), and exactly one command: `select_game`,
  `set_seat`, `set_ready`, `start_hand`, `adjust_stack`, `act`,
  `rotate_invite`, `archive`, `set_default_stack`, `restore`,
  `leave_session`, `bulk_adjust_stack`, `remove_member`, `end_hand`,
  `reset_chips`, `move_deal`, `set_euchre_config`,
  `set_big_two_config`, `set_turn_timer`, `add_computer_seat`,
  `remove_computer_seat`. See
  [permissions](permissions.md) for who may
  send each.
- **`ApplyCommandResponse`** — `committed_state_version`,
  `committed_event_cursor`, and a fresh `session` view. The receipt is
  stable on replay. The `session` view is absent when the command retired
  the caller (a `LeaveSession` between hands): the receipt still proves
  the committed membership change (#354).
- **`SeatChange`** — `member_id`, optional `seat_number` (omission
  moves the member to the rail). Leader only, except that a seated
  member naming themselves with no seat stands up to the rail
  between hands.
- **`SetReady`** — `ready`.
- **`RemoveMember`** — `member_id`. Owner only, between hands.
- **`MoveDeal`** — `seat_number` (1-based flow seat). Leader only,
  always available in any phase. The moved seat is the rotation
  origin: it deals the next hand when the table is between hands, and
  the seat after it deals when a hand is in progress or just settled.
- **`AdjustStack`** — `member_id`, `delta` (signed chips), `reason`
  (required, non-empty), `kind`. Leader only, between hands.
- **`AdjustKind`** — `UNSPECIFIED` (refused), `GRANT` (adds chips,
  positive delta), `CORRECTION` (either sign), `REMOVAL` (takes chips,
  negative delta).
- **`BulkAdjustStack`** — `adjustments` (non-empty, at most 100);
  applied atomically or refused as a whole. Leader only, between hands.
- **`SetTurnTimer`** — optional `seconds`: 15, 30, 60 or 120 seconds
  per turn; absent turns the timer off (the default). Any other value
  is refused and changes nothing. Owner or acting leader, between
  hands only (#581): the hand in progress keeps the timer it was
  dealt under and a change takes effect at the next deal. The
  current setting rides on `SessionView.turn_timer_seconds`.
- **`ComputerSeatChange`** — `seat_number` (1-based). Sent as
  `add_computer_seat` to fill an empty seat with a computer player
  or `remove_computer_seat` to empty one (#1563, #1564). Acting
  leader only, between hands only; adding is refused for a game
  played for chips (Hold'em) and for an occupied or out-of-range
  seat, removing when the seat holds no computer player. Filled
  seats appear in `SessionView.computer_seats`.
- **`TurnCommand`** — `hand_id` and exactly one per-game action:
  `hearts`, `hold_em`, `big_two`, `euchre`. The generic turn actions
  (tags 2–11) are reserved and never reused (#168).

## History and events — `api/dekki/card/v1/history.proto`

- **`ReadEventsRequest`** — `session_id`, `after_cursor`,
  `limit` (default 100, max 500).
- **`ReadEventsResponse`** — `events`, `next_cursor`, `has_more`,
  `reset_snapshot` (a full `SessionView` when the cursor is stale),
  `head_view` (when the page reaches the head).
- **`EventView`** — `cursor`, `state_version`, optional `hand_id`, and
  exactly one event: `game_selected`, `hand_started`, `cards_dealt`,
  `cards_played`, `wager`, `hand_completed`, `chip_entry`,
  `session_changed`, `board_revealed`, `rule_progress`,
  `cards_revealed`, `private_card_move`.
  Public card events carry `hand_id` and only faces every member may
  see (#452): each face-up play (Hearts and Euchre cards, Big Two
  combinations) is one `cards_played`, Hold'em flop, turn and river are
  each one `board_revealed` in deal order, and each hand shown at a
  showdown is one `cards_revealed`. Private passes, the Euchre dealer's
  discard, burns, folded and mucked hands never appear in an event.
- **`GameSelected`** — `rules`, `game_run_id`.
- **`HandStarted`** — `rules`, `shuffle_commitment`.
- **`CardsDealt`** — `member_id`, `count`, `visible_cards` (populated
  only for the receiving player).
- **`CardsRevealed`** — `member_id`, `cards`.
- **`PrivateCardMove`** — `member_id`, optional
  `recipient_member_id`, `count`, `visible_cards` (only when the pinned
  rule projection authorizes the faces).
- **`RuleProgress`** — `stage`, optional `acting_member_id`, optional
  `trump`.
- **`SessionChanged`** — empty; the session changed.
- **`HandCompleted`** — `summary` (`HandSummary`).
- **`HandOutcome`** — `UNSPECIFIED`, `PLAYED`, `VOID`.
- **`HandSummary`** — `hand_id`, `hand_number`, `rules`, `outcome`,
  `awards` (`MemberAmount`), `scores` (`GameScore`), `game_run_id`,
  `completed_at_unix_ms`.
- **`ChipEntryKind`** — `UNSPECIFIED`, `HOST_ADJUSTMENT`,
  `CONTRIBUTION`, `AWARD`, `REFUND`.
- **`ChipEntry`** — `entry_id`, `session_id`, optional `hand_id`,
  `member_id`, `delta`, `balance_after`, `reason`, `kind`,
  `event_cursor`, optional `actor_member_id` (absent for system entries).
- **`ListMySessionsRequest`** — `page_token`, `page_size` (default 50,
  max 100).
- **`ListMySessionsResponse`** — `sessions`, `next_page_token`.
- **`SessionSummary`** — `session_id`, `title`, `phase`,
  `updated_at_unix_ms` (the table's last committed change; never moves
  backwards; 0 for a table created before activity times were recorded).
- **`ListHandsRequest`** — `session_id`, `page_token`, `page_size`.
- **`ListHandsResponse`** — `hands`, `next_page_token`.
- **`GetHandRequest`** — `session_id`, `hand_id`, `page_token`,
  `page_size`.
- **`GetHandResponse`** — `hand`, `events`, `next_page_token`.
- **`ListChipEntriesRequest`** — `session_id`, `page_token`,
  `page_size`.
- **`ListChipEntriesResponse`** — `entries`, `next_page_token`.

## Shared types and errors — `api/dekki/card/v1/common.proto`

- **`Game`** — `UNSPECIFIED`, `TEXAS_HOLD_EM`, `HEARTS`, `BIG_TWO`,
  `EUCHRE`.
- **`Rank`** — `UNSPECIFIED`, `TWO` (2) through `ACE` (14). The numeric
  value is the face value; game modules may order ranks differently.
- **`Suit`** — `UNSPECIFIED`, `CLUBS`, `DIAMONDS`, `HEARTS`, `SPADES`.
- **`Card`** — `rank`, `suit`. A single-deck game has no duplicates,
  so a card is its own identity.
- **`CardList`** — `cards`, in play order.
- **`Empty`** — no payload.
- **`Authority`** — `UNSPECIFIED`, `CLOUD`, `LOCAL`.
- **`Phase`** — `UNSPECIFIED`, `BETWEEN_HANDS`, `PLAYING`, `ARCHIVED`.
- **`MemberAmount`** — `member_id`, `amount` (chips).
- **`GameScore`** — `member_ids`, `points` (may be negative; shared by
  a group, e.g. a Euchre team).
- **`PlayedCards`** — `member_id`, `cards`.
- **`CardSelection`** — `eligible_cards`, `min_cards`, `max_cards`.
- **`ErrorReason`** — `UNSPECIFIED`, `STALE_VERSION`, `NOT_YOUR_TURN`,
  `ILLEGAL_CARD`, `INVITE_INACTIVE`, `RATE_LIMITED`, `INVALID_PHASE`,
  `NOT_AUTHORIZED`, `IDEMPOTENCY_CONFLICT`, `ILLEGAL_WAGER`,
  `AUTHORITY_UNAVAILABLE`, `INVALID_NAME`, `BLOCKED_MEMBER`. See
  [errors](errors.md).
- **`ErrorInfo`** — `reason`, `domain` (always `dekki.card.v1`),
  `metadata` (always includes `method`; stale-version errors add
  `current_version`; name errors add `name_kind` and `name_reason`).

## Texas Hold'em — `api/dekki/card/v1/holdem.proto`

- **`HoldEmRules`** — `small_blind`, `big_blind`, `starting_stack`
  (default per-seat stack; not yet wired to the module config, #64).
  All `uint64`; ProtoJSON encodes them as strings.
- **`Pot`** — `amount`, `eligible_member_ids`, `winner_member_ids`,
  `is_refund`. Winners are empty while the hand is in play. Once it is
  complete they are the tied best eligible hands at showdown (in
  odd-chip order), the sole remaining member on a fold win (one pot, the
  whole amount), or the sole contributor a refund pot returns to (#367).
  `is_refund` marks that last case (#79): a sole eligible refund
  recipient names the same single member as a sole eligible winner, so
  the flag is what tells them apart. It is false for in-play pots and
  fold wins.
- **`CallOption`** — `additional_chips`.
- **`WagerOption`** — `min_street_total`, `max_street_total`
  (cumulative street totals).
- **`AllInOption`** — `street_total`.
- **`BettingEvent`** — `member_id`, `kind`, `additional_chips`,
  `street_total`.
- **`BetKind`** — `UNSPECIFIED`, `BLIND`, `CHECK`, `CALL`, `BET`,
  `RAISE`, `FOLD`, `ALL_IN`.
- **`HoldEmPhase`** — `UNSPECIFIED`, `PREFLOP`, `FLOP`, `TURN`,
  `RIVER`, `SHOWDOWN`, `COMPLETE`.
- **`HoldEmLegalAction`** — exactly one of `check`, `call`, `wager`,
  `fold`, `all_in`, with the ranges the engine computes.
- **`HoldEmReveal`** — `seat` (1-based), `hole_cards`, `hand_name`
  (e.g. `"Royal Flush"`; empty when mucked), `shown`.
- **`HoldEmAward`** — `seat`, `amount`. Awards sum to the pot.
- **`HoldEmView`** — `phase`, `button_seat`, `small_blind_seat`,
  `big_blind_seat`, `turn_seat`, `current_bet`, `last_full_raise`,
  `small_blind`, `big_blind`, `board`, `own_cards`, `pots`,
  `legal_actions`, `street_commitments`, `reveals`, `awards`,
  `fold_win_seat` (0 unless the hand ended by fold win). Seats are
  1-based; 0 means no seat.
- **`HoldEmCommand`** — exactly one of `check`, `call`, `wager_to`
  (total chips committed on the current street), `fold`, `all_in`.

## Hearts — `api/dekki/card/v1/hearts.proto`

- **`HeartsRules`** — `target_score` (0 means the default of 100).
- **`HeartsCommand`** — exactly one of `pass_cards` (exactly three
  cards) or `play_card`.
- **`HeartsPassDirection`** — `UNSPECIFIED`, `LEFT`, `RIGHT`, `ACROSS`,
  `HOLD`.
- **`HeartsPhase`** — `UNSPECIFIED`, `PASSING`, `PLAYING`, `COMPLETE`.
- **`HeartsIllegalReason`** — `UNSPECIFIED` (legal), `NOT_YOUR_TURN`,
  `NOT_IN_HAND`, `MUST_FOLLOW_SUIT`, `MUST_LEAD_TWO_OF_CLUBS`,
  `HEARTS_NOT_BROKEN`, `NO_POINTS_ON_FIRST_TRICK`, `WRONG_PHASE`,
  `ALREADY_PASSED`, `DUPLICATE_PASS_CARD`.
- **`HeartsCardLegality`** — `card`, `legal`, `illegal_reason`,
  `led_suit` (only for `MUST_FOLLOW_SUIT`), `explanation`
  (human-readable, e.g. `"Must follow ♦"`).
- **`HeartsTrickCard`** — `seat` (1–4), `card`.
- **`HeartsView`** — `phase`, `pass_direction`, `hand_number`,
  `match_scores` (seat order), `target_score`, `leader_seat`,
  `turn_seat`, `trick`, `trick_number`, `hearts_broken`, `hand`
  (viewer's own, sorted lowest first; empty for the rail),
  `card_legality`, `hand_sizes` (counts only), `taken_points`,
  `taken_counts`, `passed`, `hand_scores`, `match_over`, `winners`
  (every seat tied for the lowest), `moon_shooter_seat` (0 when no
  one shot the moon).

## Big Two — `api/dekki/card/v1/big_two.proto`

- **`BigTwoCombination`** — `UNSPECIFIED`, `SINGLE`, `PAIR`, `TRIPLE`,
  `STRAIGHT`, `FLUSH`, `FULL_HOUSE`, `FOUR_OF_A_KIND`,
  `STRAIGHT_FLUSH`.
- **`BigTwoRules`** — `three_diamonds_every_hand` (default `false`:
  previous hand's 1st-place finisher leads hands 2 and later with any
  legal combination; `true`: 3♦ opens every hand) and
  `stop_on_first_out` (default `false`: play to a full finishing order;
  `true`: hand ends when the first player goes out and the other three
  are ranked by cards left). Official defaults are both `false`.
- **`BigTwoCommand`** — exactly one of `play_cards` or `pass_turn`.
- **`BigTwoPatternGroup`** — `kind` (only `PAIR`, `TRIPLE`,
  `FOUR_OF_A_KIND` and `STRAIGHT` occur as patterns) and `options`
  (every concrete card set realizing the pattern).
- **`BigTwoView`** — `current_play` (empty on a fresh lead),
  `current_owner_seat` (absent on a fresh lead), `passed_seats`,
  `turn_seat`, `finish_order`, `cards_left` (per seat),
  `hand_complete`, `pattern_groups` (rank-pattern groups in the
  viewer's hand), `opening_card_required` (hand 1's opening play must
  still contain the 3 of diamonds). Seats are numbered 0–3.

## Euchre — `api/dekki/card/v1/euchre.proto`

- **`EuchreRules`** — `target_score` (default 10),
  `stick_the_dealer` (official default true, #42),
  `allow_defend_alone` (official default false; when true, a defender
  may defend alone against a lone maker — see
  [the Euchre rules](../rules/euchre.md#4-going-alone)).
- **`TrumpOptions`** — `eligible_suits` (every suit except the
  upcard's), `may_go_alone`.
- **`TrumpChoice`** — `suit`.
- **`EuchreCommand`** — exactly one of `order_up`, `pass`, `discard`
  (dealer only, after picking up the upcard), `play_card`,
  `name_trump`, `go_alone` (maker only, before the first lead).
- **`EuchrePhase`** — `UNSPECIFIED`, `BID_ROUND_ONE`,
  `BID_ROUND_TWO`, `DEALER_DISCARD`, `DECLARE_ALONE`, `PLAY`,
  `COMPLETE`.
- **`EuchreHandCard`** — `card`, `is_left_bower` (jack of the
  same-colour suit as trump), `counts_as_trump`.
- **`EuchreLegalMove`** — `command`, `explanation` (UI copy).
- **`EuchreView`** — `phase`, `trump` (`SUIT_UNSPECIFIED` while
  bidding), `upcard`, `dealer_seat`, `turn_seat`, `maker_seat`,
  `alone_seat` (seats 1-based; 0 means no seat), `hand` (with bower
  flags), `current_trick`, `team_tricks` (index 0 is seats 1 and 3),
  `hand_points` (empty while playing), `target_score`, `legal_moves`,
  `thrown_in`.

## Account linking — `api/dekki/card/v1/account.proto`

`AccountLinkService` is served under `/dekki.card.v1.AccountLinkService/`
(#66). The caller of `BeginAccountLink` must be a guest; the target token
must verify as a different, non-guest account. Each table the guest
belongs to transfers in one atomic commit with its account index entries
and the link record; a table where both identities are members is held
until either identity resolves it. A choice for a pair other than the
recorded conflict answers with the current status instead of applying.
An unknown link, or a caller bound to neither identity, is `NOT_FOUND`.
A choice that would retire the owner, a hand in progress or a vanished
account membership is `FAILED_PRECONDITION`. See
[authentication](authentication.md).

- **`BeginAccountLink`** (`BeginAccountLinkRequest` →
  `BeginAccountLinkResponse`) — start linking the authenticated guest to
  a target credential. `request_id` is scoped to the guest; an exact
  retry returns the same link. `target_identity_token` is a short-lived
  identity-provider token; neither token is logged or persisted.
- **`ResolveAccountLinkConflict`** (`ResolveAccountLinkConflictRequest`
  → `ResolveAccountLinkConflictResponse`) — resolve a held conflict:
  `link_id`, `request_id`, `session_id`, `expected_guest_member_id`,
  `expected_account_member_id`, `keep`. Both IDs must still match the
  conflict at commit time, or the new conflict is returned and a new
  explicit choice is required.
- **`GetAccountLinkStatus`** (`GetAccountLinkStatusRequest` →
  `GetAccountLinkStatusResponse`) — `link_id`; accessible only to one
  of the two verified identities bound to the link.
- **`AccountLinkStatus`** — `link_id`, `phase`, `conflicts`.
- **`AccountLinkPhase`** — `UNSPECIFIED`, `PENDING` (transfers without
  conflicts may still be in progress), `NEEDS_RESOLUTION`, `COMPLETE`.
- **`AccountLinkConflict`** — `session_id`, `guest_member_id`,
  `account_member_id`, `can_resolve` (false during an active hand;
  advisory — the server rechecks phase), optional `required_choice`
  (if set, the owner membership must be kept).
- **`KeepAccountLinkMembership`** — `UNSPECIFIED`, `GUEST`, `ACCOUNT`.

## Nearby envelope — `api/dekki/nearby/v1/envelope.proto`

The local-transport framing. One payload inside the Nearby
length-prefixed frame; see
[`docs/nearby-envelope.md`](../nearby-envelope.md).

- **`Envelope`** — exactly one of `hello`, `hello_ack`, `chunk`,
  `ping`, `pong`, `connection_error`.
- **`Hello`** — `versions` (supported nonzero envelope versions), sent
  by the client after the transport authenticates the host.
- **`HelloAck`** — `version` (highest mutually supported nonzero
  version), sent by the host before accepting any application frames.
- **`ChunkKind`** — `UNSPECIFIED`, `REQUEST`, `RESPONSE`, `ERROR`.
- **`Chunk`** — `correlation_id` (nonzero, shared by every chunk of one
  message), `kind`, `index` (from 0), `final_chunk`, `method`
  (CardTableService method name; first request chunk only), `payload`
  (binary RPC payload, or a serialized `RpcError` for `ERROR`).
- **`RpcError`** — `code` (canonical gRPC status number; 0 is not an
  error), `error_info` (optional serialized
  `dekki.card.v1.ErrorInfo`). An envelope-level error has no
  correlation ID.
- **`Ping`** — `nonce` (sender-selected, nonzero).
- **`Pong`** — `nonce` (echoes the request nonce).
