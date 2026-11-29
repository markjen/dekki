//! Tests derived from `spec/TableLifecycle.tla`.
//!
//! * `reference` is an independent port of the model's actions, written over
//!   bitmasks like the TLA+ sets rather than reusing the engine's types.
//! * Transition tests cover each action alone, including its refusals.
//! * `random_walk` applies seeded action sequences to the engine and the
//!   reference together, compares state after every step, and checks the
//!   model's invariant and step properties. Proptest prints the failing seed
//!   and shrinks the sequence.

use dekki_table::lifecycle::{
    Game, LifecycleAction as A, LifecycleError as E, MemberId, Mode, Phase, StatusClass,
    TableLifecycle,
};
use proptest::prelude::*;

const OWNER: MemberId = MemberId(0);
const BOB: MemberId = MemberId(1);
const CAROL: MemberId = MemberId(2);

/// The model's `s` as plain data: members and accounts are bitmasks over ids 0..3.
mod reference {
    use super::{A, Game, Mode, Phase};

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Ref {
        pub mode: Mode,
        pub members: u8,
        pub accounts: u8,
        pub invite: u32,
        pub game: Option<Game>,
        pub phase: Phase,
        pub hand: u32,
        pub ops: u64,
        pub online: bool,
    }

    const OWNER_BIT: u8 = 1;

    fn bit(id: u64) -> u8 {
        1 << id
    }

    impl Ref {
        pub fn init(mode: Mode) -> Self {
            Self {
                mode,
                members: OWNER_BIT,
                accounts: 0,
                invite: 1,
                game: None,
                phase: Phase::Idle,
                hand: 0,
                ops: 0,
                online: true,
            }
        }

        /// `HostAvailability`, which only exists for local tables.
        pub fn host(&self, online: bool) -> Self {
            let mut n = self.clone();
            if self.mode == Mode::Local {
                n.online = online;
            }
            n
        }

        /// One `Next` action, or `None` when its enabling condition is false.
        pub fn step(&self, action: A) -> Option<Self> {
            let owner = |p: u64| bit(p) == OWNER_BIT;
            let mut n = self.clone();
            let enabled = self.online
                && match action {
                    A::Join {
                        member,
                        invite_epoch,
                    } => {
                        let ok = self.phase != Phase::Archived
                            && self.members & bit(member.0) == 0
                            && invite_epoch == self.invite;
                        n.members |= bit(member.0);
                        ok
                    }
                    A::Link { member } => {
                        let ok =
                            self.members & bit(member.0) != 0 && self.accounts & bit(member.0) == 0;
                        n.accounts |= bit(member.0);
                        ok
                    }
                    A::RotateInvite { actor } => {
                        n.invite += 1;
                        owner(actor.0) && self.phase != Phase::Archived
                    }
                    A::Archive { actor } => {
                        n.phase = Phase::Archived;
                        owner(actor.0) && self.phase == Phase::Idle
                    }
                    A::Restore { actor } => {
                        n.phase = Phase::Idle;
                        owner(actor.0) && self.phase == Phase::Archived
                    }
                    A::SelectGame { actor, game } => {
                        n.game = Some(game);
                        owner(actor.0) && self.phase == Phase::Idle && self.game != Some(game)
                    }
                    A::BeginHand { actor } => {
                        n.phase = Phase::Playing;
                        n.hand += 1;
                        owner(actor.0)
                            && self.phase == Phase::Idle
                            && self.game.is_some()
                            && self.members.count_ones() >= 2
                    }
                    A::EndHand { actor } => {
                        n.phase = Phase::Idle;
                        owner(actor.0) && self.phase == Phase::Playing
                    }
                };
            enabled.then(|| {
                n.ops += 1;
                n
            })
        }
    }
}

fn mask(ids: &std::collections::BTreeSet<MemberId>) -> u8 {
    ids.iter().fold(0, |m, id| m | (1 << id.0))
}

fn same(engine: &TableLifecycle, r: &reference::Ref) -> bool {
    engine.mode() == r.mode
        && mask(engine.members()) == r.members
        && mask(engine.accounts()) == r.accounts
        && engine.invite_epoch() == r.invite
        && engine.game() == r.game
        && engine.phase() == r.phase
        && engine.hands_started() == r.hand
        && engine.version() == r.ops
        && engine.authority_online() == r.online
}

/// `TypeOK`, in the engine's terms.
fn type_ok(t: &TableLifecycle) -> Result<(), String> {
    if !t.members().contains(&t.owner()) {
        return Err("owner is not a member".into());
    }
    if !t.accounts().is_subset(t.members()) {
        return Err("an account is not a member".into());
    }
    if t.invite_epoch() < 1 {
        return Err("invite epoch below 1".into());
    }
    if t.mode() == Mode::Cloud && !t.authority_online() {
        return Err("a cloud table went offline".into());
    }
    Ok(())
}

/// `LifecycleStep` and `MembershipMonotone` for one step from `a` to `b`.
fn step_ok(a: &TableLifecycle, b: &TableLifecycle) -> Result<(), String> {
    if a.mode() != b.mode() {
        return Err("mode changed".into());
    }
    if b.version() != a.version() && b.version() != a.version() + 1 {
        return Err("version moved by more than one".into());
    }
    if !a.authority_online()
        && (a.members() != b.members()
            || a.accounts() != b.accounts()
            || a.invite_epoch() != b.invite_epoch()
            || a.game() != b.game()
            || a.phase() != b.phase()
            || a.version() != b.version())
    {
        return Err("state committed while the host was offline".into());
    }
    if a.phase() == Phase::Playing && a.game() != b.game() {
        return Err("game changed during a hand".into());
    }
    if !a.members().is_subset(b.members()) {
        return Err("a membership was revoked".into());
    }
    Ok(())
}

fn table_with_hand_ready() -> TableLifecycle {
    TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::Join {
            member: BOB,
            invite_epoch: 1,
        })
        .and_then(|t| {
            t.apply(A::SelectGame {
                actor: OWNER,
                game: Game::Hearts,
            })
        })
        .expect("setup")
}

#[test]
fn create_matches_init() {
    let t = TableLifecycle::create(Mode::Local, OWNER);
    assert!(same(&t, &reference::Ref::init(Mode::Local)));
    assert_eq!(t.owner(), OWNER);
    type_ok(&t).unwrap();
}

#[test]
fn join_requires_the_active_invite_and_a_new_member() {
    let t = TableLifecycle::create(Mode::Cloud, OWNER);
    let joined = t
        .apply(A::Join {
            member: BOB,
            invite_epoch: 1,
        })
        .unwrap();
    assert!(joined.members().contains(&BOB));
    assert_eq!(joined.version(), 1);
    assert_eq!(
        joined.apply(A::Join {
            member: BOB,
            invite_epoch: 1
        }),
        Err(E::AlreadyMember)
    );
    assert_eq!(
        t.apply(A::Join {
            member: CAROL,
            invite_epoch: 2
        }),
        Err(E::InviteInactive)
    );
}

#[test]
fn joining_grants_no_host_capability() {
    let t = table_with_hand_ready();
    for action in [
        A::RotateInvite { actor: BOB },
        A::Archive { actor: BOB },
        A::SelectGame {
            actor: BOB,
            game: Game::Euchre,
        },
        A::BeginHand { actor: BOB },
    ] {
        assert_eq!(t.apply(action), Err(E::PermissionDenied), "{action:?}");
    }
    assert_eq!(
        t.apply(A::BeginHand { actor: CAROL }),
        Err(E::NotMember),
        "a non-member is refused before authorization"
    );
}

#[test]
fn rotation_retires_the_old_code() {
    let t = TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::RotateInvite { actor: OWNER })
        .unwrap();
    assert_eq!(t.invite_epoch(), 2);
    assert_eq!(
        t.apply(A::Join {
            member: BOB,
            invite_epoch: 1
        }),
        Err(E::InviteInactive)
    );
    assert!(
        t.apply(A::Join {
            member: BOB,
            invite_epoch: 2
        })
        .is_ok()
    );
}

#[test]
fn link_is_once_per_member() {
    let t = TableLifecycle::create(Mode::Cloud, OWNER);
    assert_eq!(t.apply(A::Link { member: BOB }), Err(E::NotMember));
    let linked = t.apply(A::Link { member: OWNER }).unwrap();
    assert!(linked.accounts().contains(&OWNER));
    assert_eq!(
        linked.apply(A::Link { member: OWNER }),
        Err(E::AlreadyLinked)
    );
}

#[test]
fn archive_blocks_joins_rotation_and_play_until_restored() {
    let t = table_with_hand_ready()
        .apply(A::Archive { actor: OWNER })
        .unwrap();
    assert_eq!(t.phase(), Phase::Archived);
    assert_eq!(
        t.apply(A::Join {
            member: CAROL,
            invite_epoch: 1
        }),
        Err(E::Archived)
    );
    assert_eq!(t.apply(A::RotateInvite { actor: OWNER }), Err(E::Archived));
    assert_eq!(t.apply(A::BeginHand { actor: OWNER }), Err(E::Archived));
    assert_eq!(t.apply(A::Archive { actor: OWNER }), Err(E::Archived));
    assert!(
        t.apply(A::Link { member: BOB }).is_ok(),
        "the model allows linking on an archived table"
    );
    let restored = t.apply(A::Restore { actor: OWNER }).unwrap();
    assert_eq!(restored.phase(), Phase::Idle);
    assert_eq!(
        restored.apply(A::Restore { actor: OWNER }),
        Err(E::NotArchived)
    );
}

#[test]
fn a_hand_pins_the_game() {
    let t = table_with_hand_ready();
    assert_eq!(
        TableLifecycle::create(Mode::Cloud, OWNER).apply(A::BeginHand { actor: OWNER }),
        Err(E::NoGameSelected)
    );
    let solo = TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::SelectGame {
            actor: OWNER,
            game: Game::Holdem,
        })
        .unwrap();
    assert_eq!(
        solo.apply(A::BeginHand { actor: OWNER }),
        Err(E::NotEnoughMembers)
    );
    assert_eq!(
        t.apply(A::SelectGame {
            actor: OWNER,
            game: Game::Hearts
        }),
        Err(E::GameUnchanged)
    );
    assert_eq!(
        t.apply(A::EndHand { actor: OWNER }),
        Err(E::NoHandInProgress)
    );

    let playing = t.apply(A::BeginHand { actor: OWNER }).unwrap();
    assert_eq!(playing.phase(), Phase::Playing);
    assert_eq!(playing.hands_started(), 1);
    assert_eq!(
        playing.apply(A::SelectGame {
            actor: OWNER,
            game: Game::Euchre
        }),
        Err(E::HandInProgress)
    );
    assert_eq!(
        playing.apply(A::Archive { actor: OWNER }),
        Err(E::HandInProgress)
    );
    let ended = playing.apply(A::EndHand { actor: OWNER }).unwrap();
    assert_eq!(ended.phase(), Phase::Idle);
    assert_eq!(ended.game(), Some(Game::Hearts));
}

#[test]
fn an_offline_local_host_commits_nothing() {
    let t = TableLifecycle::create(Mode::Local, OWNER).with_authority_online(false);
    assert!(!t.authority_online());
    assert_eq!(t.version(), 0, "presence is not a committed operation");
    assert_eq!(
        t.apply(A::Join {
            member: BOB,
            invite_epoch: 1
        }),
        Err(E::HostUnavailable)
    );
    assert!(
        t.with_authority_online(true)
            .apply(A::Join {
                member: BOB,
                invite_epoch: 1
            })
            .is_ok()
    );
    assert!(
        TableLifecycle::create(Mode::Cloud, OWNER)
            .with_authority_online(false)
            .authority_online(),
        "cloud tables have no host-availability step"
    );
}

#[test]
fn refusals_map_to_documented_status_classes() {
    assert_eq!(E::PermissionDenied.status(), StatusClass::PermissionDenied);
    assert_eq!(E::NotMember.status(), StatusClass::PermissionDenied);
    assert_eq!(E::AlreadyMember.status(), StatusClass::AlreadyExists);
    assert_eq!(E::HandInProgress.status(), StatusClass::FailedPrecondition);
    assert_eq!(E::InviteInactive.status(), StatusClass::FailedPrecondition);
    assert_eq!(E::HostUnavailable.status(), StatusClass::Unavailable);
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Act(A),
    Host(bool),
}

fn member() -> impl Strategy<Value = MemberId> {
    (0u64..3).prop_map(MemberId)
}

fn game() -> impl Strategy<Value = Game> {
    prop::sample::select(Game::ALL.to_vec())
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (member(), 0u32..5).prop_map(|(member, invite_epoch)| Step::Act(A::Join { member, invite_epoch })),
        1 => member().prop_map(|member| Step::Act(A::Link { member })),
        1 => member().prop_map(|actor| Step::Act(A::RotateInvite { actor })),
        1 => member().prop_map(|actor| Step::Act(A::Archive { actor })),
        1 => member().prop_map(|actor| Step::Act(A::Restore { actor })),
        2 => (member(), game()).prop_map(|(actor, game)| Step::Act(A::SelectGame { actor, game })),
        2 => member().prop_map(|actor| Step::Act(A::BeginHand { actor })),
        2 => member().prop_map(|actor| Step::Act(A::EndHand { actor })),
        1 => any::<bool>().prop_map(Step::Host),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_walk(local in any::<bool>(), steps in prop::collection::vec(step(), 0..60)) {
        let mode = if local { Mode::Local } else { Mode::Cloud };
        let mut engine = TableLifecycle::create(mode, OWNER);
        let mut model = reference::Ref::init(mode);
        for (i, s) in steps.into_iter().enumerate() {
            let (next_engine, next_model) = match s {
                Step::Host(online) => (engine.with_authority_online(online), model.host(online)),
                Step::Act(action) => {
                    let expected = model.step(action);
                    let got = engine.apply(action);
                    prop_assert_eq!(got.is_ok(), expected.is_some(),
                        "step {} {:?}: engine {:?}, model enabled {}", i, action, got, expected.is_some());
                    (got.unwrap_or_else(|_| engine.clone()), expected.unwrap_or_else(|| model.clone()))
                }
            };
            prop_assert!(same(&next_engine, &next_model), "step {}: engine and model diverged", i);
            prop_assert_eq!(type_ok(&next_engine), Ok(()), "TypeOK after step {}", i);
            prop_assert_eq!(step_ok(&engine, &next_engine), Ok(()), "step property at step {}", i);
            engine = next_engine;
            model = next_model;
        }
    }
}
