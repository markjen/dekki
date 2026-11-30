//! Seeded random walk over full Euchre matches: random legal actions
//! from random deals, with the dealer rotating each hand and the team
//! scores accumulating to the target. After every step the walk checks
//! card conservation, the pinned timeout-fallback contract, and that
//! the hand scores match the scoring table.

use dekki_game_euchre::rules::{match_winner, score_hand, team_of};
use dekki_game_euchre::{Action, Config, Euchre, State};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Seat};

/// A tiny deterministic PRNG (splitmix64) for action choice; the seed
/// is printed with the test name on failure.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn assert_conservation(cards: &HandCards) {
    for card in Card::euchre_deck() {
        assert!(cards.zone_of(card).is_some(), "{card} is nowhere");
    }
    assert_eq!(cards.drawn(), 24);
}

fn assert_invariants(state: &State, cards: &HandCards) {
    assert_conservation(cards);
    assert!(state.tricks_played <= 5);
    assert!(state.trick.len() < state.trick_size() || state.trick.is_empty());
    assert_eq!(state.tricks[0] + state.tricks[1], state.tricks_played);
    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
        let auto = Euchre.automatic_action(state, cards, seat);
        let legal = Euchre.legal_actions(state, cards, seat);
        assert!(
            auto.is_none() || legal.contains(&auto.unwrap()),
            "timeout fallback must be legal or absent (seat {seat:?})"
        );
    }
}

/// Play one match to its target with random legal actions.
/// `pass_bias` is the chance out of 8 of passing when a pass is legal
/// (`None` picks uniformly among the legal actions); the redeal walk
/// biases toward passing so thrown-in hands actually occur.
/// Returns `(hands played, thrown-in hands, final scores)`.
fn play_match(seed: u64, config: &Config, pass_bias: Option<u64>) -> (usize, usize, [u8; 2]) {
    let mut rng = Rng(seed ^ 0xA5A5_A5A5_A5A5_A5A5);
    let mut dealer = Seat(1 + (seed % 4) as u8);
    let mut scores = [0u8; 2];
    let mut hands = 0;
    let mut thrown = 0;
    while match_winner(scores, config.target_score).is_none() {
        assert!(hands < 200, "match did not end (seed {seed})");
        let mut entropy = DeterministicEntropy::new(seed * 1_000 + hands as u64);
        let dealt = Euchre
            .deal_with_dealer(config, 4, dealer, &mut entropy)
            .expect("four-seat deal");
        let (mut state, mut cards) = (dealt.transition.state, dealt.transition.cards);
        dealer = Euchre::next_dealer(dealer);
        hands += 1;
        for _ in 0..100 {
            if Euchre.is_complete(&state) {
                break;
            }
            assert_invariants(&state, &cards);
            let seat = state.turn;
            let legal = Euchre.legal_actions(&state, &cards, seat);
            assert!(!legal.is_empty(), "turn seat has no move (seed {seed})");
            let action = match pass_bias {
                Some(bias) if legal.contains(&Action::Pass) && rng.next() % 8 < bias => {
                    Action::Pass
                }
                _ => legal[rng.below(legal.len())],
            };
            let t = Euchre
                .apply(&state, &cards, seat, &action)
                .expect("legal action");
            state = t.state;
            cards = t.cards;
        }
        assert!(Euchre.is_complete(&state), "hand did not end (seed {seed})");
        assert_invariants(&state, &cards);
        if state.thrown_in {
            thrown += 1;
            assert_eq!(state.points, None);
            continue;
        }
        let maker = state.maker.expect("a maker");
        let maker_tricks = state.tricks[team_of(maker).index()];
        let points = score_hand(team_of(maker), maker_tricks, state.alone.is_some());
        assert_eq!(state.points, Some(points), "seed {seed}");
        scores[0] += points.0;
        scores[1] += points.1;
    }
    (hands, thrown, scores)
}

#[test]
fn random_walk_over_full_matches() {
    let config = Config::default();
    let mut total_hands = 0;
    for seed in 0..60 {
        let (hands, _, scores) = play_match(seed, &config, None);
        total_hands += hands;
        assert!(
            scores[0] >= config.target_score || scores[1] >= config.target_score,
            "match ended below target: {scores:?}"
        );
    }
    assert!(total_hands > 60, "matches played {total_hands} hands");
}

#[test]
fn random_walk_with_redeal_still_finishes_matches() {
    let config = Config {
        stick_the_dealer: false,
        ..Config::default()
    };
    let mut thrown_total = 0;
    for seed in 0..30 {
        let (_, thrown, scores) = play_match(seed, &config, Some(6));
        thrown_total += thrown;
        assert!(
            scores[0] >= config.target_score || scores[1] >= config.target_score,
            "match ended below target: {scores:?}"
        );
    }
    assert!(thrown_total > 0, "no hand was ever thrown in");
}
