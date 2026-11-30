use std::collections::BTreeSet;

use dekki_table::{
    lifecycle::{
        Game, LifecycleAction as Action, LifecycleError, MemberId, Mode, Phase, TableLifecycle,
    },
    seating::{Seating, SeatingError},
};
use proptest::prelude::*;

const OWNER: MemberId = MemberId(0);
const BOB: MemberId = MemberId(1);
const CAROL: MemberId = MemberId(2);

fn table(game: Game) -> TableLifecycle {
    TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(Action::SelectGame { actor: OWNER, game })
        .unwrap()
}

fn join(table: &TableLifecycle, member: MemberId) -> TableLifecycle {
    table
        .apply(Action::Join {
            member,
            invite_epoch: table.invite_epoch(),
        })
        .unwrap()
}

#[test]
fn game_run_controls_capacity() {
    for game in Game::ALL {
        let table = table(game);
        for count in 0..=10 {
            let allowed = if game == Game::Holdem {
                matches!(count, 6 | 9 | 10)
            } else {
                count == 4
            };
            assert_eq!(Seating::new(&table, count).is_ok(), allowed);
        }
    }
}

#[test]
fn rail_fill_start_and_stand_follow_lifecycle_phase() {
    let table = join(&join(&table(Game::Hearts), BOB), CAROL);
    let mut seats = Seating::new(&table, 4).unwrap();
    assert_eq!(seats.seats(), &[Some(OWNER), None, None, None]);
    assert_eq!(seats.fill_from_rail(&table), Ok(BOB));
    assert_eq!(
        seats.begin_hand(&table, OWNER),
        Err(SeatingError::RailWaiting)
    );
    assert_eq!(seats.fill_from_rail(&table), Ok(CAROL));
    let playing = seats.begin_hand(&table, OWNER).unwrap();
    let before = seats.clone();
    assert_eq!(
        seats.stand_up(&playing, BOB),
        Err(LifecycleError::HandInProgress.into())
    );
    assert_eq!(seats, before);
    let idle = playing.apply(Action::EndHand { actor: OWNER }).unwrap();
    seats.stand_up(&idle, BOB).unwrap();
    assert_eq!(seats.seats(), &[Some(OWNER), None, Some(CAROL), None]);
    let disconnected = idle.disconnect(BOB, 0).unwrap();
    assert_eq!(
        seats.fill_from_rail(&disconnected),
        Err(SeatingError::NoFillAvailable)
    );
}

#[test]
fn leader_rails_a_member_and_check_begin_hand_gates_start() {
    let table = join(&join(&table(Game::Hearts), BOB), CAROL);
    let mut seats = Seating::new(&table, 4).unwrap();
    // A non-leader cannot rail anyone, even themselves.
    assert_eq!(
        seats.move_to_rail(&table, BOB, BOB),
        Err(LifecycleError::PermissionDenied.into())
    );
    // Railing a member who is already on the rail is refused.
    assert_eq!(
        seats.move_to_rail(&table, OWNER, BOB),
        Err(SeatingError::NotSeated)
    );
    seats.move_seat(&table, OWNER, BOB, 2).unwrap();
    // Two seated, but Carol waits on the rail with an open seat.
    assert_eq!(
        seats.check_begin_hand(&table, OWNER),
        Err(SeatingError::RailWaiting)
    );
    seats.move_to_rail(&table, OWNER, BOB).unwrap();
    assert_eq!(seats.seats(), &[Some(OWNER), None, None, None]);
    // One seated member cannot start a hand.
    assert_eq!(
        seats.check_begin_hand(&table, OWNER),
        Err(SeatingError::NotEnoughSeated)
    );
    // check_begin_hand agrees with begin_hand on the refusal.
    assert_eq!(
        seats.begin_hand(&table, OWNER),
        Err(SeatingError::NotEnoughSeated)
    );
}

#[test]
fn max_seats_matches_the_accepted_counts() {
    for game in Game::ALL {
        let table = table(game);
        assert!(Seating::new(&table, game.max_seats()).is_ok());
    }
    assert_eq!(Game::Holdem.max_seats(), 10);
    assert_eq!(Game::Hearts.max_seats(), 4);
}
#[test]
fn no_recheck_counterexample_refuses_draft_after_owner_disconnects() {
    // TableSeatingNoRecheck.cfg emitted states 1–4: owner seated, draft a
    // move to seat two, owner disconnects, then the stale move commits.
    let table = table(Game::Hearts);
    let mut seats = Seating::new(&table, 4).unwrap();
    let mut without_recheck = seats.clone();
    without_recheck.move_seat(&table, OWNER, OWNER, 2).unwrap();
    let head = table.disconnect(OWNER, 0).unwrap();
    assert_eq!(head.leader(), None);
    assert_eq!(
        seats.move_seat(&head, OWNER, OWNER, 2),
        Err(LifecycleError::PermissionDenied.into())
    );
    assert_eq!(seats.seats(), &[Some(OWNER), None, None, None]);
    assert_eq!(without_recheck.seats(), &[None, Some(OWNER), None, None]);
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(56),
        ..ProptestConfig::with_cases(512)
    })]

    #[test]
    fn seating_walk_matches_the_model(steps in prop::collection::vec((0u8..8, 0u64..3, 0usize..5), 0..80)) {
        let mut table = join(&join(&table(Game::Hearts), BOB), CAROL);
        let mut seats = Seating::new(&table, 4).unwrap();
        let mut model = [Some(OWNER), None, None, None];
        let mut present = BTreeSet::from([OWNER, BOB, CAROL]);
        let mut leader = Some(OWNER);
        let mut playing = false;
        for (action, id, seat) in steps {
            let member = MemberId(id);
            let waiting = present.iter().copied().find(|member| !model.contains(&Some(*member)));
            let open = model.iter().position(Option::is_none);
            match action {
                0 => {
                    let allowed = !playing && leader == Some(member) && (1..=4).contains(&seat) && model[seat - 1].is_none();
                    prop_assert_eq!(seats.move_seat(&table, member, BOB, u8::try_from(seat).unwrap()).is_ok(), allowed);
                    if allowed {
                        model = std::array::from_fn(|i| {
                            if i + 1 == seat { Some(BOB) } else { model[i].filter(|m| *m != BOB) }
                        });
                    }
                }
                1 => {
                    let old_seat = model.iter().position(|occupant| *occupant == Some(member));
                    prop_assert_eq!(seats.stand_up(&table, member).is_ok(), !playing && old_seat.is_some());
                    if let Some(index) = old_seat.filter(|_| !playing) {
                        model[index] = None;
                    }
                }
                2 => {
                    let candidate = open.zip(waiting).filter(|_| !playing);
                    prop_assert_eq!(seats.fill_from_rail(&table).ok(), candidate.map(|(_, member)| member));
                    if let Some((index, member)) = candidate {
                        model[index] = Some(member);
                    }
                }
                3 => {
                    let allowed = !playing && leader == Some(member)
                        && model.iter().flatten().count() >= 2 && open.zip(waiting).is_none();
                    let next = seats.begin_hand(&table, member);
                    prop_assert_eq!(next.is_ok(), allowed);
                    if let Ok(next) = next {
                        table = next;
                        playing = true;
                    }
                }
                4 => {
                    let next = table.apply(Action::EndHand { actor: member });
                    prop_assert_eq!(next.is_ok(), playing && leader == Some(member));
                    if let Ok(next) = next {
                        table = next;
                        playing = false;
                    }
                }
                7 => {
                    let old_seat = model.iter().position(|occupant| *occupant == Some(BOB));
                    let allowed = !playing && leader == Some(member) && old_seat.is_some();
                    prop_assert_eq!(seats.move_to_rail(&table, member, BOB).is_ok(), allowed);
                    if allowed {
                        model[old_seat.unwrap()] = None;
                    }
                }
                _ => {
                    let (next, changed, entropy) = if action == 5 {
                        (table.connect(member), present.insert(member), 0)
                    } else {
                        (table.disconnect(member, u64::try_from(seat).unwrap()), present.remove(&member), seat)
                    };
                    prop_assert_eq!(next.is_ok(), changed);
                    if let Ok(next) = next {
                        table = next;
                        leader = if present.contains(&OWNER) {
                            Some(OWNER)
                        } else {
                            leader.filter(|current| present.contains(current)).or_else(|| {
                                let index = entropy.checked_rem(present.len())?;
                                present.iter().nth(index).copied()
                            })
                        };
                    }
                }
            }
            prop_assert_eq!(seats.seats(), &model);
            prop_assert_eq!(table.present(), &present);
            prop_assert_eq!(table.leader(), leader);
            prop_assert_eq!(table.phase() == Phase::Playing, playing);
        }
    }
}
