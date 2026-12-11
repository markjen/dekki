//! Cross-game verification on one table (#116, the phase-5 check in
//! `docs/architecture.md`): Hold'em at 6 seats -> Hearts (four seated)
//! -> Big Two -> Euchre -> Hold'em, driven through the table-service
//! machine's `SelectGame` commit path.
//!
//! Stacks are preserved across the poker gap, each game's scores are
//! kept separately (`RunHistory`, #84), and the rail and seats are
//! correct after each switch. The Dart mirror of this walk is
//! `app/test/features/table/switch/switch_walk_test.dart`; the engine
//! walk is `crates/table/tests/switch.rs` (#84).

use dekki_auth::{Principal, PrincipalKind};
use dekki_ledger::AdjustKind;
use dekki_proto::v1::{
    Game as ProtoGame, GameRules, HoldEmRules, game_rules::Settings as WireSettings,
};
use dekki_service::{
    flow::TurnAction,
    machine::{SessionState, TableCommand, TableMachine},
};
use dekki_table::{
    StatusClass,
    command::{Context, Machine},
    flow::MAX_SEATS,
    lifecycle::{Game, MemberId, Phase},
};

fn principal(subject: &str) -> Principal {
    Principal {
        issuer: "dekki-test".to_owned(),
        subject: subject.to_owned(),
        kind: PrincipalKind::Account {
            provider: "test".to_owned(),
        },
    }
}

fn ctx() -> Context {
    Context {
        now_ms: 1_000,
        seed: [7; 32],
    }
}

fn apply(state: &SessionState, who: &Principal, command: &TableCommand) -> SessionState {
    TableMachine::default()
        .apply(state, who, command, &ctx())
        .expect("command applies")
        .state
}

fn rules(game: ProtoGame) -> GameRules {
    GameRules {
        game: game as i32,
        rules_version: "1".to_owned(),
        settings: None,
    }
}

fn holdem_six_rules() -> GameRules {
    GameRules {
        game: ProtoGame::TexasHoldEm as i32,
        rules_version: "1".to_owned(),
        settings: Some(WireSettings::HoldEm(HoldEmRules {
            small_blind: 10,
            big_blind: 20,
            starting_stack: 1_000,
            max_seats: 6,
        })),
    }
}

fn seats(state: &SessionState) -> Vec<Option<u64>> {
    state
        .seating
        .as_ref()
        .expect("a seat map exists")
        .seats()
        .iter()
        .map(|seat| seat.map(|member| member.0))
        .collect()
}

fn rail(state: &SessionState) -> Vec<u64> {
    let seated: Vec<MemberId> = state
        .seating
        .as_ref()
        .expect("a seat map exists")
        .seats()
        .iter()
        .flatten()
        .copied()
        .collect();
    state
        .lifecycle()
        .members()
        .iter()
        .copied()
        .filter(|member| !seated.contains(member))
        .map(|member| member.0)
        .collect()
}

fn stacks(state: &SessionState) -> Vec<u64> {
    (1..=6).map(|id| state.chips.stack(MemberId(id))).collect()
}

#[test]
fn one_table_walks_holdem_hearts_big_two_euchre_holdem() {
    let owner = principal("owner");
    let guests: Vec<Principal> = (2..=6).map(|id| principal(&format!("guest{id}"))).collect();
    let mut state = SessionState::create(
        "Friday game".to_owned(),
        owner.clone(),
        "Owner".to_owned(),
        "table-1".to_owned(),
    );
    for guest in &guests {
        state = apply(
            &state,
            guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: guest.subject.clone(),
            },
        );
    }
    // Distinct stacks, so preservation is checked per member.
    for (index, member) in (1..=6).enumerate() {
        let amount = 1_000 + 50 * i64::try_from(index).expect("index fits");
        state = apply(
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(member),
                kind: AdjustKind::Grant,
                amount,
                note: "test funding".to_owned(),
            },
        );
    }

    // Hold'em at 6 seats, everyone seated.
    state = apply(
        &state,
        &owner,
        &TableCommand::SelectGame {
            rules: holdem_six_rules(),
        },
    );
    for member in 2..=6 {
        state = apply(
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(member),
                seat: Some(u8::try_from(member).expect("seat fits")),
            },
        );
    }
    assert_eq!(state.lifecycle().game(), Some(Game::Holdem));
    assert_eq!(
        seats(&state),
        [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
    );
    assert!(rail(&state).is_empty());

    // Play one Hold'em hand to a fold win, so the outgoing run has a
    // real score to keep and the stacks move before the gap.
    state = apply(
        &state,
        &owner,
        &TableCommand::BeginHand {
            hand_id: "hand-1".to_owned(),
        },
    );
    for _ in 0..10 {
        let flow = state.flow.as_ref().expect("a flow exists");
        if flow.run.is_complete() {
            break;
        }
        let acting_seat = flow.run.acting_seat().expect("a seat is to act");
        let acting = flow.member_at(acting_seat).expect("the acting member");
        let who = if acting == MemberId(1) {
            &owner
        } else {
            &guests[usize::try_from(acting.0 - 2).expect("guest index fits")]
        };
        state = apply(
            &state,
            who,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: TurnAction::Holdem(dekki_game_holdem::Action::Fold),
            },
        );
    }
    assert!(
        state
            .flow
            .as_ref()
            .expect("a flow exists")
            .run
            .is_complete(),
        "the fold win completes the hand"
    );
    state = apply(&state, &owner, &TableCommand::EndHand);
    assert_eq!(state.lifecycle().phase(), Phase::Idle);
    let holdem_scores = state.flow.as_ref().expect("a flow exists").run.scores();
    assert_eq!(holdem_scores.iter().sum::<u32>(), 1, "one run point");
    let stacks_after_holdem = stacks(&state);

    // Readiness is per-run: a ready flag set now must not survive a
    // switch (everyone returns to the lobby unready).
    state = apply(&state, &owner, &TableCommand::SetReady { ready: true });
    assert_eq!(state.ready.get(&MemberId(1)), Some(&true));

    // Hold'em -> Hearts: seats 1-4 play, members 5 and 6 go to the
    // rail, stacks and the Hold'em scores are kept.
    state = apply(
        &state,
        &owner,
        &TableCommand::SelectGame {
            rules: rules(ProtoGame::Hearts),
        },
    );
    assert_eq!(state.lifecycle().game(), Some(Game::Hearts));
    assert_eq!(seats(&state), [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(rail(&state), [5, 6]);
    assert_eq!(stacks(&state), stacks_after_holdem);
    assert!(state.ready.is_empty(), "readiness clears on a switch");
    assert!(state.flow.is_none(), "the new run starts from a fresh flow");
    assert_eq!(state.run_history.scores(Game::Holdem), holdem_scores);
    assert_eq!(state.run_history.scores(Game::Hearts), [0; MAX_SEATS]);
    // The member-keyed copy the session view projects (#116): one
    // Hold'em entry naming the members who earned the run's point,
    // so it stays correct after the reseat above.
    assert_eq!(state.saved_scores.len(), 1);
    let saved_holdem = &state.saved_scores[0];
    assert_eq!(saved_holdem.game, ProtoGame::TexasHoldEm as i32);
    assert_eq!(
        saved_holdem
            .scores
            .iter()
            .map(|score| score.points)
            .sum::<i64>(),
        1,
        "the saved Hold'em run keeps its one point"
    );
    assert!(
        saved_holdem
            .scores
            .iter()
            .all(|score| !score.member_ids.is_empty()),
        "saved scores name their members"
    );

    // A Hearts hand starts with the rail waiting, and switching
    // mid-hand is refused: browsing only until the hand ends.
    state = apply(
        &state,
        &owner,
        &TableCommand::BeginHand {
            hand_id: "hand-2".to_owned(),
        },
    );
    assert_eq!(state.lifecycle().phase(), Phase::Playing);
    let refused = TableMachine::default()
        .apply(
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: rules(ProtoGame::BigTwo),
            },
            &ctx(),
        )
        .expect_err("no switch during a hand");
    assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    state = apply(&state, &owner, &TableCommand::EndHand);
    assert_eq!(state.lifecycle().phase(), Phase::Idle);

    // Hearts -> Big Two -> Euchre: the same four play, the rail is
    // unchanged, and the Hold'em run survives each switch.
    for (proto, game) in [
        (ProtoGame::BigTwo, Game::BigTwo),
        (ProtoGame::Euchre, Game::Euchre),
    ] {
        state = apply(
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: rules(proto),
            },
        );
        assert_eq!(state.lifecycle().game(), Some(game));
        assert_eq!(seats(&state), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!(rail(&state), [5, 6]);
        assert_eq!(stacks(&state), stacks_after_holdem);
        assert_eq!(
            state.run_history.scores(Game::Holdem),
            holdem_scores,
            "the Hold'em run is kept across the {game:?} switch"
        );
    }
    // The Hearts run that began (and was ended unfinished) saved its
    // own zero scores under Hearts, separately from Hold'em's.
    assert_eq!(state.run_history.scores(Game::Hearts), [0; MAX_SEATS]);

    // Euchre -> Hold'em: the four keep their seats in order, seats
    // 5-6 stay open for the rail to fill, and the first Hold'em run's
    // scores are still there across the poker gap.
    state = apply(
        &state,
        &owner,
        &TableCommand::SelectGame {
            rules: holdem_six_rules(),
        },
    );
    assert_eq!(state.lifecycle().game(), Some(Game::Holdem));
    assert_eq!(
        seats(&state),
        [Some(1), Some(2), Some(3), Some(4), None, None]
    );
    assert_eq!(rail(&state), [5, 6]);
    assert_eq!(
        stacks(&state),
        stacks_after_holdem,
        "stacks are preserved across the poker gap"
    );
    assert_eq!(state.run_history.scores(Game::Holdem), holdem_scores);
    // One saved entry per game whose run actually began (Hold'em and
    // Hearts here; the Big Two and Euchre selections never dealt, so
    // they saved nothing), and no duplicates.
    let mut saved_games: Vec<i32> = state.saved_scores.iter().map(|saved| saved.game).collect();
    saved_games.sort_unstable();
    saved_games.dedup();
    assert_eq!(saved_games.len(), state.saved_scores.len());
    assert_eq!(
        saved_games,
        [ProtoGame::TexasHoldEm as i32, ProtoGame::Hearts as i32]
    );

    // Only the leader switches: a member's switch is refused and
    // changes nothing.
    let refused = TableMachine::default()
        .apply(
            &state,
            &guests[0],
            &TableCommand::SelectGame {
                rules: rules(ProtoGame::Hearts),
            },
            &ctx(),
        )
        .expect_err("a non-leader cannot switch");
    assert_eq!(refused.status(), StatusClass::PermissionDenied);
    assert_eq!(state.lifecycle().game(), Some(Game::Holdem));

    // The kept scores are durable: the head round-trips through the
    // JSON encoding the stores use, and a head stored before
    // `run_history` existed still loads (empty history).
    let json = serde_json::to_vec(&state).expect("the head encodes");
    let back: SessionState = serde_json::from_slice(&json).expect("the head decodes");
    assert_eq!(back.run_history.scores(Game::Holdem), holdem_scores);
    assert_eq!(back.saved_scores, state.saved_scores);
    let mut value = serde_json::to_value(&state).expect("the head encodes");
    let object = value.as_object_mut().expect("the head is an object");
    object.remove("run_history");
    object.remove("saved_scores");
    let old: SessionState = serde_json::from_value(value).expect("an old head decodes");
    assert_eq!(old.run_history.scores(Game::Holdem), [0; MAX_SEATS]);
    assert!(old.saved_scores.is_empty());
}

#[test]
fn lobby_reselect_with_a_short_lineup_still_applies_the_prefill() {
    // `SelectGame` is also the lobby's choose-game path: the leader
    // may pick a four-seat game before seating is complete, then fill
    // the open seats from the rail. The committed seats are still
    // exactly the switch preview's prefill.
    let owner = principal("owner");
    let guest = principal("guest");
    let mut state = SessionState::create(
        "Table".to_owned(),
        owner.clone(),
        "Owner".to_owned(),
        "table-1".to_owned(),
    );
    state = apply(
        &state,
        &guest,
        &TableCommand::Join {
            invite_epoch: 1,
            display_name: "Guest".to_owned(),
        },
    );
    state = apply(
        &state,
        &owner,
        &TableCommand::SelectGame {
            rules: holdem_six_rules(),
        },
    );
    assert_eq!(seats(&state), [Some(1), None, None, None, None, None]);
    assert_eq!(rail(&state), [2]);

    state = apply(
        &state,
        &owner,
        &TableCommand::SelectGame {
            rules: rules(ProtoGame::Hearts),
        },
    );
    assert_eq!(state.lifecycle().game(), Some(Game::Hearts));
    assert_eq!(seats(&state), [Some(1), None, None, None]);
    assert_eq!(rail(&state), [2]);

    // The open seats fill from the rail as usual.
    state = apply(
        &state,
        &owner,
        &TableCommand::SetSeat {
            member: MemberId(2),
            seat: Some(2),
        },
    );
    assert_eq!(seats(&state), [Some(1), Some(2), None, None]);
    assert!(rail(&state).is_empty());
}
