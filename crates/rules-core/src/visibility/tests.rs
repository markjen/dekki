//! Tests derived from `spec/Visibility.tla`: the noninterference
//! invariant as a property test, the `VisibilityLeakBurn`
//! counterexample replayed against [`project`], replay ≡ snapshot
//! over random hands, and the log-scrubbing rule for [`Redacted`].

use proptest::prelude::*;

use super::*;
use crate::commitment::Salt;
use crate::entropy::uniform_below;
use crate::{Dealt, DeterministicEntropy, Entropy, Seat, Transition};

fn card(id: u8) -> Card {
    Card::from_id(id).unwrap()
}

/// A toy module whose only visibility rule beyond the zone default is
/// a showdown reveal: when `shown` names a seat, that seat's hand is
/// visible to everyone (the Hold'em shape). Folded cards sit in
/// `Discard` and stay hidden, as do burns and the stock.
struct Toy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ToyState {
    shown: Option<Seat>,
}

const PLAYING: ToyState = ToyState { shown: None };

#[derive(Debug, thiserror::Error)]
#[error("toy refusal")]
struct ToyError;

impl GameModule for Toy {
    type Config = ();
    type State = ToyState;
    type Action = ();
    type Event = ();
    type Error = ToyError;
    const NAME: &'static str = "toy-visibility";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, (): &()) -> Vec<Card> {
        Card::standard_deck()
    }

    fn deal(
        &self,
        config: &(),
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<ToyState, ()>, ToyError> {
        let (mut cards, record) =
            HandCards::shuffle(&self.composition(config), entropy).map_err(|_| ToyError)?;
        for seat in 0..seats {
            cards.draw(Zone::Hand(Seat(seat))).map_err(|_| ToyError)?;
            cards.draw(Zone::Hand(Seat(seat))).map_err(|_| ToyError)?;
        }
        Ok(Dealt {
            transition: Transition {
                state: PLAYING,
                cards,
                events: Vec::new(),
            },
            record,
        })
    }

    fn legal_actions(&self, _state: &ToyState, _cards: &HandCards, _seat: Seat) -> Vec<()> {
        Vec::new()
    }

    fn apply(
        &self,
        _state: &ToyState,
        _cards: &HandCards,
        _seat: Seat,
        _action: &(),
    ) -> Result<Transition<ToyState, ()>, ToyError> {
        Err(ToyError)
    }

    fn is_complete(&self, state: &ToyState) -> bool {
        state.shown.is_some()
    }

    fn card_visible(
        &self,
        state: &ToyState,
        cards: &HandCards,
        card: Card,
        viewer: Viewer,
    ) -> bool {
        if let Some(Zone::Hand(owner)) = cards.zone_of(card)
            && state.shown == Some(owner)
        {
            return true;
        }
        match cards.zone_of(card) {
            Some(Zone::Hand(owner)) => viewer == Viewer::Seat(owner),
            Some(Zone::Board | Zone::Trick | Zone::Public) => true,
            Some(Zone::Stock | Zone::Burn | Zone::Kitty | Zone::Discard) | None => false,
        }
    }
}

struct StepData {
    state: ToyState,
    moves: Vec<CardMoved>,
    snapshot: HandCards,
}

fn steps_of(data: &[StepData]) -> Vec<ReplayStep<'_, ToyState>> {
    data.iter()
        .map(|step| ReplayStep {
            state: &step.state,
            moves: &step.moves,
        })
        .collect()
}

/// The scripted hand shape the property tests share: two cards each
/// to seats 0-2, a burn, a three-card board, seat 0 plays face up,
/// seat 1 folds to the discard, and an optional showdown step that
/// reveals seat 2. Returns the fresh hand and the recorded steps
/// with a snapshot after each.
fn scripted_hand(order: Vec<Card>, showdown: bool) -> (HandCards, Vec<StepData>) {
    let (mut cards, _record) = HandCards::from_order(order, Salt([0; 32])).unwrap();
    let initial = cards.clone();
    let mut data = Vec::new();
    let mut record = |cards: &HandCards, state: ToyState, moves: Vec<CardMoved>| {
        data.push(StepData {
            state,
            moves,
            snapshot: cards.clone(),
        });
    };

    let mut moves = Vec::new();
    for seat in 0..3 {
        moves.push(cards.draw(Zone::Hand(Seat(seat))).unwrap());
        moves.push(cards.draw(Zone::Hand(Seat(seat))).unwrap());
    }
    record(&cards, PLAYING, moves);

    let mut moves = vec![cards.draw(Zone::Burn).unwrap()];
    for _ in 0..3 {
        moves.push(cards.draw(Zone::Board).unwrap());
    }
    record(&cards, PLAYING, moves);

    let played = cards.cards_in(Zone::Hand(Seat(0)))[0];
    let folded = cards.cards_in(Zone::Hand(Seat(1)))[0];
    let moves = vec![
        cards
            .move_card(played, Zone::Hand(Seat(0)), Zone::Public)
            .unwrap(),
        cards
            .move_card(folded, Zone::Hand(Seat(1)), Zone::Discard)
            .unwrap(),
    ];
    record(&cards, PLAYING, moves);

    if showdown {
        record(
            &cards,
            ToyState {
                shown: Some(Seat(2)),
            },
            Vec::new(),
        );
    }
    (initial, data)
}

fn shuffled_order(seed: u64) -> Vec<Card> {
    let mut entropy = DeterministicEntropy::new(seed);
    let (_cards, record) = HandCards::shuffle(&Card::standard_deck(), &mut entropy).unwrap();
    record.order
}

#[test]
fn project_shows_own_hand_board_and_public_only() {
    // Order: seat 0 gets A♠ K♠, seat 1 Q♠, then burn J♠, board 2♣,
    // kitty 3♣, the rest stock.
    let mut order = vec![card(51), card(50), card(49), card(48), card(0), card(1)];
    order.extend((2..48).map(card));
    let (mut cards, _record) = HandCards::from_order(order, Salt([0; 32])).unwrap();
    cards.draw(Zone::Hand(Seat(0))).unwrap();
    cards.draw(Zone::Hand(Seat(0))).unwrap();
    cards.draw(Zone::Hand(Seat(1))).unwrap();
    cards.draw(Zone::Burn).unwrap();
    cards.draw(Zone::Board).unwrap();
    cards.draw(Zone::Kitty).unwrap();

    let view = project(&Toy, &PLAYING, &cards, Viewer::Seat(Seat(0)));
    assert_eq!(
        view.zone(Zone::Hand(Seat(0))).unwrap().visible,
        vec![card(50), card(51)],
        "own hand, canonical card order, not deal order"
    );
    let other = view.zone(Zone::Hand(Seat(1))).unwrap();
    assert!(other.visible.is_empty());
    assert_eq!(other.hidden, 1);
    assert_eq!(view.zone(Zone::Board).unwrap().visible, vec![card(0)]);
    for zone in [Zone::Burn, Zone::Kitty, Zone::Stock] {
        let zone_view = view.zone(zone).unwrap();
        assert!(zone_view.visible.is_empty(), "{zone:?} stays hidden");
        assert_eq!(zone_view.hidden, zone_view.total());
    }
    assert_eq!(view.zone(Zone::Stock).unwrap().hidden, 46);
    assert!(view.zone(Zone::Trick).is_none(), "empty zones are omitted");

    let rail = project(&Toy, &PLAYING, &cards, Viewer::Rail);
    assert_eq!(
        rail.visible_cards().collect::<Vec<_>>(),
        vec![card(0)],
        "the rail sees only the board"
    );
}

/// The `VisibilityLeakBurn` counterexample, replayed: TLC reports
/// deckA = <<c1, c2, c3, c4, c5>> and deckB = <<c1, c2, c5, c4, c3>>
/// (own, other, burn, board, stock) diverging once the burn is dealt,
/// because the leaking projection carries the burn. The built
/// projection must keep the two traces identical for the seated
/// viewer and the rail at every step, including after the fold
/// ending; only the showdown reveal may separate them.
#[test]
fn leak_burn_counterexample_projects_identically() {
    let trace = |order: Vec<Card>, ending: ToyState| {
        let (mut cards, _record) = HandCards::from_order(order, Salt([0; 32])).unwrap();
        let mut views = Vec::new();
        for zone in [
            Zone::Hand(Seat(0)),
            Zone::Hand(Seat(1)),
            Zone::Burn,
            Zone::Board,
        ] {
            cards.draw(zone).unwrap();
            views.push((
                project(&Toy, &PLAYING, &cards, Viewer::Seat(Seat(0))),
                project(&Toy, &PLAYING, &cards, Viewer::Rail),
            ));
        }
        let own = cards.cards_in(Zone::Hand(Seat(0)))[0];
        cards
            .move_card(own, Zone::Hand(Seat(0)), Zone::Public)
            .unwrap();
        if ending.shown.is_none() {
            // Fold ending: the other seat's card goes to the discard.
            let other = cards.cards_in(Zone::Hand(Seat(1)))[0];
            cards
                .move_card(other, Zone::Hand(Seat(1)), Zone::Discard)
                .unwrap();
        }
        views.push((
            project(&Toy, &ending, &cards, Viewer::Seat(Seat(0))),
            project(&Toy, &ending, &cards, Viewer::Rail),
        ));
        views
    };

    let a = trace(vec![card(0), card(1), card(2), card(3), card(4)], PLAYING);
    let b = trace(vec![card(0), card(1), card(4), card(3), card(2)], PLAYING);
    assert_eq!(a, b, "differing burns and undealt cards never show");
    let (seat_view, rail_view) = a.last().unwrap();
    for view in [seat_view, rail_view] {
        assert_eq!(view.zone(Zone::Burn).unwrap().hidden, 1);
        assert_eq!(view.zone(Zone::Discard).unwrap().hidden, 1);
        assert!(
            !view.visible_cards().any(|c| c == card(1) || c == card(2)),
            "folded card and burn stay restricted after the hand ends"
        );
    }

    // The authorized exception: at showdown the other seat's card is
    // revealed, so the traces separate on exactly that card. Here
    // both traces hold card(1) for seat 1, so they still agree; the
    // burn still does not show.
    let shown = ToyState {
        shown: Some(Seat(1)),
    };
    let a = trace(vec![card(0), card(1), card(2), card(3), card(4)], shown);
    let (seat_view, _) = a.last().unwrap();
    assert_eq!(
        seat_view.zone(Zone::Hand(Seat(1))).unwrap().visible,
        vec![card(1)],
        "showdown reveal is rule-authorized"
    );
    assert_eq!(seat_view.zone(Zone::Burn).unwrap().hidden, 1);
}

#[test]
fn replay_refuses_a_corrupt_log() {
    let order: Vec<Card> = (0..12).map(card).collect();
    let (initial, data) = scripted_hand(order, false);
    let viewer = Viewer::Seat(Seat(0));

    // A sequence gap.
    let mut gapped = steps_of(&data);
    let mut moves = data[0].moves.clone();
    moves[1].seq += 10;
    gapped[0].moves = &moves;
    assert!(matches!(
        replay(&Toy, &initial, &gapped, viewer),
        Err(ReplayError::Sequence { .. })
    ));

    // A draw that disagrees with the deck order.
    let mut wrong_draw = data[0].moves.clone();
    wrong_draw[0].card = card(7);
    let steps = [ReplayStep {
        state: &PLAYING,
        moves: &wrong_draw,
    }];
    assert_eq!(
        replay(&Toy, &initial, &steps, viewer),
        Err(ReplayError::DrawMismatch {
            dealt: card(0),
            recorded: card(7),
        })
    );

    // A move from a zone the card is not in.
    let bogus = [CardMoved {
        seq: 1,
        card: card(0),
        from: Zone::Hand(Seat(0)),
        to: Zone::Public,
    }];
    let steps = [ReplayStep {
        state: &PLAYING,
        moves: &bogus,
    }];
    assert!(matches!(
        replay(&Toy, &initial, &steps, viewer),
        Err(ReplayError::Card(CardError::WrongZone { .. }))
    ));
}

#[test]
fn debug_and_serialized_logs_never_contain_hidden_cards() {
    // Seat 1 holds A♠, the burn is K♠, Q♠ is undealt; 2♣ is on the
    // board. Seat 0 and the rail may see only the board card.
    // A short deck, so no public count coincides with a hidden id.
    let order = vec![
        card(51),
        card(50),
        card(0),
        card(49),
        card(1),
        card(2),
        card(3),
        card(4),
    ];
    let (mut cards, record) = HandCards::from_order(order, Salt([3; 32])).unwrap();
    cards.draw(Zone::Hand(Seat(1))).unwrap();
    let burn_move = cards.draw(Zone::Burn).unwrap();
    cards.draw(Zone::Board).unwrap();

    for viewer in [Viewer::Seat(Seat(0)), Viewer::Rail] {
        let view = project(&Toy, &PLAYING, &cards, viewer);
        let debug = format!("{view:?}");
        let json = serde_json::to_string(&view).unwrap();
        for hidden_face in ["A♠", "K♠", "Q♠"] {
            assert!(!debug.contains(hidden_face), "{debug}");
            assert!(!json.contains(hidden_face), "{json}");
        }
        // Card identifiers in the serialized view: 51, 50 and 49 are
        // the hidden ids and appear nowhere, as values or counts.
        let numbers = json_numbers(&serde_json::from_str(&json).unwrap());
        for hidden_id in [51, 50, 49] {
            assert!(!numbers.contains(&hidden_id), "{json}");
        }
        assert!(numbers.contains(&0), "the board card is visible: {json}");
    }

    // Authoritative state reaches logs only through `Redacted`, in
    // both Debug and serialized form, whatever it contains.
    for (debug, json) in [
        (
            format!("{:?}", Redacted::new(cards.clone())),
            serde_json::to_string(&Redacted::new(cards.clone())).unwrap(),
        ),
        (
            format!("{:?}", Redacted::new(record.order.clone())),
            serde_json::to_string(&Redacted::new(record.order.clone())).unwrap(),
        ),
        (
            format!("{:?}", Redacted::new(burn_move)),
            serde_json::to_string(&Redacted::new(burn_move)).unwrap(),
        ),
    ] {
        assert_eq!(debug, "Redacted(<redacted>)");
        assert_eq!(json, "\"<redacted>\"");
    }
    assert_eq!(format!("{}", Redacted::new(cards.clone())), "<redacted>");
    assert_eq!(Redacted::new(card(51)).expose(), &card(51));
    // The state's own Debug is redacted by construction as well.
    let debug = format!("{cards:?}");
    assert!(!debug.contains("A♠") && !debug.contains("K♠"), "{debug}");
}

fn json_numbers(value: &serde_json::Value) -> Vec<i64> {
    match value {
        serde_json::Value::Number(n) => n.as_i64().into_iter().collect(),
        serde_json::Value::Array(items) => items.iter().flat_map(json_numbers).collect(),
        serde_json::Value::Object(map) => map.values().flat_map(json_numbers).collect(),
        _ => Vec::new(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Replay ≡ snapshot for random hands: rebuilding from the
    /// recorded movements and projecting each step gives exactly the
    /// views projected from the live snapshots, for every viewer,
    /// through a showdown reveal.
    #[test]
    fn replay_matches_snapshot_for_random_hands(seed in any::<u64>()) {
        let mut entropy = DeterministicEntropy::new(seed);
        let (mut cards, record) =
            HandCards::shuffle(&Card::standard_deck(), &mut entropy).unwrap();
        let initial = HandCards::from_order(record.order.clone(), record.salt).unwrap().0;
        let draw_zones = [
            Zone::Hand(Seat(0)),
            Zone::Hand(Seat(1)),
            Zone::Hand(Seat(2)),
            Zone::Burn,
            Zone::Board,
            Zone::Kitty,
        ];
        let move_zones = [Zone::Public, Zone::Trick, Zone::Discard, Zone::Board];
        let pick = |entropy: &mut DeterministicEntropy, n: usize| {
            usize::try_from(uniform_below(entropy, u64::try_from(n).unwrap()).unwrap()).unwrap()
        };

        let mut data = Vec::new();
        for step in 0..12 {
            let mut moves = Vec::new();
            for _ in 0..=pick(&mut entropy, 3) {
                let drawn: Vec<Card> = record
                    .order
                    .iter()
                    .copied()
                    .filter(|c| cards.zone_of(*c) != Some(Zone::Stock))
                    .collect();
                let moved = if drawn.is_empty() || pick(&mut entropy, 2) == 0 {
                    cards.draw(draw_zones[pick(&mut entropy, draw_zones.len())])
                } else {
                    let card = drawn[pick(&mut entropy, drawn.len())];
                    let from = cards.zone_of(card).unwrap();
                    let to = move_zones[pick(&mut entropy, move_zones.len())];
                    if to == from {
                        continue;
                    }
                    cards.move_card(card, from, to)
                };
                if let Ok(moved) = moved {
                    moves.push(moved);
                }
            }
            let state = if step == 11 {
                ToyState { shown: Some(Seat(1)) }
            } else {
                PLAYING
            };
            data.push(StepData { state, moves, snapshot: cards.clone() });
        }

        for viewer in [
            Viewer::Seat(Seat(0)),
            Viewer::Seat(Seat(1)),
            Viewer::Seat(Seat(2)),
            Viewer::Rail,
        ] {
            let replayed = replay(&Toy, &initial, &steps_of(&data), viewer).unwrap();
            let snapshots: Vec<View> = data
                .iter()
                .map(|step| project(&Toy, &step.state, &step.snapshot, viewer))
                .collect();
            prop_assert_eq!(&replayed, &snapshots, "viewer {:?}", viewer);
            prop_assert_eq!(replayed.last(), snapshots.last());
        }
    }

    /// Noninterference: swapping the identities of two cards that
    /// seat 0 and the rail may not see -- other seats' hole cards
    /// (including the folded one), the burn, the undealt stock --
    /// never changes their projection at any step of the replay.
    #[test]
    fn changing_hidden_cards_never_changes_another_viewers_projection(
        seed in any::<u64>(),
        pair in (0usize..40, 1usize..40),
    ) {
        let order = shuffled_order(seed);
        let (initial, data) = scripted_hand(order.clone(), false);
        // Positions in the scripted deal that seat 0 and the rail
        // never see: seats 1 and 2 (2..6), the burn (6), the stock
        // (10..). Seat 0's cards (0, 1) and the board (7..10) are
        // the low observation and stay fixed.
        let hidden_positions: Vec<usize> = (2..7).chain(10..52).collect();
        let a = order[hidden_positions[pair.0 % hidden_positions.len()]];
        let b = order[hidden_positions[(pair.0 + pair.1) % hidden_positions.len()]];
        prop_assume!(a != b);
        let relabel = |card: Card| {
            if card == a {
                b
            } else if card == b {
                a
            } else {
                card
            }
        };

        let swapped_order: Vec<Card> = order.iter().map(|c| relabel(*c)).collect();
        prop_assert_ne!(&swapped_order, &order);
        let swapped_initial =
            HandCards::from_order(swapped_order, Salt([0; 32])).unwrap().0;
        let swapped_moves: Vec<Vec<CardMoved>> = data
            .iter()
            .map(|step| {
                step.moves
                    .iter()
                    .map(|moved| CardMoved { card: relabel(moved.card), ..*moved })
                    .collect()
            })
            .collect();
        let swapped_steps: Vec<ReplayStep<'_, ToyState>> = data
            .iter()
            .zip(&swapped_moves)
            .map(|(step, moves)| ReplayStep { state: &step.state, moves })
            .collect();

        for viewer in [Viewer::Seat(Seat(0)), Viewer::Rail] {
            let before = replay(&Toy, &initial, &steps_of(&data), viewer).unwrap();
            let after = replay(&Toy, &swapped_initial, &swapped_steps, viewer).unwrap();
            prop_assert_eq!(before, after, "viewer {:?}", viewer);
        }
    }
}

#[test]
fn hidden_swap_is_visible_to_the_owner() {
    // Non-vacuity for the property above: swapping seat 1's hole card
    // with the burn changes seat 1's own view, while seat 0 and the
    // rail see no difference.
    let order = shuffled_order(7);
    let (initial, data) = scripted_hand(order.clone(), false);
    let (a, b) = (order[2], order[6]); // seat 1's first card, the burn
    let relabel = |card: Card| {
        if card == a {
            b
        } else if card == b {
            a
        } else {
            card
        }
    };
    let swapped_initial =
        HandCards::from_order(order.iter().map(|c| relabel(*c)).collect(), Salt([0; 32]))
            .unwrap()
            .0;
    let swapped_moves: Vec<Vec<CardMoved>> = data
        .iter()
        .map(|step| {
            step.moves
                .iter()
                .map(|moved| CardMoved {
                    card: relabel(moved.card),
                    ..*moved
                })
                .collect()
        })
        .collect();
    let swapped_steps: Vec<ReplayStep<'_, ToyState>> = data
        .iter()
        .zip(&swapped_moves)
        .map(|(step, moves)| ReplayStep {
            state: &step.state,
            moves,
        })
        .collect();

    let owner = Viewer::Seat(Seat(1));
    assert_ne!(
        replay(&Toy, &initial, &steps_of(&data), owner).unwrap(),
        replay(&Toy, &swapped_initial, &swapped_steps, owner).unwrap(),
        "the owner sees their own card change"
    );
    for viewer in [Viewer::Seat(Seat(0)), Viewer::Rail] {
        assert_eq!(
            replay(&Toy, &initial, &steps_of(&data), viewer).unwrap(),
            replay(&Toy, &swapped_initial, &swapped_steps, viewer).unwrap(),
        );
    }
}
