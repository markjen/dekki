//! Replay recorded Hearts actions and compare public and private views.

use std::fmt::Write as _;
use std::path::Path;

use dekki_game_hearts::{Action, Event, Hearts, HeartsRules, Phase, State, view};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, Seat, Transition, Viewer, Zone};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];
const TRACES: [(u32, u64, &str); 2] = [(1, 7, "pass-left.txt"), (4, 19, "hold.txt")];

fn card_list(cards: impl IntoIterator<Item = Card>) -> String {
    cards
        .into_iter()
        .map(|card| card.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_card(text: &str) -> Card {
    Card::standard_deck()
        .into_iter()
        .find(|card| card.to_string() == text)
        .unwrap_or_else(|| panic!("invalid fixture card: {text}"))
}

fn action_line(seat: Seat, action: &Action) -> String {
    match action {
        Action::Pass(cards) => format!("pass {} {}", seat.0, card_list(*cards)),
        Action::Play(card) => format!("play {} {card}", seat.0),
    }
}

fn recorded_actions(trace: &str) -> impl Iterator<Item = (Seat, Action)> {
    trace.lines().filter_map(|line| {
        let mut parts = line.split_whitespace();
        let kind = parts.next()?;
        if kind != "pass" && kind != "play" {
            return None;
        }
        let seat = Seat(parts.next().unwrap().parse().unwrap());
        let cards = parts.map(parse_card).collect::<Vec<_>>();
        let action = if kind == "pass" {
            Action::Pass(
                cards
                    .try_into()
                    .expect("recorded pass must have three cards"),
            )
        } else {
            let [card] = cards.try_into().expect("recorded play must have one card");
            Action::Play(card)
        };
        Some((seat, action))
    })
}

fn checkpoint(output: &mut String, hand: &Transition<State, Event>) {
    let rail = view(&hand.state, &hand.cards, Viewer::Rail);
    assert!(rail.hand.is_empty() && rail.card_legality.is_empty());
    writeln!(
        output,
        "> {:?} {:?} trick {} leader {} turn {} hearts_broken {}",
        rail.phase,
        rail.direction,
        rail.trick_number,
        rail.leader.0,
        rail.turn.0,
        rail.hearts_broken,
    )
    .unwrap();
    write!(output, "> trick").unwrap();
    for (seat, card) in &rail.trick {
        write!(output, " {}:{card}", seat.0).unwrap();
    }
    writeln!(output).unwrap();
    writeln!(
        output,
        "> sizes {:?} passed {:?} taken {:?} points {:?} scores {:?}",
        rail.hand_sizes, rail.passed, rail.taken_counts, rail.taken_points, rail.hand_scores,
    )
    .unwrap();

    for seat in SEATS {
        let mut player = view(&hand.state, &hand.cards, Viewer::Seat(seat));
        let own = hand.cards.cards_in(Zone::Hand(seat));
        assert_eq!(player.hand.len(), own.len(), "seat {} hand size", seat.0);
        assert!(player.hand.iter().all(|card| own.contains(card)));
        assert!(
            player
                .card_legality
                .iter()
                .all(|entry| own.contains(&entry.card))
        );
        writeln!(
            output,
            "> seat {} hand [{}] legal [{}]",
            seat.0,
            card_list(player.hand.drain(..)),
            card_list(
                player
                    .card_legality
                    .drain(..)
                    .filter(|entry| entry.legal)
                    .map(|entry| entry.card)
            ),
        )
        .unwrap();
        assert_eq!(
            player, rail,
            "public projection differs for seat {}",
            seat.0
        );
    }
}

fn run(
    hand_number: u32,
    seed: u64,
    mut next: impl FnMut(&Transition<State, Event>) -> (Seat, Action),
) -> String {
    let mut entropy = DeterministicEntropy::new(seed);
    let mut hand = Hearts
        .deal_hand(
            &HeartsRules::default(),
            hand_number,
            [0; 4],
            4,
            &mut entropy,
        )
        .expect("fixture deals")
        .transition;
    let mut output = format!("# Hearts hand {hand_number}, seed {seed}\n");
    checkpoint(&mut output, &hand);
    let mut count = 0;
    while !Hearts.is_complete(&hand.state) {
        count += 1;
        assert!(
            count <= 56,
            "a Hearts hand has at most 4 passes and 52 plays"
        );
        let (seat, action) = next(&hand);
        writeln!(output, "{}", action_line(seat, &action)).unwrap();
        let phase = hand.state.phase;
        hand = Hearts
            .apply(&hand.state, &hand.cards, seat, &action)
            .unwrap_or_else(|error| panic!("action {count}, seat {}: {action:?}: {error}", seat.0));
        if count == 1
            || phase != hand.state.phase
            || hand.state.trick.len() == 2 && hand.state.trick_number == 1
        {
            checkpoint(&mut output, &hand);
        }
    }
    assert_eq!(hand.state.phase, Phase::Complete);
    output
}

fn fixture_path(file: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file)
}

#[test]
fn replay_recorded_hearts_hands() {
    for (number, seed, file) in TRACES {
        let expected = std::fs::read_to_string(fixture_path(file)).expect("read fixture");
        let mut actions = recorded_actions(&expected);
        let replayed = run(number, seed, |_| actions.next().expect("recorded action"));
        assert!(actions.next().is_none(), "extra actions in {file}");
        assert_eq!(
            replayed, expected,
            "replayed projections changed for {file}"
        );
    }
}

#[test]
#[ignore = "writes checked-in fixtures; use regenerate.sh to update"]
fn regenerate_hearts_fixtures() {
    for (number, seed, file) in TRACES {
        let recorded = run(number, seed, |hand| {
            let seat = hand.state.turn;
            let action = Hearts
                .automatic_action(&hand.state, &hand.cards, seat)
                .expect("fallback action");
            (seat, action)
        });
        std::fs::write(fixture_path(file), recorded).expect("write fixture");
    }
}
