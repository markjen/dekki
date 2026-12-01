//! Tests derived from `spec/TableSwitch.tla` (#84).
//!
//! * Transition tests cover the prefill rule, both switch directions,
//!   score-history saving, the refusals, and stack preservation
//!   (a `Ledger` held alongside the switch keeps every stack and
//!   gains no entry).
//! * `stale_switch_or_start_is_refused` replays the
//!   `TableSwitchNoVersion` counterexample (states 1-4: a switch
//!   drafted at version 0, a chip adjustment committing at version 1,
//!   then the stale switch applying at version 2) through the real
//!   command processor: with the version check, the second command
//!   from the stale version is refused.
//! * `switch_walk_matches_the_model` walks the engine against an
//!   independent reference model with a seeded proptest run.

use std::collections::{BTreeMap, BTreeSet};

use dekki_ledger::{AdjustKind, Ledger, Limits};
use dekki_rules_core::Seat;
use dekki_table::StatusClass;
use dekki_table::command::{
    Applied, CommandError, Context, Decision, Head, Machine, PayloadDigest, Receipt, ReceiptKey,
    Request, RequestId, process,
};
use dekki_table::flow::MAX_SEATS;
use dekki_table::flow::switch::{
    RunHistory, SwitchError, SwitchPreview, prefill_selection, preview, switch_game,
};
use dekki_table::lifecycle::{
    Game, LifecycleAction as Action, LifecycleError, MemberId, Mode, Phase, TableLifecycle,
};
use dekki_table::seating::{Seating, SeatingError};
use proptest::prelude::*;

const OWNER: MemberId = MemberId(0);
const M1: MemberId = MemberId(1);
const M2: MemberId = MemberId(2);
const M3: MemberId = MemberId(3);
const M4: MemberId = MemberId(4);
const M5: MemberId = MemberId(5);
const MEMBERS: [MemberId; 6] = [OWNER, M1, M2, M3, M4, M5];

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

fn fill(seats: &mut Seating, table: &TableLifecycle, count: usize) {
    for _ in 0..count {
        seats.fill_from_rail(table).unwrap();
    }
}

/// A full six-seat Hold'em table: seats [OWNER, M1, M2, M3, M4, M5].
fn full_holdem() -> (TableLifecycle, Seating) {
    let mut table = table(Game::Holdem);
    for member in MEMBERS.iter().skip(1) {
        table = join(&table, *member);
    }
    let mut seats = Seating::new(&table, 6).unwrap();
    fill(&mut seats, &table, 5);
    (table, seats)
}

/// A full four-seat Hearts table: seats [OWNER, M1, M2, M3].
fn full_hearts() -> (TableLifecycle, Seating) {
    let mut table = table(Game::Hearts);
    for member in [M1, M2, M3] {
        table = join(&table, member);
    }
    let mut seats = Seating::new(&table, 4).unwrap();
    fill(&mut seats, &table, 3);
    (table, seats)
}

#[test]
fn prefill_walks_clockwise_from_the_button_and_wraps() {
    let seats = [
        Some(OWNER),
        Some(M1),
        Some(M2),
        Some(M3),
        Some(M4),
        Some(M5),
    ];
    assert_eq!(
        prefill_selection(&seats, Seat(4), 4),
        vec![M3, M4, M5, OWNER]
    );
    assert_eq!(
        prefill_selection(&seats, Seat(6), 4),
        vec![M5, OWNER, M1, M2]
    );
    assert_eq!(
        prefill_selection(&seats, Seat(1), 4),
        vec![OWNER, M1, M2, M3]
    );
    assert_eq!(prefill_selection(&seats, Seat(5), 2), vec![M4, M5]);
    assert_eq!(
        prefill_selection(&seats, Seat(2), 10),
        vec![M1, M2, M3, M4, M5, OWNER]
    );
    assert!(prefill_selection(&[], Seat(1), 4).is_empty());
    assert!(prefill_selection(&seats, Seat(3), 0).is_empty());
}

#[test]
fn prefill_skips_empty_seats_and_an_empty_button_seat() {
    let seats = [Some(OWNER), None, Some(M2), None, Some(M4), None];
    // Button on seat 3 (M2): M2, M4, then wrapping to OWNER.
    assert_eq!(prefill_selection(&seats, Seat(3), 4), vec![M2, M4, OWNER]);
    // Button on empty seat 2: the next occupied seat clockwise is 3.
    assert_eq!(prefill_selection(&seats, Seat(2), 4), vec![M2, M4, OWNER]);
    // Button on seat 1: OWNER first, then the same clockwise order.
    assert_eq!(prefill_selection(&seats, Seat(1), 2), vec![OWNER, M2]);
}

#[test]
fn preview_seat_counts_agree_with_seating() {
    for target in Game::ALL {
        let (table, seats) = if target == Game::Holdem {
            full_hearts()
        } else {
            full_holdem()
        };
        for count in 0..=10u8 {
            let allowed = if target == Game::Holdem {
                matches!(count, 6 | 9 | 10)
            } else {
                count == 4
            };
            assert_eq!(
                preview(&table, &seats, Seat(1), target, count).is_ok(),
                allowed,
                "preview to {target:?} with {count} seats"
            );
        }
    }
}

#[test]
fn valid_seat_count_agrees_with_seating() {
    // The one rule in `crate::seating::valid_seat_count` behind
    // `Seating::new`, `Seating::from_selection` and the switch preview:
    // all three accept exactly the counts the literal rule allows.
    for game in Game::ALL {
        let table = table(game);
        let seats = Seating::new(&table, game.max_seats()).unwrap();
        for count in 0..=10u8 {
            let allowed = if game == Game::Holdem {
                matches!(count, 6 | 9 | 10)
            } else {
                count == 4
            };
            assert_eq!(
                Seating::new(&table, count).is_ok(),
                allowed,
                "Seating::new for {game:?} with {count} seats"
            );
            assert_eq!(
                Seating::from_selection(&table, game, count, &[]).is_ok(),
                allowed,
                "Seating::from_selection for {game:?} with {count} seats"
            );
            assert_eq!(
                preview(&table, &seats, Seat(1), game, count).is_ok(),
                allowed,
                "preview to {game:?} with {count} seats"
            );
        }
    }
}

#[test]
fn from_selection_refuses_duplicate_and_non_member() {
    let (table, _) = full_holdem();
    // A member listed twice is refused, even though both entries are members.
    let err = Seating::from_selection(&table, Game::Holdem, 6, &[OWNER, M1, M1]).unwrap_err();
    assert_eq!(err, SeatingError::DuplicateMember);
    // A non-member is refused.
    let err = Seating::from_selection(&table, Game::Holdem, 6, &[OWNER, MemberId(99)]).unwrap_err();
    assert_eq!(err, SeatingError::Lifecycle(LifecycleError::NotMember));
}

#[test]
fn switch_holdem_to_hearts_prefills_from_the_button() {
    let (table, seats) = full_holdem();
    let outgoing = [1, 0, 2, 0, 0, 0, 0, 0, 0, 0];
    let outcome = switch_game(
        &table,
        &seats,
        Seat(4),
        OWNER,
        Game::Hearts,
        4,
        outgoing,
        &RunHistory::new(),
    )
    .unwrap();
    assert_eq!(outcome.table.game(), Some(Game::Hearts));
    assert_eq!(outcome.table.version(), table.version() + 1);
    assert_eq!(
        outcome.seating.seats(),
        &[Some(M3), Some(M4), Some(M5), Some(OWNER)]
    );
    assert_eq!(
        outcome.preview,
        SwitchPreview {
            game: Game::Hearts,
            seats: vec![Some(M3), Some(M4), Some(M5), Some(OWNER)],
            playing: vec![M3, M4, M5, OWNER],
            rail: vec![M1, M2],
            stacks_unchanged: true,
        }
    );
    assert_eq!(outcome.history.scores(Game::Holdem), outgoing);
    assert_eq!(outcome.history.scores(Game::Hearts), [0; MAX_SEATS]);
}

#[test]
fn switch_hearts_to_holdem_keeps_everyone_seated() {
    let (table, seats) = full_hearts();
    let outgoing = [0, 3, 1, 2, 0, 0, 0, 0, 0, 0];
    let outcome = switch_game(
        &table,
        &seats,
        Seat(3),
        OWNER,
        Game::Holdem,
        6,
        outgoing,
        &RunHistory::new(),
    )
    .unwrap();
    // Prefill from seat 3 (M2): M2, M3, OWNER, M1; seats 5-6 stay open.
    assert_eq!(
        outcome.seating.seats(),
        &[Some(M2), Some(M3), Some(OWNER), Some(M1), None, None]
    );
    assert!(outcome.preview.rail.is_empty());
    assert_eq!(outcome.history.scores(Game::Hearts), outgoing);
    assert_eq!(outcome.history.scores(Game::Holdem), [0; MAX_SEATS]);
}

#[test]
fn switch_back_keeps_each_games_history() {
    let (table, seats) = full_holdem();
    let holdem_scores = [2, 0, 1, 0, 0, 0, 0, 0, 0, 0];
    let first = switch_game(
        &table,
        &seats,
        Seat(1),
        OWNER,
        Game::Hearts,
        4,
        holdem_scores,
        &RunHistory::new(),
    )
    .unwrap();
    let hearts_scores = [0, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    let second = switch_game(
        &first.table,
        &first.seating,
        Seat(1),
        OWNER,
        Game::Holdem,
        6,
        hearts_scores,
        &first.history,
    )
    .unwrap();
    // Switching back to Hold'em leaves both saved runs intact.
    assert_eq!(second.history.scores(Game::Holdem), holdem_scores);
    assert_eq!(second.history.scores(Game::Hearts), hearts_scores);
    // And the new Hold'em run seats the Hearts prefill from seat 1.
    assert_eq!(
        second.seating.seats(),
        &[Some(OWNER), Some(M1), Some(M2), Some(M3), None, None]
    );
}

#[test]
fn switch_refusals() {
    let (holdem_table, seats) = full_holdem();
    let history = RunHistory::new();
    // A non-leader cannot switch.
    let err = switch_game(
        &holdem_table,
        &seats,
        Seat(1),
        M1,
        Game::Hearts,
        4,
        [0; MAX_SEATS],
        &history,
    )
    .unwrap_err();
    assert_eq!(
        err,
        SwitchError::Lifecycle(LifecycleError::PermissionDenied)
    );
    assert_eq!(err.status(), StatusClass::PermissionDenied);
    // A seat count that does not fit the target game.
    let err = switch_game(
        &holdem_table,
        &seats,
        Seat(1),
        OWNER,
        Game::Hearts,
        6,
        [0; MAX_SEATS],
        &history,
    )
    .unwrap_err();
    assert_eq!(err, SwitchError::Seating(SeatingError::InvalidSeatCount));
    assert_eq!(err.status(), StatusClass::InvalidArgument);
    // The current game is not a switch.
    let err = switch_game(
        &holdem_table,
        &seats,
        Seat(1),
        OWNER,
        Game::Holdem,
        6,
        [0; MAX_SEATS],
        &history,
    )
    .unwrap_err();
    assert_eq!(err, SwitchError::Lifecycle(LifecycleError::GameUnchanged));
    // A 4-seat game needs four seated members to fill it.
    let mut short = table(Game::Holdem);
    for member in [M1, M2, M3, M4, M5] {
        short = join(&short, member);
    }
    let mut short_seats = Seating::new(&short, 6).unwrap();
    fill(&mut short_seats, &short, 2);
    let err = switch_game(
        &short,
        &short_seats,
        Seat(1),
        OWNER,
        Game::Hearts,
        4,
        [0; MAX_SEATS],
        &history,
    )
    .unwrap_err();
    assert_eq!(err, SwitchError::Seating(SeatingError::NotEnoughSeated));
    // No switch while a hand is in progress. The rail members
    // disconnect first, so no connected rail member blocks the start.
    let mut playing_table = short.clone();
    for member in [M3, M4, M5] {
        playing_table = playing_table.disconnect(member, 0).unwrap();
    }
    let playing = short_seats.begin_hand(&playing_table, OWNER).unwrap();
    let err = switch_game(
        &playing,
        &short_seats,
        Seat(1),
        OWNER,
        Game::Hearts,
        4,
        [0; MAX_SEATS],
        &history,
    )
    .unwrap_err();
    assert_eq!(err, SwitchError::Lifecycle(LifecycleError::HandInProgress));
}

#[test]
fn preview_is_read_only_and_browsable_mid_hand() {
    let (table, seats) = full_holdem();
    let playing = seats.begin_hand(&table, OWNER).unwrap();
    // The preview still computes during a hand; only the commit is gated.
    let shown = preview(&playing, &seats, Seat(4), Game::Hearts, 4).unwrap();
    assert_eq!(shown.playing, vec![M3, M4, M5, OWNER]);
    assert!(shown.stacks_unchanged);
    // A member (not the leader) can read the same preview.
    let shown = preview(&table, &seats, Seat(4), Game::Hearts, 4).unwrap();
    assert_eq!(shown.playing, vec![M3, M4, M5, OWNER]);
}

#[test]
fn switch_preserves_stacks() {
    let (table, seats) = full_holdem();
    let mut ledger: Ledger<u32, MemberId> = Ledger::new(
        7,
        Limits {
            table_maximum: 1_000,
            ceiling: 10_000,
        },
    )
    .unwrap();
    for (index, member) in MEMBERS.iter().enumerate() {
        ledger
            .adjust(
                OWNER,
                *member,
                AdjustKind::Grant,
                100 + i64::try_from(index).unwrap() * 10,
                "buy-in",
            )
            .unwrap();
    }
    let before: Vec<u64> = MEMBERS.iter().map(|m| ledger.stack(*m)).collect();
    let entries_before = ledger.entries().len();
    let outcome = switch_game(
        &table,
        &seats,
        Seat(1),
        OWNER,
        Game::Hearts,
        4,
        [0; MAX_SEATS],
        &RunHistory::new(),
    )
    .unwrap();
    assert_eq!(outcome.table.game(), Some(Game::Hearts));
    // The ledger was never passed to the switch: every stack and every
    // entry is exactly what it was before.
    let after: Vec<u64> = MEMBERS.iter().map(|m| ledger.stack(*m)).collect();
    assert_eq!(after, before);
    assert_eq!(ledger.entries().len(), entries_before);
    assert!(ledger.is_conserved());
}

/// A table-level machine over the lifecycle, seating and run history,
/// driving `process` the way the table service will (#73).
#[derive(Clone, Debug, PartialEq, Eq)]
enum TestCommand {
    StartHand,
    SwitchGame {
        target: Game,
        target_seats: u8,
        button: Seat,
        scores: [u32; MAX_SEATS],
    },
}

struct TableMachine;

type TableState = (TableLifecycle, Seating, RunHistory);

impl Machine for TableMachine {
    type State = TableState;
    type Principal = MemberId;
    type Command = TestCommand;
    type Event = &'static str;
    type Error = SwitchError;

    fn turn_token(&self, _state: &TableState) -> Option<u64> {
        None
    }

    fn apply(
        &self,
        state: &TableState,
        principal: &MemberId,
        command: &TestCommand,
        _ctx: &Context,
    ) -> Result<Applied<TableState, &'static str>, SwitchError> {
        let (table, seating, history) = state;
        match *command {
            TestCommand::StartHand => {
                let next_table = seating.begin_hand(table, *principal)?;
                Ok(Applied {
                    state: (next_table, seating.clone(), history.clone()),
                    events: vec!["hand started"],
                })
            }
            TestCommand::SwitchGame {
                target,
                target_seats,
                button,
                scores,
            } => {
                let outcome = switch_game(
                    table,
                    seating,
                    button,
                    *principal,
                    target,
                    target_seats,
                    scores,
                    history,
                )?;
                Ok(Applied {
                    state: (outcome.table, outcome.seating, outcome.history),
                    events: vec!["game switched"],
                })
            }
        }
    }
}

/// The minimal store `process` assumes: read the head and receipt,
/// decide, and write a commit atomically. Mirrors the harness in
/// `command.rs`.
#[derive(Default)]
struct Store {
    head: Option<Head<TableState>>,
    receipts: BTreeMap<ReceiptKey<MemberId>, Receipt<MemberId>>,
}

impl Store {
    fn handle(
        &mut self,
        initial: &TableState,
        req: &Request<MemberId, TestCommand>,
        ctx: &Context,
    ) -> Decision<TableState, &'static str, MemberId, SwitchError> {
        let head = self.head.clone().unwrap_or_else(|| Head {
            state: initial.clone(),
            version: initial.0.version(),
            next_cursor: 1,
            authority_epoch: 1,
        });
        let decision = process(&TableMachine, &head, self.receipts.get(&req.key), req, ctx);
        if let Decision::Commit(commit) = &decision {
            assert_eq!(commit.head.version, head.version + 1);
            self.head = Some(commit.head.clone());
            self.receipts
                .insert(commit.receipt.key, commit.receipt.clone());
        }
        decision
    }
}

fn digest(target: Game, expected: u64) -> PayloadDigest {
    let mut digest = [0u8; 32];
    digest[0] = target as u8;
    digest[8..16].copy_from_slice(&expected.to_be_bytes());
    PayloadDigest(digest)
}

fn request(
    who: MemberId,
    id: u128,
    command: TestCommand,
    expected: u64,
) -> Request<MemberId, TestCommand> {
    let target = match command {
        TestCommand::StartHand => Game::Holdem,
        TestCommand::SwitchGame { target, .. } => target,
    };
    Request {
        key: ReceiptKey {
            principal: who,
            request_id: RequestId(id),
        },
        digest: digest(target, expected),
        expected_version: expected,
        expected_turn_token: 0,
        authority_epoch: 1,
        command,
    }
}

const CTX: Context = Context {
    now_ms: 1_000,
    seed: [0; 32],
};

#[test]
fn stale_switch_or_start_is_refused() {
    // TableSwitchNoVersion.cfg states 1-4: a switch drafted at version
    // 0, a chip adjustment committing at version 1, then the stale
    // switch applying at version 2. With the version check, the second
    // command from the stale version is refused instead.
    let (table, seats) = full_holdem();
    let initial: TableState = (table, seats, RunHistory::new());
    let mut store = Store::default();
    let version = initial.0.version();

    // The switch commits from the current version.
    let switch = request(
        OWNER,
        1,
        TestCommand::SwitchGame {
            target: Game::Hearts,
            target_seats: 4,
            button: Seat(1),
            scores: [0; MAX_SEATS],
        },
        version,
    );
    assert!(matches!(
        store.handle(&initial, &switch, &CTX),
        Decision::Commit(_)
    ));

    // A start drafted from the same version is now stale: refused.
    let start = request(OWNER, 2, TestCommand::StartHand, version);
    assert_eq!(
        store.handle(&initial, &start, &CTX),
        Decision::Refused(CommandError::StaleVersion {
            current: version + 1
        })
    );

    // And the other order: a start commits, then a switch from the
    // stale version is refused.
    let mut store = Store::default();
    let start = request(OWNER, 3, TestCommand::StartHand, version);
    assert!(matches!(
        store.handle(&initial, &start, &CTX),
        Decision::Commit(_)
    ));
    let switch = request(
        OWNER,
        4,
        TestCommand::SwitchGame {
            target: Game::Hearts,
            target_seats: 4,
            button: Seat(1),
            scores: [0; MAX_SEATS],
        },
        version,
    );
    assert_eq!(
        store.handle(&initial, &switch, &CTX),
        Decision::Refused(CommandError::StaleVersion {
            current: version + 1
        })
    );
}

/// The walk's independent reference model: seats, game, phase, leader,
/// presence and button, recomputed from first principles.
struct Model {
    seats: Vec<Option<MemberId>>,
    game: Game,
    playing: bool,
    leader: Option<MemberId>,
    present: BTreeSet<MemberId>,
    button: Seat,
}

/// Clockwise order of the seated members from `button`, as the model
/// defines it: the same rule as `prefill_selection`, recomputed here.
fn model_prefill(seats: &[Option<MemberId>], button: Seat, count: u8) -> Vec<MemberId> {
    let len = seats.len();
    if len == 0 || count == 0 {
        return Vec::new();
    }
    let start = if button.0 == 0 {
        0
    } else {
        usize::from(button.0 - 1) % len
    };
    let mut out = Vec::new();
    for offset in 0..len {
        if out.len() >= usize::from(count) {
            break;
        }
        if let Some(member) = seats[(start + offset) % len] {
            out.push(member);
        }
    }
    out
}

/// The button after the member in its seat leaves: the next occupied
/// seat clockwise, or the seat itself when nobody is seated.
fn model_repair(seats: &[Option<MemberId>], button: Seat) -> Seat {
    let len = seats.len();
    if len == 0 || seats[usize::from(button.0 - 1)].is_some() {
        return button;
    }
    let start = usize::from(button.0 - 1) % len;
    for offset in 1..=len {
        let index = (start + offset) % len;
        if seats[index].is_some() {
            return Seat(u8::try_from(index + 1).unwrap());
        }
    }
    button
}

/// The button after a hand ends: the next occupied seat strictly
/// clockwise, or the seat itself when it is the only one seated.
fn model_rotate(seats: &[Option<MemberId>], button: Seat) -> Seat {
    let len = seats.len();
    if len == 0 {
        return button;
    }
    let start = usize::from(button.0 - 1) % len;
    for offset in 1..len {
        let index = (start + offset) % len;
        if seats[index].is_some() {
            return Seat(u8::try_from(index + 1).unwrap());
        }
    }
    button
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(84),
        ..ProptestConfig::with_cases(512)
    })]

    #[test]
    fn switch_walk_matches_the_model(steps in prop::collection::vec((0u8..8, 0u64..6, 0u64..6), 0..80)) {
        let (mut table, mut seats) = full_holdem();
        let mut model = Model {
            seats: MEMBERS.iter().map(|m| Some(*m)).collect(),
            game: Game::Holdem,
            playing: false,
            leader: Some(OWNER),
            present: MEMBERS.iter().copied().collect(),
            button: Seat(1),
        };
        let mut history = RunHistory::new();
        for (action, actor_id, param) in steps {
            let actor = MemberId(actor_id);
            let count = model.seats.len();
            match action {
                0 => {
                    // Move a member to a seat. Membership never
                    // shrinks in this walk, so every id is a member.
                    let moved = MemberId(param);
                    let to = usize::try_from(param % u64::try_from(count).unwrap()).unwrap() + 1;
                    let allowed = !model.playing
                        && model.leader == Some(actor)
                        && model.seats.get(to - 1).is_some_and(Option::is_none);
                    prop_assert_eq!(
                        seats.move_seat(&table, actor, moved, u8::try_from(to).unwrap()).is_ok(),
                        allowed
                    );
                    if allowed {
                        if let Some(previous) = model.seats.iter_mut().find(|seat| **seat == Some(moved)) {
                            *previous = None;
                        }
                        model.seats[to - 1] = Some(moved);
                    }
                }
                1 => {
                    let old_seat = model.seats.iter().position(|seat| *seat == Some(actor));
                    prop_assert_eq!(seats.stand_up(&table, actor).is_ok(), !model.playing && old_seat.is_some());
                    if let Some(index) = old_seat.filter(|_| !model.playing) {
                        model.seats[index] = None;
                        model.button = model_repair(&model.seats, model.button);
                    }
                }
                2 => {
                    let open = model.seats.iter().position(Option::is_none);
                    let waiting = model.present.iter().copied().find(|member| !model.seats.contains(&Some(*member)));
                    let candidate = open.zip(waiting).filter(|_| !model.playing);
                    prop_assert_eq!(seats.fill_from_rail(&table).ok(), candidate.map(|(_, member)| member));
                    if let Some((index, member)) = candidate {
                        model.seats[index] = Some(member);
                        model.button = model_repair(&model.seats, model.button);
                    }
                }
                3 => {
                    let seated = model.seats.iter().flatten().count();
                    let waiting = model.seats.contains(&None)
                        && model.present.iter().any(|member| !model.seats.contains(&Some(*member)));
                    let allowed = !model.playing
                        && model.leader == Some(actor)
                        && seated >= 2
                        && !waiting;
                    let next = seats.begin_hand(&table, actor);
                    prop_assert_eq!(next.is_ok(), allowed);
                    if let Ok(next) = next {
                        table = next;
                        model.playing = true;
                    }
                }
                4 => {
                    let next = table.apply(Action::EndHand { actor });
                    prop_assert_eq!(next.is_ok(), model.playing && model.leader == Some(actor));
                    if let Ok(next) = next {
                        table = next;
                        model.playing = false;
                        model.button = model_rotate(&model.seats, model.button);
                    }
                }
                5 => {
                    let next = table.connect(actor);
                    prop_assert_eq!(next.is_ok(), model.present.insert(actor));
                    if let Ok(next) = next {
                        table = next;
                        model.leader = if model.present.contains(&OWNER) {
                            Some(OWNER)
                        } else {
                            model.leader.filter(|current| model.present.contains(current)).or_else(|| {
                                model.present.iter().next().copied()
                            })
                        };
                    }
                }
                6 => {
                    let next = table.disconnect(actor, param);
                    prop_assert_eq!(next.is_ok(), model.present.remove(&actor));
                    if let Ok(next) = next {
                        table = next;
                        model.leader = if model.present.contains(&OWNER) {
                            Some(OWNER)
                        } else {
                            model.leader.filter(|current| model.present.contains(current)).or_else(|| {
                                let index = usize::try_from(param.checked_rem(u64::try_from(model.present.len()).unwrap()).unwrap_or(0)).unwrap();
                                model.present.iter().nth(index).copied()
                            })
                        };
                    }
                }
                _ => {
                    // Switch games: Hearts takes 4 seats, Hold'em 6.
                    let (target, target_seats) = if param % 2 == 0 {
                        (Game::Hearts, 4u8)
                    } else {
                        (Game::Holdem, 6u8)
                    };
                    let playing = model_prefill(&model.seats, model.button, target_seats);
                    let allowed = !model.playing
                        && model.leader == Some(actor)
                        && target != model.game
                        && (target != Game::Hearts || playing.len() == 4);
                    let outcome = switch_game(
                        &table, &seats, model.button, actor, target, target_seats,
                        [0; MAX_SEATS], &history,
                    );
                    prop_assert_eq!(outcome.is_ok(), allowed);
                    if let Ok(outcome) = outcome {
                        let mut next_seats = vec![None; usize::from(target_seats)];
                        for (index, member) in playing.iter().enumerate() {
                            next_seats[index] = Some(*member);
                        }
                        model.seats = next_seats;
                        model.game = target;
                        model.button = Seat(1);
                        history = outcome.history;
                        table = outcome.table;
                        seats = outcome.seating;
                    }
                }
            }
            // Invariants after every step.
            prop_assert_eq!(seats.seats(), model.seats.as_slice());
            prop_assert_eq!(table.game(), Some(model.game));
            prop_assert_eq!(table.phase() == Phase::Playing, model.playing);
            prop_assert_eq!(table.leader(), model.leader);
            prop_assert_eq!(table.present(), &model.present);
            let seated: Vec<MemberId> = model.seats.iter().flatten().copied().collect();
            let unique: BTreeSet<MemberId> = seated.iter().copied().collect();
            prop_assert_eq!(seated.len(), unique.len(), "nobody holds two seats");
            let count = if model.game == Game::Holdem { 6 } else { 4 };
            prop_assert_eq!(model.seats.len(), count, "seats fit the game");
            if !seated.is_empty() {
                // The button is a seat number in the current map. (It
                // may point at an empty seat after a move: the button
                // is a seat, not a member, and the prefill walks
                // clockwise from it to the next occupied seat.)
                prop_assert!(
                    model.button.0 >= 1
                        && usize::from(model.button.0) <= model.seats.len(),
                    "the button is a seat in the current map"
                );
            }
        }
    }
}
