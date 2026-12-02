#![cfg(feature = "testgame")]
//! Tests derived from `spec/GameFlow.tla`.
//!
//! * `reference` is an independent port of the model's phase actions,
//!   written over plain data rather than reusing the engine's types. It
//!   tracks the phase, dealer, scores, hand number, turn token and the
//!   mini-game's revealed seats, so the walk can compare state after
//!   every step.
//! * Transition tests cover each action alone, including its refusals.
//! * The counterexample replay reproduces the trace TLC finds against
//!   `spec/alternatives/GameFlowNoPin.cfg` and checks that the pin
//!   holds: a hand keeps its game from start to settle, and a selection
//!   drafted between hands cannot land mid-hand (the lifecycle refuses
//!   it; see `lifecycle.rs`).
//! * `random_walk` applies seeded action sequences to the engine and the
//!   reference together, compares state after every step, and checks the
//!   model's invariants. Proptest prints the failing seed and shrinks
//!   the sequence.
//! * `snapshot_equals_replay` plays a mini-game hand, snapshots it
//!   mid-hand, replays the same actions from the same seed, and checks
//!   the snapshot and the replay agree exactly, including the deck
//!   commitment.

use std::collections::BTreeMap;

use dekki_rules_core::{DeterministicEntropy, GameModule, Seat};
use dekki_table::flow::catalog::{Catalog, ModuleInfo};
use dekki_table::flow::{FlowAction as A, FlowError as E, FlowPhase, GameFlow, MAX_SEATS};
use dekki_table::testgame::{Config, TestGame, winner};
use proptest::prelude::*;

const MODULE: TestGame = TestGame;

fn stacks(seat_count: u8) -> BTreeMap<Seat, u64> {
    (1..=seat_count).map(|n| (Seat(n), 100)).collect()
}

fn flow() -> GameFlow<TestGame> {
    GameFlow::new(Config, [0; MAX_SEATS])
}

fn entropy(seed: u64) -> DeterministicEntropy {
    DeterministicEntropy::new(seed)
}

/// Play one full mini-game hand from `state` and return the settled
/// state with the winner. The winner comes from the module, as the
/// service would compute it.
fn play_hand(state: &GameFlow<TestGame>, seed: u64) -> (GameFlow<TestGame>, Seat) {
    let mut entropy = entropy(seed);
    let started = state
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand");
    assert_eq!(started.state.phase(), FlowPhase::Dealing);
    play_from_dealing(&started.state, seed)
}

/// Play the hand `started` already pinned, from the deal to the settle.
fn play_from_dealing(started: &GameFlow<TestGame>, seed: u64) -> (GameFlow<TestGame>, Seat) {
    let mut entropy = entropy(seed);
    let dealt = started.apply(&MODULE, A::Deal, &mut entropy).expect("Deal");
    assert_eq!(dealt.state.phase(), FlowPhase::Playing);
    assert!(dealt.audit.is_some(), "a deal returns its audit record");
    let mut current = dealt.state;
    for seat in [Seat(1), Seat(2)] {
        let outcome = current
            .apply(
                &MODULE,
                A::Game {
                    seat,
                    action: dekki_table::testgame::Action::Reveal,
                },
                &mut entropy,
            )
            .unwrap_or_else(|e| panic!("Reveal by {seat:?}: {e}"));
        current = outcome.state;
    }
    let hand = current.hand().expect("a hand is pinned");
    let game_state = hand.game_state().expect("the hand is dealt");
    assert!(MODULE.is_complete(game_state));
    let won = winner(game_state).expect("both cards are revealed");
    let settled = current
        .apply(&MODULE, A::Settle { winner: won }, &mut entropy)
        .expect("Settle");
    assert_eq!(settled.state.phase(), FlowPhase::Settled);
    (settled.state, won)
}

#[test]
fn start_hand_pins_the_run_and_moves_to_dealing() {
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy(1),
        )
        .expect("StartHand");
    assert_eq!(started.state.phase(), FlowPhase::Dealing);
    assert_eq!(started.state.hand_no(), 1);
    assert_eq!(started.state.dealer(), Seat(1));
    assert_eq!(started.state.turn_token(), 0);
    let hand = started.state.hand().expect("a hand is pinned");
    assert_eq!(hand.game(), TestGame::NAME);
    assert_eq!(hand.rules_version(), TestGame::RULES_VERSION);
    assert_eq!(hand.seat_count(), 2);
    assert_eq!(hand.dealer(), Seat(1));
    assert!(hand.game_state().is_none());
    assert!(hand.cards().is_none());
    assert_eq!(
        started.events,
        vec![dekki_table::flow::FlowEvent::HandStarted {
            hand_no: 1,
            game: TestGame::NAME,
            rules_version: TestGame::RULES_VERSION,
            dealer: Seat(1),
            seat_count: 2,
        }]
    );
}

#[test]
fn deal_moves_to_playing_with_a_turn_token() {
    let mut entropy = entropy(7);
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .unwrap();
    let dealt = started.state.apply(&MODULE, A::Deal, &mut entropy).unwrap();
    assert_eq!(dealt.state.phase(), FlowPhase::Playing);
    assert_eq!(dealt.state.turn_token(), 1);
    let hand = dealt.state.hand().expect("a hand is pinned");
    assert!(hand.game_state().is_some());
    assert!(hand.cards().is_some());
    assert!(dealt.audit.is_some());
}

#[test]
fn settle_credits_the_winner_and_next_hand_rotates_the_dealer() {
    let (settled, won) = play_hand(&flow(), 11);
    assert_eq!(settled.scores()[usize::from(won.0 - 1)], 1);
    assert_eq!(settled.scores().iter().sum::<u32>(), 1);
    let next = settled
        .apply(&MODULE, A::NextHand, &mut entropy(11))
        .expect("NextHand");
    assert_eq!(next.state.phase(), FlowPhase::Lobby);
    assert_eq!(next.state.hand_no(), 2);
    assert_eq!(next.state.dealer(), Seat(2));
    assert_eq!(next.state.turn_token(), 0);
    assert!(next.state.hand().is_none());
    let (second, won2) = play_hand(&next.state, 13);
    assert_eq!(second.hand_no(), 2);
    assert_eq!(second.dealer(), Seat(2));
    assert_eq!(second.scores().iter().sum::<u32>(), 2);
    assert!(
        second.scores()[usize::from(won2.0 - 1)] >= 1,
        "the second hand's winner is credited"
    );
}

/// The dealer rotates one seat per hand *within the seats in play*: a
/// 2-seat run deals hands 1..4 from seats 1, 2, 1, 2, never from a seat
/// nobody holds (the bug in the first review of #195).
#[test]
fn dealer_rotates_within_the_seats_in_play() {
    let mut state = flow();
    let mut dealers = Vec::new();
    for hand_no in 1..=4 {
        let started = state
            .apply(
                &MODULE,
                A::StartHand {
                    seat_count: 2,
                    starting_stacks: stacks(2),
                },
                &mut entropy(u64::from(hand_no)),
            )
            .expect("StartHand")
            .state;
        assert_eq!(started.hand_no(), hand_no);
        let dealer = started.dealer();
        assert!(
            (1..=2).contains(&dealer.0),
            "hand {hand_no} starts with a seated dealer"
        );
        assert_eq!(dealer, started.hand().expect("a hand is pinned").dealer());
        dealers.push(dealer.0);
        let (settled, _) = play_from_dealing(&started, u64::from(hand_no));
        state = settled
            .apply(&MODULE, A::NextHand, &mut entropy(u64::from(hand_no)))
            .expect("NextHand")
            .state;
    }
    assert_eq!(dealers, vec![1, 2, 1, 2]);
}

/// `Abort` in playing voids the hand: no winner is credited, the scores
/// from completed hands are kept, the hand does not count and the dealer
/// stays, so the redeal is dealt by the same seat.
#[test]
fn abort_in_playing_voids_the_hand_and_redeals_with_the_same_dealer() {
    let mut entropy = entropy(21);
    let (settled, _) = play_hand(&flow(), 21);
    assert_eq!(settled.scores().iter().sum::<u32>(), 1);
    let lobby = settled
        .apply(&MODULE, A::NextHand, &mut entropy)
        .expect("NextHand")
        .state;
    assert_eq!(lobby.hand_no(), 2);
    assert_eq!(lobby.dealer(), Seat(2));
    let started = lobby
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    let dealt = started
        .apply(&MODULE, A::Deal, &mut entropy)
        .expect("Deal")
        .state;
    assert_eq!(dealt.phase(), FlowPhase::Playing);
    let played = dealt
        .apply(
            &MODULE,
            A::Game {
                seat: Seat(1),
                action: dekki_table::testgame::Action::Reveal,
            },
            &mut entropy,
        )
        .expect("Reveal")
        .state;
    let aborted = played
        .apply(&MODULE, A::Abort, &mut entropy)
        .expect("Abort")
        .state;
    assert_eq!(aborted.phase(), FlowPhase::Lobby);
    assert!(aborted.hand().is_none());
    assert_eq!(aborted.hand_no(), 2, "the aborted hand does not count");
    assert_eq!(
        aborted.scores().iter().sum::<u32>(),
        1,
        "hand 1's point is kept"
    );
    assert_eq!(aborted.dealer(), Seat(2), "the dealer stays for the redeal");
    assert_eq!(aborted.turn_token(), 0);
    let (redealt, _) = play_hand(&aborted, 23);
    assert_eq!(redealt.hand_no(), 2);
    assert_eq!(redealt.dealer(), Seat(2));
    assert_eq!(redealt.scores().iter().sum::<u32>(), 2);
}

/// `Abort` in dealing voids the hand before any cards are out.
#[test]
fn abort_in_dealing_voids_the_hand_before_any_cards() {
    let mut entropy = entropy(31);
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    assert_eq!(started.phase(), FlowPhase::Dealing);
    let aborted = started
        .apply(&MODULE, A::Abort, &mut entropy)
        .expect("Abort")
        .state;
    assert_eq!(aborted.phase(), FlowPhase::Lobby);
    assert!(aborted.hand().is_none());
    assert_eq!(aborted.hand_no(), 1);
    assert_eq!(aborted.dealer(), Seat(1));
    assert_eq!(aborted.scores().iter().sum::<u32>(), 0);
    let (settled, _) = play_hand(&aborted, 33);
    assert_eq!(settled.hand_no(), 1);
    assert_eq!(settled.scores().iter().sum::<u32>(), 1);
}

#[test]
fn abort_is_refused_between_hands() {
    let mut entropy = entropy(41);
    assert_eq!(
        flow().apply(&MODULE, A::Abort, &mut entropy),
        Err(E::NotPlaying),
        "no hand is in play"
    );
    let (settled, _) = play_hand(&flow(), 41);
    assert_eq!(
        settled.apply(&MODULE, A::Abort, &mut entropy),
        Err(E::NotPlaying),
        "the hand already settled"
    );
}

/// `MoveDealer` between hands sets the next hand's dealer.
#[test]
fn move_dealer_between_hands_sets_the_next_hand_dealer() {
    let mut entropy = entropy(51);
    let moved = flow()
        .apply(&MODULE, A::MoveDealer { dealer: Seat(2) }, &mut entropy)
        .expect("MoveDealer")
        .state;
    assert_eq!(moved.dealer(), Seat(2));
    assert_eq!(moved.phase(), FlowPhase::Lobby);
    let started = moved
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    assert_eq!(started.dealer(), Seat(2));
    assert_eq!(started.hand().expect("a hand is pinned").dealer(), Seat(2));
}

/// `MoveDealer` mid-hand leaves the hand alone (its dealer was pinned
/// at `StartHand`) and becomes the rotation origin: the next hand is
/// dealt by the seat after the moved seat.
#[test]
fn move_dealer_mid_hand_leaves_the_hand_alone_and_rotates_from_the_move() {
    let mut entropy = entropy(61);
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    let dealt = started
        .apply(&MODULE, A::Deal, &mut entropy)
        .expect("Deal")
        .state;
    assert_eq!(dealt.dealer(), Seat(1));
    let moved = dealt
        .apply(&MODULE, A::MoveDealer { dealer: Seat(2) }, &mut entropy)
        .expect("MoveDealer")
        .state;
    assert_eq!(moved.dealer(), Seat(2), "the run dealer moves");
    assert_eq!(
        moved.hand().expect("a hand is pinned").dealer(),
        Seat(1),
        "the hand's dealer is pinned at StartHand"
    );
    let mut current = moved;
    for seat in [Seat(1), Seat(2)] {
        current = current
            .apply(
                &MODULE,
                A::Game {
                    seat,
                    action: dekki_table::testgame::Action::Reveal,
                },
                &mut entropy,
            )
            .unwrap_or_else(|e| panic!("Reveal by {seat:?}: {e}"))
            .state;
    }
    let won = winner(
        current
            .hand()
            .expect("a hand is pinned")
            .game_state()
            .expect("the hand is dealt"),
    )
    .expect("both cards are revealed");
    let settled = current
        .apply(&MODULE, A::Settle { winner: won }, &mut entropy)
        .expect("Settle")
        .state;
    let next = settled
        .apply(&MODULE, A::NextHand, &mut entropy)
        .expect("NextHand")
        .state;
    assert_eq!(
        next.dealer(),
        Seat(1),
        "the next hand rotates one seat from the moved button"
    );
    assert_eq!(next.hand_no(), 2);
}

#[test]
fn move_dealer_to_an_unseated_seat_is_refused() {
    let mut entropy = entropy(71);
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .expect("StartHand")
        .state;
    assert_eq!(
        started.apply(&MODULE, A::MoveDealer { dealer: Seat(3) }, &mut entropy),
        Err(E::NotSeated(Seat(3))),
        "seat 3 is not in this 2-seat hand"
    );
    assert_eq!(
        flow().apply(&MODULE, A::MoveDealer { dealer: Seat(11) }, &mut entropy),
        Err(E::NotSeated(Seat(11))),
        "no hand holds eleven seats"
    );
}

#[test]
fn refusals_follow_the_phase() {
    let state = flow();
    let mut entropy = entropy(3);
    assert_eq!(
        state.apply(&MODULE, A::Deal, &mut entropy),
        Err(E::NotDealing),
        "no hand is being dealt"
    );
    assert_eq!(
        state.apply(
            &MODULE,
            A::Game {
                seat: Seat(1),
                action: dekki_table::testgame::Action::Reveal,
            },
            &mut entropy,
        ),
        Err(E::NotPlaying),
        "no hand is in play"
    );
    assert_eq!(
        state.apply(&MODULE, A::Settle { winner: Seat(1) }, &mut entropy),
        Err(E::NotPlaying),
        "no hand is in play"
    );
    assert_eq!(
        state.apply(&MODULE, A::NextHand, &mut entropy),
        Err(E::NotSettled),
        "no hand has settled"
    );
    let started = state
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .unwrap()
        .state;
    assert_eq!(
        started.apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        ),
        Err(E::NotLobby),
        "a hand is already pinned"
    );
    assert_eq!(
        started.apply(
            &MODULE,
            A::Game {
                seat: Seat(1),
                action: dekki_table::testgame::Action::Reveal,
            },
            &mut entropy,
        ),
        Err(E::NotPlaying),
        "the hand is still being dealt"
    );
}

#[test]
fn start_hand_validates_seats_and_stacks() {
    let state = flow();
    let mut entropy = entropy(5);
    assert_eq!(
        state.apply(
            &MODULE,
            A::StartHand {
                seat_count: 1,
                starting_stacks: stacks(1),
            },
            &mut entropy,
        ),
        Err(E::TooFewSeats)
    );
    assert_eq!(
        state.apply(
            &MODULE,
            A::StartHand {
                seat_count: 11,
                starting_stacks: stacks(11),
            },
            &mut entropy,
        ),
        Err(E::TooManySeats)
    );
    // Ten seats start a hand: the flow hosts Hold'em tables, even
    // though the mini-game only deals two.
    assert!(
        state
            .apply(
                &MODULE,
                A::StartHand {
                    seat_count: 10,
                    starting_stacks: stacks(10),
                },
                &mut entropy,
            )
            .is_ok()
    );
    let mut missing = stacks(2);
    missing.remove(&Seat(2));
    assert_eq!(
        state.apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: missing,
            },
            &mut entropy,
        ),
        Err(E::BadStartingStacks)
    );
    let mut extra = stacks(2);
    extra.insert(Seat(3), 100);
    assert_eq!(
        state.apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: extra,
            },
            &mut entropy,
        ),
        Err(E::BadStartingStacks)
    );
}

#[test]
fn settle_needs_a_complete_hand_and_a_seated_winner() {
    let mut entropy = entropy(17);
    let started = flow()
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks(2),
            },
            &mut entropy,
        )
        .unwrap()
        .state;
    let dealt = started.apply(&MODULE, A::Deal, &mut entropy).unwrap();
    let playing = dealt.state;
    assert_eq!(
        playing.apply(&MODULE, A::Settle { winner: Seat(1) }, &mut entropy),
        Err(E::HandNotComplete),
        "neither card is revealed yet"
    );
    assert_eq!(
        playing.apply(&MODULE, A::Settle { winner: Seat(3) }, &mut entropy),
        Err(E::NotSeated(Seat(3))),
        "seat 3 is not in this hand"
    );
    let revealed = playing
        .apply(
            &MODULE,
            A::Game {
                seat: Seat(1),
                action: dekki_table::testgame::Action::Reveal,
            },
            &mut entropy,
        )
        .unwrap()
        .state;
    assert_eq!(
        revealed.apply(
            &MODULE,
            A::Game {
                seat: Seat(1),
                action: dekki_table::testgame::Action::Reveal,
            },
            &mut entropy,
        ),
        Err(E::Module(dekki_table::testgame::Error::AlreadyRevealed(
            Seat(1)
        ))),
        "a seat reveals once"
    );
}

#[test]
fn refusals_map_to_documented_status_classes() {
    use dekki_table::StatusClass;
    assert_eq!(
        E::<TestGame>::NotLobby.status(),
        StatusClass::FailedPrecondition
    );
    assert_eq!(
        E::<TestGame>::NotPlaying.status(),
        StatusClass::FailedPrecondition
    );
    assert_eq!(
        E::<TestGame>::HandNotComplete.status(),
        StatusClass::FailedPrecondition
    );
    assert_eq!(
        E::<TestGame>::NotSeated(Seat(3)).status(),
        StatusClass::PermissionDenied
    );
    assert_eq!(E::<TestGame>::Overflow.status(), StatusClass::OutOfRange);
}

/// The trace TLC reports for `spec/alternatives/GameFlowNoPin.cfg`
/// (`GamePinned` violated): a game is selected in the lobby, a hand
/// starts and pins it, then a selection lands mid-hand and changes the
/// pinned game. The flow has no mid-hand selection: the hand pins its
/// game at `StartHand` and keeps it through `Settle`, and the lifecycle
/// refuses a selection while a hand is in play (see the `Lifecycle`
/// replay in `lifecycle.rs`).
#[test]
fn replay_no_pin_hand_keeps_its_game() {
    let mut entropy = entropy(19);
    let (settled, _) = play_hand(&flow(), 19);
    let hand = settled.hand().expect("the settled hand is still pinned");
    assert_eq!(hand.game(), TestGame::NAME);
    assert_eq!(hand.rules_version(), TestGame::RULES_VERSION);
    // Every step of the hand kept the same pin.
    let mut current = flow();
    for action in [
        A::StartHand {
            seat_count: 2,
            starting_stacks: stacks(2),
        },
        A::Deal,
        A::Game {
            seat: Seat(1),
            action: dekki_table::testgame::Action::Reveal,
        },
        A::Game {
            seat: Seat(2),
            action: dekki_table::testgame::Action::Reveal,
        },
    ] {
        current = current
            .apply(&MODULE, action, &mut entropy)
            .expect("the hand plays through")
            .state;
        let hand = current.hand().expect("a hand is pinned");
        assert_eq!(hand.game(), TestGame::NAME, "the pin never moves");
        assert_eq!(hand.rules_version(), TestGame::RULES_VERSION);
    }
}

/// Snapshot ≡ replay: the same seed and the same actions produce the
/// same states, including the deck commitment, and a mid-hand snapshot
/// replays the rest of the hand to the same settled state.
#[test]
fn snapshot_equals_replay() {
    let mut first_entropy = entropy(23);
    let mut second_entropy = entropy(23);
    let mut first = flow();
    let mut second = flow();
    let mut snapshot = None;
    let mut first_audit = None;
    let mut second_audit = None;
    let actions = [
        A::StartHand {
            seat_count: 2,
            starting_stacks: stacks(2),
        },
        A::Deal,
        A::Game {
            seat: Seat(1),
            action: dekki_table::testgame::Action::Reveal,
        },
        A::Game {
            seat: Seat(2),
            action: dekki_table::testgame::Action::Reveal,
        },
    ];
    for (index, action) in actions.iter().enumerate() {
        let first_outcome = first
            .apply(&MODULE, action.clone(), &mut first_entropy)
            .unwrap_or_else(|e| panic!("first run, step {index}: {e}"));
        let second_outcome = second
            .apply(&MODULE, action.clone(), &mut second_entropy)
            .unwrap_or_else(|e| panic!("second run, step {index}: {e}"));
        assert_eq!(first_outcome.state, second_outcome.state, "step {index}");
        assert_eq!(first_outcome.events, second_outcome.events, "step {index}");
        if index == 1 {
            first_audit = first_outcome.audit.clone();
            second_audit = second_outcome.audit.clone();
            snapshot = Some(first_outcome.state.clone());
        }
        first = first_outcome.state;
        second = second_outcome.state;
    }
    assert_eq!(
        first_audit, second_audit,
        "the same seed deals the same deck"
    );
    let won = winner(
        first
            .hand()
            .expect("a hand is pinned")
            .game_state()
            .expect("the hand is dealt"),
    )
    .expect("both cards are revealed");
    let settled = first
        .apply(&MODULE, A::Settle { winner: won }, &mut first_entropy)
        .expect("Settle");
    // The snapshot replays the rest of the hand to the same state.
    let mut resumed = snapshot.expect("a snapshot was taken at the deal");
    let mut resume_entropy = entropy(23);
    for seat in [Seat(1), Seat(2)] {
        resumed = resumed
            .apply(
                &MODULE,
                A::Game {
                    seat,
                    action: dekki_table::testgame::Action::Reveal,
                },
                &mut resume_entropy,
            )
            .expect("the snapshot replays the reveals")
            .state;
    }
    assert_eq!(resumed, first, "snapshot + replay ≡ the live hand");
    let resumed_settled = resumed
        .apply(&MODULE, A::Settle { winner: won }, &mut resume_entropy)
        .expect("Settle from the snapshot");
    assert_eq!(resumed_settled.state, settled.state);
}

/// The catalog assembles its entries from the modules' own name and
/// rules version, and the testgame never reaches the wire.
#[test]
fn catalog_assembles_from_registered_modules() {
    let with_testgame = Catalog::with_testgame();
    assert_eq!(with_testgame.entries().len(), 1);
    let entry = with_testgame.entries()[0];
    assert_eq!(entry.name, TestGame::NAME);
    assert_eq!(entry.rules_version, TestGame::RULES_VERSION);
    assert_eq!((entry.min_players, entry.max_players), (2, 2));
    assert!(!entry.uses_betting);
    assert_eq!(entry.proto_game, None);

    let production = Catalog::production();
    assert!(
        production.entries().is_empty(),
        "no real module has registered yet (#76-#79)"
    );
    assert!(
        with_testgame.to_response().options.is_empty(),
        "the testgame has no proto game, so it never reaches the wire"
    );

    let served = Catalog::new().register(ModuleInfo {
        name: "hearts",
        rules_version: 3,
        min_players: 4,
        max_players: 4,
        uses_betting: false,
        proto_game: Some(dekki_proto::v1::Game::Hearts),
    });
    let response = served.to_response();
    assert_eq!(response.options.len(), 1);
    let option = &response.options[0];
    assert_eq!(option.min_players, 4);
    assert_eq!(option.max_players, 4);
    assert!(!option.uses_betting);
    let defaults = option.defaults.as_ref().expect("defaults are set");
    assert_eq!(defaults.game, dekki_proto::v1::Game::Hearts as i32);
    assert_eq!(defaults.rules_version, "3");
}

mod reference {
    use std::collections::BTreeMap;

    use super::{FlowPhase, MAX_SEATS, Seat};

    /// An independent port of the model's phase actions, over plain data.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Ref {
        pub phase: FlowPhase,
        pub dealer: u8,
        /// The dealer the current hand pinned at `StartHand` (0 when no
        /// hand is pinned). The run dealer and the hand dealer agree
        /// unless the leader moved the button mid-hand: `MoveDealer`
        /// moves the rotation origin for the next hand, never the hand
        /// in progress.
        pub hand_dealer: u8,
        pub scores: [u32; MAX_SEATS],
        pub hand_no: u32,
        pub seat_count: u8,
        pub revealed: [bool; 2],
        pub turn_token: u64,
    }

    impl Ref {
        pub fn init() -> Self {
            Self {
                phase: FlowPhase::Lobby,
                dealer: 1,
                hand_dealer: 0,
                scores: [0; MAX_SEATS],
                hand_no: 1,
                seat_count: 0,
                revealed: [false, false],
                turn_token: 0,
            }
        }

        fn seated(&self, seat: Seat) -> bool {
            seat.0 >= 1 && seat.0 <= self.seat_count
        }

        pub fn start_hand(&self, seat_count: u8, stacks: &BTreeMap<Seat, u64>) -> Result<Self, ()> {
            if self.phase != FlowPhase::Lobby {
                return Err(());
            }
            if seat_count < 2 || seat_count > MAX_SEATS as u8 {
                return Err(());
            }
            if stacks.len() != usize::from(seat_count)
                || (1..=seat_count).any(|n| !stacks.contains_key(&Seat(n)))
            {
                return Err(());
            }
            let mut next = self.clone();
            next.phase = FlowPhase::Dealing;
            next.seat_count = seat_count;
            // The run's dealer wraps into the new hand's seats.
            next.dealer = ((self.dealer - 1) % seat_count) + 1;
            next.hand_dealer = next.dealer;
            next.revealed = [false, false];
            Ok(next)
        }

        pub fn deal(&self) -> Result<Self, ()> {
            if self.phase != FlowPhase::Dealing {
                return Err(());
            }
            // The mini-game only deals two seats; the engine's module
            // refuses any other count at the deal.
            if self.seat_count != 2 {
                return Err(());
            }
            let mut next = self.clone();
            next.phase = FlowPhase::Playing;
            next.turn_token = 1;
            Ok(next)
        }

        pub fn reveal(&self, seat: Seat) -> Result<Self, ()> {
            if self.phase != FlowPhase::Playing || !self.seated(seat) {
                return Err(());
            }
            let index = usize::from(seat.0 - 1);
            if self.revealed[index] {
                return Err(());
            }
            let mut next = self.clone();
            next.revealed[index] = true;
            next.turn_token = self.turn_token.checked_add(1).ok_or(())?;
            Ok(next)
        }

        pub fn settle(&self, winner: Seat) -> Result<Self, ()> {
            if self.phase != FlowPhase::Playing || !self.seated(winner) {
                return Err(());
            }
            if self.revealed != [true, true] {
                return Err(());
            }
            let mut next = self.clone();
            next.scores[usize::from(winner.0 - 1)] += 1;
            next.phase = FlowPhase::Settled;
            Ok(next)
        }

        pub fn next_hand(&self) -> Result<Self, ()> {
            if self.phase != FlowPhase::Settled {
                return Err(());
            }
            let mut next = self.clone();
            next.hand_no += 1;
            // Rotate within the seats the hand just played.
            next.dealer = (self.dealer % self.seat_count) + 1;
            next.seat_count = 0;
            next.hand_dealer = 0;
            next.revealed = [false, false];
            next.phase = FlowPhase::Lobby;
            next.turn_token = 0;
            Ok(next)
        }

        /// Void an unfinished hand: no winner is credited, the hand
        /// does not count, the dealer stays, and the run returns to the
        /// lobby for a redeal.
        pub fn abort(&self) -> Result<Self, ()> {
            if !matches!(self.phase, FlowPhase::Dealing | FlowPhase::Playing) {
                return Err(());
            }
            let mut next = self.clone();
            next.phase = FlowPhase::Lobby;
            next.seat_count = 0;
            next.hand_dealer = 0;
            next.revealed = [false, false];
            next.turn_token = 0;
            Ok(next)
        }

        /// Move the dealer button to `dealer`: one of the hand's seats
        /// while a hand is pinned, any seat number between hands (the
        /// next hand wraps it into its seats). The hand in progress
        /// keeps its pinned dealer.
        pub fn move_dealer(&self, dealer: Seat) -> Result<Self, ()> {
            let seats = if self.seat_count == 0 {
                MAX_SEATS as u8
            } else {
                self.seat_count
            };
            if dealer.0 < 1 || dealer.0 > seats {
                return Err(());
            }
            let mut next = self.clone();
            next.dealer = dealer.0;
            Ok(next)
        }
    }
}

/// The model's invariants, checked on the engine after every walk step.
fn check_invariants(state: &GameFlow<TestGame>) {
    assert!((1..=MAX_SEATS as u8).contains(&state.dealer().0));
    if let Some(hand) = state.hand() {
        assert!(
            (1..=hand.seat_count()).contains(&state.dealer().0),
            "the dealer is a seat in the hand"
        );
        assert!(
            (1..=hand.seat_count()).contains(&hand.dealer().0),
            "the hand's dealer is a seat in the hand"
        );
        // The run dealer and the hand dealer agree unless the leader
        // moved the button mid-hand: `MoveDealer` moves the rotation
        // origin for the next hand, never the hand in progress.
    }
    let settled = u32::from(state.phase() == FlowPhase::Settled);
    assert_eq!(
        state.scores().iter().sum::<u32>(),
        state.hand_no() - 1 + settled,
        "every settled hand credits exactly one point"
    );
    match state.phase() {
        FlowPhase::Lobby => {
            assert!(state.hand().is_none());
            assert_eq!(state.turn_token(), 0);
        }
        FlowPhase::Dealing => {
            let hand = state.hand().expect("a hand is pinned");
            assert!(hand.game_state().is_none());
            assert!(hand.cards().is_none());
            assert_eq!(state.turn_token(), 0);
        }
        FlowPhase::Playing => {
            let hand = state.hand().expect("a hand is pinned");
            assert!(hand.game_state().is_some());
            assert!(hand.cards().is_some());
            assert!(state.turn_token() >= 1);
        }
        FlowPhase::Settled => {
            let hand = state.hand().expect("the settled hand is pinned");
            assert!(hand.game_state().is_some());
            assert!(state.turn_token() >= 1);
        }
    }
    if let Some(hand) = state.hand() {
        assert_eq!(hand.game(), TestGame::NAME, "the pin never moves");
        assert_eq!(hand.rules_version(), TestGame::RULES_VERSION);
    }
}

fn same(engine: &GameFlow<TestGame>, reference: &reference::Ref) -> bool {
    engine.phase() == reference.phase
        && engine.dealer().0 == reference.dealer
        && engine.hand().map_or(0, |hand| hand.dealer().0) == reference.hand_dealer
        && engine.scores() == reference.scores
        && engine.hand_no() == reference.hand_no
        && engine.turn_token() == reference.turn_token
        && engine.hand().map_or(0, |hand| hand.seat_count()) == reference.seat_count
        && engine.hand().map_or([false, false], |hand| {
            hand.game_state()
                .map_or([false, false], |state| state.revealed)
        }) == reference.revealed
}

#[derive(Clone, Debug)]
enum Step {
    Start {
        seat_count: u8,
        stacks: BTreeMap<Seat, u64>,
    },
    Deal,
    Reveal(Seat),
    Settle(Seat),
    Abort,
    MoveDealer(Seat),
    NextHand,
}

fn seat_count() -> impl Strategy<Value = u8> {
    0u8..=11
}

fn stacks_for(seat_count: u8) -> impl Strategy<Value = BTreeMap<Seat, u64>> {
    let present = seat_count.min(MAX_SEATS as u8);
    prop::collection::vec(0u64..1000, usize::from(present)).prop_map(move |amounts| {
        (1..=present)
            .zip(amounts)
            .map(|(n, a)| (Seat(n), a))
            .collect()
    })
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        seat_count().prop_flat_map(|n| stacks_for(n).prop_map(move |stacks| Step::Start {
            seat_count: n,
            stacks,
        })),
        Just(Step::Deal),
        (1u8..=MAX_SEATS as u8).prop_map(|n| Step::Reveal(Seat(n))),
        (1u8..=MAX_SEATS as u8).prop_map(|n| Step::Settle(Seat(n))),
        Just(Step::Abort),
        (1u8..=MAX_SEATS as u8).prop_map(|n| Step::MoveDealer(Seat(n))),
        Just(Step::NextHand),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn random_walk(steps in prop::collection::vec(step(), 0..80)) {
        let mut engine = flow();
        let mut reference = reference::Ref::init();
        let mut entropy = entropy(0x9e3779b97f4a7c15);
        for step in steps {
            let engine_result = match &step {
                Step::Start {
                    seat_count,
                    stacks,
                } => engine.apply(&MODULE, A::StartHand {
                    seat_count: *seat_count,
                    starting_stacks: stacks.clone(),
                }, &mut entropy),
                Step::Deal => engine.apply(&MODULE, A::Deal, &mut entropy),
                Step::Reveal(seat) => engine.apply(&MODULE, A::Game {
                    seat: *seat,
                    action: dekki_table::testgame::Action::Reveal,
                }, &mut entropy),
                Step::Settle(seat) => engine.apply(&MODULE, A::Settle { winner: *seat }, &mut entropy),
                Step::Abort => engine.apply(&MODULE, A::Abort, &mut entropy),
                Step::MoveDealer(seat) => engine.apply(&MODULE, A::MoveDealer { dealer: *seat }, &mut entropy),
                Step::NextHand => engine.apply(&MODULE, A::NextHand, &mut entropy),
            };
            let reference_result = match &step {
                Step::Start {
                    seat_count,
                    stacks,
                } => reference.start_hand(*seat_count, stacks),
                Step::Deal => reference.deal(),
                Step::Reveal(seat) => reference.reveal(*seat),
                Step::Settle(seat) => reference.settle(*seat),
                Step::Abort => reference.abort(),
                Step::MoveDealer(seat) => reference.move_dealer(*seat),
                Step::NextHand => reference.next_hand(),
            };
            match (engine_result, reference_result) {
                (Ok(outcome), Ok(next)) => {
                    engine = outcome.state;
                    reference = next;
                }
                (Err(_), Err(())) => {}
                (Ok(_), Err(())) => panic!("engine accepted {step:?}; reference refused"),
                (Err(error), Ok(_)) => panic!("engine refused {step:?} with {error}; reference accepted"),
            }
            assert!(same(&engine, &reference), "step {step:?}");
            check_invariants(&engine);
        }
        // Every hand the walk started can finish, when the module deals
        // it: a hand with a seat count the mini-game refuses (3-10 seats)
        // stays in dealing, and the deal's refusal is the expected end.
        if engine.phase() == FlowPhase::Dealing
            && engine.hand().is_some_and(|hand| hand.seat_count() == 2)
        {
            engine = engine.apply(&MODULE, A::Deal, &mut entropy).expect("Deal").state;
        }
        if engine.phase() == FlowPhase::Dealing {
            assert_eq!(
                engine.apply(&MODULE, A::Deal, &mut entropy),
                Err(E::Module(dekki_table::testgame::Error::WrongSeatCount)),
                "a hand the mini-game cannot deal stays in dealing"
            );
            return Ok(());
        }
        if engine.phase() == FlowPhase::Playing {
            for seat in [Seat(1), Seat(2)] {
                if engine
                    .hand()
                    .and_then(|hand| hand.game_state())
                    .is_some_and(|state| !state.revealed[usize::from(seat.0 - 1)])
                {
                    engine = engine
                        .apply(&MODULE, A::Game {
                            seat,
                            action: dekki_table::testgame::Action::Reveal,
                        }, &mut entropy)
                        .expect("Reveal")
                        .state;
                }
            }
            let won = winner(
                engine
                    .hand()
                    .and_then(|hand| hand.game_state())
                    .expect("the hand is dealt"),
            )
            .expect("both cards are revealed");
            engine = engine
                .apply(&MODULE, A::Settle { winner: won }, &mut entropy)
                .expect("Settle")
                .state;
            assert_eq!(engine.phase(), FlowPhase::Settled);
        }
    }
}
