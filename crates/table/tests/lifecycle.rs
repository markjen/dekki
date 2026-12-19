//! Tests derived from `spec/TableLifecycle.tla`.
//!
//! * `reference` is an independent port of the model's actions, written over
//!   bitmasks like the TLA+ sets rather than reusing the engine's types. It
//!   includes presence, the leader, and per-player drafted host requests
//!   (`pending`), so the walk can commit drafts that went stale.
//! * Transition tests cover each action alone, including its refusals.
//! * Counterexample replays reproduce the traces TLC finds against
//!   `spec/alternatives/TableLifecycleNoRecheck.cfg` and check that the
//!   engine's commit-time re-check refuses them.
//! * `random_walk` applies seeded action sequences to the engine and the
//!   reference together, compares state after every step, and checks the
//!   model's invariants and step properties. Proptest prints the failing
//!   seed and shrinks the sequence.

use dekki_table::lifecycle::{
    Game, LifecycleAction as A, LifecycleError as E, MemberId, Mode, Phase, StatusClass,
    TableLifecycle,
};
use proptest::prelude::*;

const OWNER: MemberId = MemberId(0);
const BOB: MemberId = MemberId(1);
const CAROL: MemberId = MemberId(2);
const PLAYERS: u64 = 3;

/// A host request as the model's `HostRequests`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Req {
    Select(Game),
    /// A hand start naming its computer-seat count (#1582).
    Begin(u8),
    End,
}

impl Req {
    fn action(self, actor: MemberId) -> A {
        match self {
            Self::Select(game) => A::SelectGame { actor, game },
            Self::Begin(computers) => A::BeginHand { actor, computers },
            Self::End => A::EndHand { actor },
        }
    }
}

mod reference {
    use super::{A, Game, Mode, PLAYERS, Phase, Req};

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
        pub present: u8,
        pub leader: Option<u64>,
        pub pending: [Option<Req>; PLAYERS as usize],
    }

    const OWNER: u64 = 0;

    fn bit(id: u64) -> u8 {
        1 << id
    }

    fn ids(mask: u8) -> impl Iterator<Item = u64> {
        (0..PLAYERS).filter(move |i| mask & bit(*i) != 0)
    }

    impl Ref {
        pub fn init(mode: Mode) -> Self {
            Self {
                mode,
                members: bit(OWNER),
                accounts: 0,
                invite: 1,
                game: None,
                phase: Phase::Idle,
                hand: 0,
                ops: 0,
                online: true,
                present: bit(OWNER),
                leader: Some(OWNER),
                pending: [None; PLAYERS as usize],
            }
        }

        /// `NextLeaders(ps)`, resolving the choice among `ps` with `entropy`.
        fn next_leader(&self, ps: u8, entropy: u64) -> Option<u64> {
            if ps & bit(OWNER) != 0 {
                Some(OWNER)
            } else if let Some(l) = self.leader.filter(|l| ps & bit(*l) != 0) {
                Some(l)
            } else if ps == 0 {
                None
            } else {
                let n = u64::from(ps.count_ones());
                ids(ps).nth(usize::try_from(entropy % n).unwrap())
            }
        }

        pub fn host(&self, online: bool) -> Self {
            let mut n = self.clone();
            if self.mode == Mode::Local {
                n.online = online;
            }
            n
        }

        pub fn connect(&self, p: u64) -> Option<Self> {
            (self.members & bit(p) != 0 && self.present & bit(p) == 0).then(|| {
                let mut n = self.clone();
                n.present |= bit(p);
                n.leader = self.next_leader(n.present, 0);
                n
            })
        }

        pub fn disconnect(&self, p: u64, entropy: u64) -> Option<Self> {
            (self.present & bit(p) != 0).then(|| {
                let mut n = self.clone();
                n.present &= !bit(p);
                n.leader = self.next_leader(n.present, entropy);
                n
            })
        }

        /// `ValidHost(p, r)`.
        pub fn valid_host(&self, p: u64, r: Req) -> bool {
            self.leader == Some(p)
                && match r {
                    Req::Select(g) => self.phase == Phase::Idle && self.game != Some(g),
                    Req::Begin(computers) => {
                        self.phase == Phase::Idle
                            && self.game.is_some()
                            && self.members.count_ones() + u32::from(computers) >= 2
                    }
                    Req::End => self.phase == Phase::Playing,
                }
        }

        /// `DraftHost(p, r)`: no authoritative write, only the client's pending request.
        pub fn draft(&self, p: u64, r: Req) -> Option<Self> {
            (self.online && self.valid_host(p, r) && self.pending[p as usize].is_none()).then(
                || {
                    let mut n = self.clone();
                    n.pending[p as usize] = Some(r);
                    n
                },
            )
        }

        /// `CommitHost(p)` with `CheckAtCommit = TRUE`. `None` when not enabled;
        /// otherwise the next state and whether the request applied.
        pub fn commit(&self, p: u64) -> Option<(Self, bool)> {
            let r = self.pending[p as usize]?;
            if !self.online {
                return None;
            }
            let mut n = self.clone();
            n.pending[p as usize] = None;
            let applies = self.valid_host(p, r);
            if applies {
                match r {
                    Req::Select(g) => n.game = Some(g),
                    Req::Begin(_) => {
                        n.phase = Phase::Playing;
                        n.hand += 1;
                    }
                    Req::End => n.phase = Phase::Idle,
                }
                n.ops += 1;
            }
            Some((n, applies))
        }

        /// A non-host action from `Next`, or `None` when not enabled.
        pub fn step(&self, action: A) -> Option<Self> {
            let mut n = self.clone();
            let enabled = self.online
                && match action {
                    A::Join {
                        member,
                        invite_epoch,
                    } => {
                        n.members |= bit(member.0);
                        n.present |= bit(member.0);
                        n.leader = self.next_leader(n.present, 0);
                        self.phase != Phase::Archived
                            && self.members & bit(member.0) == 0
                            && invite_epoch == self.invite
                    }
                    A::Link { member } => {
                        n.accounts |= bit(member.0);
                        self.members & bit(member.0) != 0 && self.accounts & bit(member.0) == 0
                    }
                    A::RotateInvite { actor } => {
                        n.invite += 1;
                        actor.0 == OWNER && self.phase != Phase::Archived
                    }
                    A::Archive { actor } => {
                        n.phase = Phase::Archived;
                        actor.0 == OWNER && self.phase == Phase::Idle
                    }
                    A::Restore { actor } => {
                        n.phase = Phase::Idle;
                        n.invite += 1;
                        actor.0 == OWNER && self.phase == Phase::Archived
                    }
                    A::SelectGame { .. } | A::BeginHand { .. } | A::EndHand { .. } => {
                        unreachable!("host actions go through draft and commit")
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
        && mask(engine.present()) == r.present
        && engine.leader().map(|m| m.0) == r.leader
}

/// `TypeOK`, `OwnerLeadsWhenPresent`, `LeaderIsConnected` and `SomeoneLeads`.
fn invariants(t: &TableLifecycle) -> Result<(), String> {
    if !t.members().contains(&t.owner()) {
        return Err("owner is not a member".into());
    }
    if !t.accounts().is_subset(t.members()) {
        return Err("an account is not a member".into());
    }
    if !t.present().is_subset(t.members()) {
        return Err("a connected principal is not a member".into());
    }
    if t.invite_epoch() < 1 {
        return Err("invite epoch below 1".into());
    }
    if t.mode() == Mode::Cloud && !t.authority_online() {
        return Err("a cloud table went offline".into());
    }
    if t.present().contains(&t.owner()) && t.leader() != Some(t.owner()) {
        return Err("OwnerLeadsWhenPresent".into());
    }
    if t.leader().is_some_and(|l| !t.present().contains(&l)) {
        return Err("LeaderIsConnected".into());
    }
    if !t.present().is_empty() && t.leader().is_none() {
        return Err("SomeoneLeads".into());
    }
    Ok(())
}

/// `LifecycleStep`, `MembershipMonotone`, `RestoreInviteFresh`, `OnlyLeaderHostActions` and
/// `OnlyOwnerControlsTable` for one step from `a` to `b` taken by `actor`
/// (`None` for system steps: presence and host availability).
fn step_ok(a: &TableLifecycle, b: &TableLifecycle, actor: Option<MemberId>) -> Result<(), String> {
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
    if b.invite_epoch() < a.invite_epoch()
        || (a.phase() == Phase::Archived
            && b.phase() != Phase::Archived
            && a.invite_epoch().checked_add(1) != Some(b.invite_epoch()))
    {
        return Err("RestoreInviteFresh".into());
    }
    let in_play = |p: Phase| matches!(p, Phase::Idle | Phase::Playing);
    let host_change = a.game() != b.game()
        || (in_play(a.phase()) && in_play(b.phase()) && a.phase() != b.phase());
    if host_change && (actor.is_none() || actor != a.leader()) {
        return Err("OnlyLeaderHostActions".into());
    }
    let owner_change = a.invite_epoch() != b.invite_epoch()
        || (a.phase() != b.phase()
            && (a.phase() == Phase::Archived || b.phase() == Phase::Archived));
    if owner_change && actor != Some(a.owner()) {
        return Err("OnlyOwnerControlsTable".into());
    }
    Ok(())
}

fn joined() -> TableLifecycle {
    TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::Join {
            member: BOB,
            invite_epoch: 1,
        })
        .expect("bob joins")
}

fn table_with_hand_ready() -> TableLifecycle {
    joined()
        .apply(A::SelectGame {
            actor: OWNER,
            game: Game::Hearts,
        })
        .expect("setup")
}

#[test]
fn create_matches_init() {
    let t = TableLifecycle::create(Mode::Local, OWNER);
    assert!(same(&t, &reference::Ref::init(Mode::Local)));
    assert_eq!(t.owner(), OWNER);
    assert_eq!(t.leader(), Some(OWNER));
    invariants(&t).unwrap();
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
    assert!(
        joined.present().contains(&BOB),
        "joining connects the member"
    );
    assert_eq!(joined.leader(), Some(OWNER), "the owner keeps the lead");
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
        A::BeginHand {
            actor: BOB,
            computers: 0,
        },
    ] {
        assert_eq!(t.apply(action), Err(E::PermissionDenied), "{action:?}");
    }
    assert_eq!(
        t.apply(A::BeginHand {
            actor: CAROL,
            computers: 0,
        }),
        Err(E::NotMember),
        "a non-member is refused before authorization"
    );
}

#[test]
fn the_owner_leads_while_connected_and_takes_the_lead_back() {
    let t = joined();
    let away = t.disconnect(OWNER, 7).unwrap();
    assert_eq!(away.leader(), Some(BOB), "the only connected member leads");
    assert_eq!(
        away.version(),
        t.version(),
        "presence is not a committed operation"
    );
    let bob_selects = away
        .apply(A::SelectGame {
            actor: BOB,
            game: Game::Holdem,
        })
        .unwrap();
    assert_eq!(bob_selects.game(), Some(Game::Holdem));
    assert_eq!(
        away.apply(A::RotateInvite { actor: BOB }),
        Err(E::PermissionDenied),
        "rotation stays with the owner"
    );
    assert!(
        away.apply(A::RotateInvite { actor: OWNER }).is_ok(),
        "the owner rotates even while away"
    );
    let back = away.connect(OWNER).unwrap();
    assert_eq!(back.leader(), Some(OWNER));
    assert_eq!(back.connect(OWNER), Err(E::AlreadyPresent));
    assert_eq!(back.connect(CAROL), Err(E::NotMember));
    assert_eq!(
        back.disconnect(OWNER, 0).unwrap().disconnect(OWNER, 0),
        Err(E::NotPresent)
    );
}

#[test]
fn a_departing_acting_leader_hands_over_by_entropy() {
    let t = TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::Join {
            member: BOB,
            invite_epoch: 1,
        })
        .and_then(|t| {
            t.apply(A::Join {
                member: CAROL,
                invite_epoch: 1,
            })
        })
        .unwrap();
    let away = t.disconnect(OWNER, 1).unwrap();
    assert_eq!(away.leader(), Some(CAROL), "index 1 of {{bob, carol}}");
    let kept = away.disconnect(BOB, 0).unwrap();
    assert_eq!(
        kept.leader(),
        Some(CAROL),
        "a connected leader keeps the lead"
    );
    let empty = kept.disconnect(CAROL, 0).unwrap();
    assert_eq!(empty.leader(), None);
    let first_back = empty.connect(BOB).unwrap();
    assert_eq!(first_back.leader(), Some(BOB));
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
    assert_eq!(
        t.apply(A::BeginHand {
            actor: OWNER,
            computers: 0,
        }),
        Err(E::Archived)
    );
    assert_eq!(t.apply(A::Archive { actor: OWNER }), Err(E::Archived));
    assert!(
        t.apply(A::Link { member: BOB }).is_ok(),
        "the model allows linking on an archived table"
    );
    let restored = t.apply(A::Restore { actor: OWNER }).unwrap();
    assert_eq!(restored.phase(), Phase::Idle);
    assert_eq!(restored.invite_epoch(), 2);
    assert_eq!(
        restored.apply(A::Join {
            member: CAROL,
            invite_epoch: 1,
        }),
        Err(E::InviteInactive)
    );
    assert!(
        restored
            .apply(A::Join {
                member: CAROL,
                invite_epoch: 2,
            })
            .is_ok()
    );
    assert_eq!(
        restored.apply(A::Restore { actor: OWNER }),
        Err(E::NotArchived)
    );
}

#[test]
fn a_hand_pins_the_game() {
    let t = table_with_hand_ready();
    assert_eq!(
        TableLifecycle::create(Mode::Cloud, OWNER).apply(A::BeginHand {
            actor: OWNER,
            computers: 0,
        }),
        Err(E::NoGameSelected)
    );
    let solo = TableLifecycle::create(Mode::Cloud, OWNER)
        .apply(A::SelectGame {
            actor: OWNER,
            game: Game::Holdem,
        })
        .unwrap();
    assert_eq!(
        solo.apply(A::BeginHand {
            actor: OWNER,
            computers: 0,
        }),
        Err(E::NotEnoughMembers)
    );
    // One member with a computer seat makes two occupants (#1582).
    let playing = solo
        .apply(A::BeginHand {
            actor: OWNER,
            computers: 1,
        })
        .expect("one member and a computer seat start a hand");
    assert_eq!(playing.phase(), Phase::Playing);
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

    let playing = t
        .apply(A::BeginHand {
            actor: OWNER,
            computers: 0,
        })
        .unwrap();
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

/// The trace TLC 1.7.4 reports for `spec/alternatives/TableLifecycleNoRecheck.cfg`
/// (`OnlyLeaderHostActions` violated): the owner drafts a game selection while
/// leading (State 2), disconnects so nobody leads (State 3), then the draft
/// commits as the owner (State 4). With the re-check the commit is refused.
#[test]
fn replay_no_recheck_owner_commits_after_disconnecting() {
    let s1 = TableLifecycle::create(Mode::Cloud, OWNER);
    let draft = A::SelectGame {
        actor: OWNER,
        game: Game::Holdem,
    };
    let reference = reference::Ref::init(Mode::Cloud);
    let r2 = reference
        .draft(0, Req::Select(Game::Holdem))
        .expect("State 2: DraftHost");
    let s3 = s1.disconnect(OWNER, 0).unwrap();
    let r3 = r2.disconnect(0, 0).expect("State 3: Disconnect");
    assert!(same(&s3, &r3));
    assert_eq!(s3.leader(), None);
    assert_eq!(
        s3.apply(draft),
        Err(E::PermissionDenied),
        "State 4 is refused"
    );
    let (r4, applied) = r3.commit(0).expect("CommitHost is enabled");
    assert!(
        !applied && same(&s3, &r4),
        "refused commit leaves the table unchanged"
    );
}

/// The deposed-acting-leader case named in the alternative config: Bob drafts
/// while acting for the absent owner, the owner reconnects, Bob's commit is refused.
#[test]
fn replay_no_recheck_deposed_acting_leader() {
    let away = joined().disconnect(OWNER, 0).unwrap();
    assert_eq!(away.leader(), Some(BOB));
    let back = away.connect(OWNER).unwrap();
    for stale in [
        A::SelectGame {
            actor: BOB,
            game: Game::Euchre,
        },
        A::BeginHand {
            actor: BOB,
            computers: 0,
        },
    ] {
        assert_eq!(back.apply(stale), Err(E::PermissionDenied), "{stale:?}");
    }
}

/// The `Lifecycle` break named in the alternative config: a game selection
/// drafted while idle commits after a hand started.
#[test]
fn replay_no_recheck_selection_drafted_before_a_hand_started() {
    let idle = table_with_hand_ready();
    let stale = A::SelectGame {
        actor: OWNER,
        game: Game::BigTwo,
    };
    assert!(idle.apply(stale).is_ok(), "valid when drafted");
    let playing = idle
        .apply(A::BeginHand {
            actor: OWNER,
            computers: 0,
        })
        .unwrap();
    assert_eq!(playing.apply(stale), Err(E::HandInProgress));
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Act(A),
    Draft(MemberId, Req),
    Commit(MemberId),
    Connect(MemberId),
    Disconnect(MemberId, u64),
    Host(bool),
}

fn member() -> impl Strategy<Value = MemberId> {
    (0..PLAYERS).prop_map(MemberId)
}

fn game() -> impl Strategy<Value = Game> {
    prop::sample::select(Game::ALL.to_vec())
}

fn req() -> impl Strategy<Value = Req> {
    prop_oneof![
        game().prop_map(Req::Select),
        (0u8..=1).prop_map(Req::Begin),
        Just(Req::End)
    ]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (member(), 0u32..4).prop_map(|(member, invite_epoch)| Step::Act(A::Join { member, invite_epoch })),
        1 => member().prop_map(|member| Step::Act(A::Link { member })),
        1 => member().prop_map(|actor| Step::Act(A::RotateInvite { actor })),
        1 => member().prop_map(|actor| Step::Act(A::Archive { actor })),
        1 => member().prop_map(|actor| Step::Act(A::Restore { actor })),
        4 => (member(), req()).prop_map(|(p, r)| Step::Draft(p, r)),
        4 => member().prop_map(Step::Commit),
        2 => member().prop_map(Step::Connect),
        2 => (member(), any::<u64>()).prop_map(|(p, e)| Step::Disconnect(p, e)),
        1 => any::<bool>().prop_map(Step::Host),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_walk(local in any::<bool>(), steps in prop::collection::vec(step(), 0..80)) {
        let mode = if local { Mode::Local } else { Mode::Cloud };
        let mut engine = TableLifecycle::create(mode, OWNER);
        let mut model = reference::Ref::init(mode);
        for (i, s) in steps.into_iter().enumerate() {
            let (next_engine, next_model, actor) = match s {
                Step::Host(online) => (engine.with_authority_online(online), model.host(online), None),
                Step::Connect(p) => {
                    let (e, m) = (engine.connect(p), model.connect(p.0));
                    prop_assert_eq!(e.is_ok(), m.is_some(), "step {} connect {:?}: {:?}", i, p, e);
                    (e.unwrap_or_else(|_| engine.clone()), m.unwrap_or_else(|| model.clone()), None)
                }
                Step::Disconnect(p, entropy) => {
                    let (e, m) = (engine.disconnect(p, entropy), model.disconnect(p.0, entropy));
                    prop_assert_eq!(e.is_ok(), m.is_some(), "step {} disconnect {:?}: {:?}", i, p, e);
                    (e.unwrap_or_else(|_| engine.clone()), m.unwrap_or_else(|| model.clone()), None)
                }
                Step::Draft(p, r) => {
                    // A draft is the client's view only: the engine is not written.
                    (engine.clone(), model.draft(p.0, r).unwrap_or_else(|| model.clone()), None)
                }
                Step::Commit(p) => match (model.pending[usize::try_from(p.0).unwrap()], model.commit(p.0)) {
                    (Some(r), Some((m, applied))) => {
                        let got = engine.apply(r.action(p));
                        prop_assert_eq!(got.is_ok(), applied,
                            "step {} commit {:?} by {:?}: engine {:?}", i, r, p, got);
                        (got.unwrap_or_else(|_| engine.clone()), m, Some(p))
                    }
                    _ => (engine.clone(), model.clone(), None),
                },
                Step::Act(action) => {
                    let expected = model.step(action);
                    let got = engine.apply(action);
                    prop_assert_eq!(got.is_ok(), expected.is_some(),
                        "step {} {:?}: engine {:?}, model enabled {}", i, action, got, expected.is_some());
                    (got.unwrap_or_else(|_| engine.clone()),
                     expected.unwrap_or_else(|| model.clone()),
                     Some(action.actor()))
                }
            };
            prop_assert!(same(&next_engine, &next_model), "step {}: engine and model diverged", i);
            prop_assert_eq!(invariants(&next_engine), Ok(()), "invariants after step {}", i);
            prop_assert_eq!(step_ok(&engine, &next_engine, actor), Ok(()), "step property at step {}", i);
            engine = next_engine;
            model = next_model;
        }
    }
}
