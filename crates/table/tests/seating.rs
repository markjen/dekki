use std::collections::BTreeSet;

use dekki_table::{
    lifecycle::{
        Game, LifecycleAction as Action, LifecycleError, MemberId, Mode, Phase, TableLifecycle,
    },
    seating::{Seating, SeatingError, computer_member, computer_seat},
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
fn host_adds_and_removes_computer_seats_between_hands_only() {
    // spec/ComputerSeats.tla: AddComputer and RemoveComputer are lobby
    // steps, and SeatsPinned keeps them out of a hand in play.
    let table = join(&table(Game::BigTwo), BOB);
    let mut seats = Seating::new(&table, 4).unwrap();
    // Only the host may add or remove a computer.
    assert_eq!(
        seats.add_computer(&table, BOB, 2),
        Err(LifecycleError::PermissionDenied.into())
    );
    // Seats are one-based and bounded by the run.
    assert_eq!(
        seats.add_computer(&table, OWNER, 0),
        Err(SeatingError::InvalidSeat)
    );
    assert_eq!(
        seats.add_computer(&table, OWNER, 5),
        Err(SeatingError::InvalidSeat)
    );
    // A member's seat is occupied.
    assert_eq!(
        seats.add_computer(&table, OWNER, 1),
        Err(SeatingError::SeatOccupied)
    );
    seats.add_computer(&table, OWNER, 3).unwrap();
    assert!(seats.is_computer(3));
    assert_eq!(seats.computer_seats().collect::<Vec<_>>(), [3]);
    // The computer seat holds no member, but it is occupied.
    assert_eq!(seats.seats(), &[Some(OWNER), None, None, None]);
    assert_eq!(
        seats.add_computer(&table, OWNER, 3),
        Err(SeatingError::SeatOccupied)
    );
    assert_eq!(
        seats.move_seat(&table, OWNER, BOB, 3),
        Err(SeatingError::SeatOccupied)
    );
    // Rail fill skips the computer seat.
    assert_eq!(seats.fill_from_rail(&table), Ok(BOB));
    assert_eq!(seats.seats(), &[Some(OWNER), Some(BOB), None, None]);
    seats.add_computer(&table, OWNER, 4).unwrap();
    // A hand in play pins the computer seats.
    let playing = seats.begin_hand(&table, OWNER).unwrap();
    let before = seats.clone();
    assert_eq!(
        seats.add_computer(&playing, OWNER, 3),
        Err(LifecycleError::HandInProgress.into())
    );
    assert_eq!(
        seats.remove_computer(&playing, OWNER, 4),
        Err(LifecycleError::HandInProgress.into())
    );
    assert_eq!(seats, before);
    let idle = playing.apply(Action::EndHand { actor: OWNER }).unwrap();
    // Removing needs a computer seat, and the host.
    assert_eq!(
        seats.remove_computer(&idle, OWNER, 2),
        Err(SeatingError::NotComputer)
    );
    assert_eq!(
        seats.remove_computer(&idle, BOB, 4),
        Err(LifecycleError::PermissionDenied.into())
    );
    seats.remove_computer(&idle, OWNER, 4).unwrap();
    assert_eq!(seats.computer_seats().collect::<Vec<_>>(), [3]);
    // The emptied seat is open again.
    seats.move_seat(&idle, OWNER, BOB, 4).unwrap();
    assert_eq!(seats.seats(), &[Some(OWNER), None, None, Some(BOB)]);
}

#[test]
fn computer_seats_count_toward_the_minimum_but_a_hand_needs_a_member() {
    // spec/ComputerSeats.tla Start: two occupied seats, at least one human.
    let table = table(Game::BigTwo);
    let mut seats = Seating::new(&table, 4).unwrap();
    assert_eq!(
        seats.check_begin_hand(&table, OWNER),
        Err(SeatingError::NotEnoughSeated)
    );
    // The owner and one computer make two occupied seats.
    seats.add_computer(&table, OWNER, 2).unwrap();
    assert_eq!(seats.check_begin_hand(&table, OWNER), Ok(()));
    // Computers alone never start a hand.
    seats.add_computer(&table, OWNER, 3).unwrap();
    seats.stand_up(&table, OWNER).unwrap();
    assert_eq!(seats.seats(), &[None; 4]);
    assert_eq!(
        seats.check_begin_hand(&table, OWNER),
        Err(SeatingError::NoHumanSeated)
    );
    assert_eq!(
        seats.begin_hand(&table, OWNER),
        Err(SeatingError::NoHumanSeated)
    );
}

#[test]
fn rail_waits_only_for_an_open_seat_not_a_computer_seat() {
    // Every seat is a member or a computer: a connected rail member does
    // not hold the start, since no seat is open for them.
    let table = join(&table(Game::BigTwo), BOB);
    let mut seats = Seating::new(&table, 4).unwrap();
    for seat in 2..=4 {
        seats.add_computer(&table, OWNER, seat).unwrap();
    }
    assert_eq!(seats.check_begin_hand(&table, OWNER), Ok(()));
    assert_eq!(
        seats.fill_from_rail(&table),
        Err(SeatingError::NoFillAvailable)
    );
    // Opening a seat makes the rail member wait for it again.
    seats.remove_computer(&table, OWNER, 4).unwrap();
    assert_eq!(
        seats.check_begin_hand(&table, OWNER),
        Err(SeatingError::RailWaiting)
    );
}

#[test]
fn hand_occupants_name_computer_seats_by_their_reserved_ids() {
    let table = join(&table(Game::BigTwo), BOB);
    let mut seats = Seating::new(&table, 4).unwrap();
    assert_eq!(seats.hand_occupants(), [OWNER]);
    seats.add_computer(&table, OWNER, 2).unwrap();
    seats.move_seat(&table, OWNER, BOB, 4).unwrap();
    // Seat three is open, so the hand's seats close up: the owner,
    // the computer in seat two, then Bob.
    assert_eq!(seats.hand_occupants(), [OWNER, computer_member(2), BOB]);
    assert_eq!(computer_seat(computer_member(2)), Some(2));
    assert_eq!(computer_seat(computer_member(10)), Some(10));
    // Member ids count up from zero, so no member holds a reserved id.
    assert_eq!(computer_seat(OWNER), None);
    assert_eq!(computer_seat(MemberId(1 << 40)), None);
}

#[test]
fn holdem_takes_no_computer_seats() {
    // Hold'em is played for chips and a computer seat holds none.
    let table = table(Game::Holdem);
    let mut seats = Seating::new(&table, 6).unwrap();
    assert_eq!(
        seats.add_computer(&table, OWNER, 2),
        Err(SeatingError::ComputerNotSupported)
    );
    assert_eq!(seats.computer_seats().count(), 0);
}

#[test]
fn a_seat_map_without_computers_keeps_its_stored_form() {
    // Stored seat maps written before computer seats existed have no
    // `computers` field; they load with no computer seats, and a seat
    // map with none serializes without the field.
    let table = join(&table(Game::BigTwo), BOB);
    let mut seats = Seating::new(&table, 4).unwrap();
    let stored = serde_json::to_value(&seats).unwrap();
    assert!(stored.get("computers").is_none());
    let loaded: Seating = serde_json::from_value(stored).unwrap();
    assert_eq!(loaded, seats);
    assert_eq!(loaded.computer_seats().count(), 0);
    seats.add_computer(&table, OWNER, 2).unwrap();
    let stored = serde_json::to_value(&seats).unwrap();
    assert_eq!(stored["computers"], serde_json::json!([2]));
    let loaded: Seating = serde_json::from_value(stored).unwrap();
    assert!(loaded.is_computer(2));
    assert_eq!(loaded, seats);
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
