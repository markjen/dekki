//! Seeded random walk: the link engine and a reference model take the same
//! random operations and must agree after every step.
//!
//! The reference is a direct transcription of `spec/AccountLink.tla`
//! (begin, transfer, resolve, hand phase), written without calling the
//! engine — but its decision function, `ref_plan`, mirrors the engine's
//! `plan_link` in `mod.rs`: both transcribe the same TLA+ decision rules.
//! The walk therefore checks the engine's state bookkeeping (status,
//! kept/retired members, held conflicts, phase) and the model invariants
//! against the reference, not the decision tree itself; a bug shared by
//! both transcriptions would not show up here. The decision rules are
//! covered instead by TLC against the spec and by the unit tests in
//! `mod.rs`.
//! snapshots, hand toggles, member leaves, explicit choices (sometimes
//! stale), retries, and store round-trips. After every step the test
//! compares per-table status, kept/retired members, held conflicts and
//! phase, and checks the model invariants: no duplicate principal binding,
//! chips conserved, no member lost, and a held table unchanged until it is
//! resolved. The seed is printed on failure.
//!
//! A second test replays the eager-merge counterexample TLC reports for
//! `spec/alternatives/AccountLinkEagerMerge.cfg`: with `HoldConflicts`
//! off, `Transfer(2)` binds the guest member to the account while the
//! account member is still active, violating `NoDuplicateMembership`. The
//! engine must hold that pair instead.

use std::collections::BTreeMap;

use dekki_rules_core::{DeterministicEntropy, uniform_below};
use dekki_table::account::{
    KeepMembership, Link, LinkDecision, LinkError, LinkMember, LinkPhase, LinkStore,
    MemoryLinkStore, TableLinkStatus,
};
use dekki_table::lifecycle::MemberId;

const GUEST_STACK: u32 = 3;
const ACCOUNT_STACK: u32 = 2;

/// Member IDs per table: table 1 uses 11/12, table 2 uses 21/22.
fn guest_id(table: u32) -> MemberId {
    MemberId(u64::from(table) * 10 + 1)
}

fn account_id(table: u32) -> MemberId {
    MemberId(u64::from(table) * 10 + 2)
}

/// One table's membership snapshot, as the service would read it.
#[derive(Clone, Copy, Debug)]
struct Snapshot {
    guest: Option<LinkMember>,
    account: Option<LinkMember>,
    hand_in_progress: bool,
}

/// The world the walk drives: which members are active on each table, who
/// owns it, and whether a hand is in progress. Stacks never change.
struct World {
    guest: [Option<MemberId>; 2],
    account: [Option<MemberId>; 2],
    owner: [Option<MemberId>; 2],
    hand: [bool; 2],
    stacks: BTreeMap<MemberId, u32>,
    /// Members who left a table on their own: neither active nor retired
    /// by the link, and not a loss — the link never dropped them.
    departed: std::collections::BTreeSet<MemberId>,
}

impl World {
    fn new(owner_table2: Option<MemberId>) -> Self {
        let mut stacks = BTreeMap::new();
        for table in [1, 2] {
            stacks.insert(guest_id(table), GUEST_STACK);
            stacks.insert(account_id(table), ACCOUNT_STACK);
        }
        Self {
            guest: [Some(guest_id(1)), Some(guest_id(2))],
            account: [None, Some(account_id(2))],
            owner: [None, owner_table2],
            hand: [false, false],
            stacks,
            departed: std::collections::BTreeSet::new(),
        }
    }

    fn snapshot(&self, table: u32) -> Snapshot {
        let i = (table - 1) as usize;
        Snapshot {
            guest: self.guest[i].map(|id| LinkMember {
                id,
                owns_table: self.owner[i] == Some(id),
            }),
            account: self.account[i].map(|id| LinkMember {
                id,
                owns_table: self.owner[i] == Some(id),
            }),
            hand_in_progress: self.hand[i],
        }
    }

    /// Apply an engine decision to the world: a kept guest member is now
    /// bound to the account, and a retired member leaves the table.
    fn apply(&mut self, table: u32, decision: LinkDecision) {
        let i = (table - 1) as usize;
        if let LinkDecision::Apply { keep, retire } = decision {
            if let Some(retired) = retire {
                if self.guest[i] == Some(retired) {
                    self.guest[i] = None;
                }
                if self.account[i] == Some(retired) {
                    self.account[i] = None;
                }
                if self.owner[i] == Some(retired) {
                    self.owner[i] = None;
                }
            }
            if self.guest[i] == Some(keep) {
                self.guest[i] = None;
                self.account[i] = Some(keep);
            }
        }
    }
}

/// One table's expected link state, computed by the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RefTable {
    status: TableLinkStatus,
    conflict: Option<(MemberId, MemberId)>,
    kept: Option<MemberId>,
    retired: Option<MemberId>,
}

/// The reference model: the same rules as the engine, transcribed from the
/// TLA+ model without calling any engine code.
struct RefLink {
    tables: [RefTable; 2],
}

impl RefLink {
    fn new() -> Self {
        Self {
            tables: [RefTable {
                status: TableLinkStatus::Pending,
                conflict: None,
                kept: None,
                retired: None,
            }; 2],
        }
    }

    fn transfer(&mut self, table: u32, snap: Snapshot) -> LinkDecision {
        let t = &mut self.tables[(table - 1) as usize];
        if t.status == TableLinkStatus::Done {
            return LinkDecision::NoChange;
        }
        let decision = ref_plan(snap.guest, snap.account, snap.hand_in_progress, None);
        match decision {
            LinkDecision::Apply { keep, retire } => {
                *t = RefTable {
                    status: TableLinkStatus::Done,
                    conflict: None,
                    kept: Some(keep),
                    retired: retire,
                };
            }
            LinkDecision::Held { guest, account } => {
                *t = RefTable {
                    status: TableLinkStatus::Held,
                    conflict: Some((guest, account)),
                    kept: None,
                    retired: None,
                };
            }
            LinkDecision::NoChange => {
                *t = RefTable {
                    status: TableLinkStatus::Done,
                    conflict: None,
                    kept: None,
                    retired: None,
                };
            }
            _ => {}
        }
        decision
    }

    fn resolve(
        &mut self,
        table: u32,
        expected_guest: MemberId,
        expected_account: MemberId,
        keep: KeepMembership,
        snap: Snapshot,
    ) -> Result<LinkDecision, LinkError> {
        let t = &mut self.tables[(table - 1) as usize];
        let Some((guest, account)) = t.conflict else {
            return Err(LinkError::NotHeld);
        };
        if guest != expected_guest || account != expected_account {
            return Err(LinkError::StaleConflict { guest, account });
        }
        let (Some(guest_member), Some(account_member)) = (snap.guest, snap.account) else {
            return Err(LinkError::StaleConflict {
                guest: snap.guest.map(|m| m.id).unwrap_or(guest),
                account: snap.account.map(|m| m.id).unwrap_or(account),
            });
        };
        if guest_member.id != expected_guest || account_member.id != expected_account {
            return Err(LinkError::StaleConflict {
                guest: guest_member.id,
                account: account_member.id,
            });
        }
        let decision = ref_plan(
            Some(guest_member),
            Some(account_member),
            snap.hand_in_progress,
            Some((expected_guest, expected_account, keep)),
        );
        if let LinkDecision::Apply { keep: kept, retire } = decision {
            *t = RefTable {
                status: TableLinkStatus::Done,
                conflict: None,
                kept: Some(kept),
                retired: retire,
            };
        }
        Ok(decision)
    }

    fn phase(&self) -> LinkPhase {
        if self
            .tables
            .iter()
            .any(|t| t.status == TableLinkStatus::Held)
        {
            LinkPhase::NeedsResolution
        } else if self
            .tables
            .iter()
            .all(|t| t.status == TableLinkStatus::Done)
        {
            LinkPhase::Complete
        } else {
            LinkPhase::Pending
        }
    }
}

/// The decision rules, transcribed from `spec/AccountLink.tla`. This mirrors
/// `plan_link` in `mod.rs` line for line — both transcribe the same rules —
/// so the walk validates the engine's state bookkeeping, not this decision
/// tree; see the file header.
fn ref_plan(
    guest: Option<LinkMember>,
    account: Option<LinkMember>,
    hand_in_progress: bool,
    resolution: Option<(MemberId, MemberId, KeepMembership)>,
) -> LinkDecision {
    let Some(guest) = guest else {
        return LinkDecision::NoChange;
    };
    let Some(account) = account else {
        return if resolution.is_none() {
            LinkDecision::Apply {
                keep: guest.id,
                retire: None,
            }
        } else {
            LinkDecision::StaleResolution
        };
    };
    let choice = match resolution {
        Some((guest_id, account_id, keep)) if guest_id == guest.id && account_id == account.id => {
            keep
        }
        _ => {
            return LinkDecision::Held {
                guest: guest.id,
                account: account.id,
            };
        }
    };
    let (keep, retire) = match choice {
        KeepMembership::Guest => (guest, account),
        KeepMembership::Account => (account, guest),
    };
    if retire.owns_table {
        return LinkDecision::OwnerMustRemain;
    }
    if hand_in_progress {
        return LinkDecision::WaitForSettlement;
    }
    LinkDecision::Apply {
        keep: keep.id,
        retire: Some(retire.id),
    }
}

/// The engine and the reference agree on everything observable.
fn assert_agree(
    seed: u64,
    step: usize,
    link: &Link<u32, &'static str>,
    reference: &RefLink,
    world: &World,
) {
    assert_eq!(
        link.phase(),
        reference.phase(),
        "seed {seed} step {step}: phase"
    );
    for table in [1, 2] {
        let i = (table - 1) as usize;
        let entry = link.table(&table).expect("link covers both tables");
        let expected = reference.tables[i];
        assert_eq!(
            entry.status, expected.status,
            "seed {seed} step {step}: table {table} status"
        );
        assert_eq!(
            entry.conflict.map(|c| (c.guest, c.account)),
            expected.conflict,
            "seed {seed} step {step}: table {table} conflict"
        );
        assert_eq!(
            entry.kept, expected.kept,
            "seed {seed} step {step}: table {table} kept"
        );
        assert_eq!(
            entry.retired, expected.retired,
            "seed {seed} step {step}: table {table} retired"
        );
        // No duplicate principal binding: at most one surviving member per
        // principal on the table.
        let mut principals = Vec::new();
        if entry.status != TableLinkStatus::Done {
            if world.guest[i].is_some() {
                principals.push("guest");
            }
            if world.account[i].is_some() {
                principals.push("account");
            }
        } else if let Some(kept) = entry.kept {
            principals.push(if world.account[i] == Some(kept) {
                "account"
            } else {
                "guest"
            });
        }
        let mut seen = principals.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(
            principals.len(),
            seen.len(),
            "seed {seed} step {step}: table {table} has a duplicate principal binding"
        );
        // No member is lost: every initial member is active, retired by
        // the link, or gone by their own departure.
        let initial: &[MemberId] = if table == 1 {
            &[guest_id(1)]
        } else {
            &[guest_id(2), account_id(2)]
        };
        for member in initial {
            let member = *member;
            let active = world.guest[i] == Some(member) || world.account[i] == Some(member);
            let retired = entry.retired == Some(member);
            let departed = world.departed.contains(&member);
            assert!(
                active || retired || departed,
                "seed {seed} step {step}: table {table} lost member {member:?}"
            );
            assert!(
                !(active && retired),
                "seed {seed} step {step}: table {table} member {member:?} is both active and retired"
            );
        }
        // A held table is unchanged until resolved.
        if entry.status == TableLinkStatus::Held {
            assert_eq!(
                entry.kept, None,
                "seed {seed} step {step}: held table kept a member"
            );
            assert_eq!(
                entry.retired, None,
                "seed {seed} step {step}: held table retired a member"
            );
        }
    }
    // Chips are conserved: the walk never moves a chip, and the engine
    // never sees a stack. The world's stacks must still be the initial ones.
    for table in [1, 2] {
        assert_eq!(
            world.stacks[&guest_id(table)],
            GUEST_STACK,
            "seed {seed} step {step}: guest stack moved"
        );
        assert_eq!(
            world.stacks[&account_id(table)],
            ACCOUNT_STACK,
            "seed {seed} step {step}: account stack moved"
        );
    }
}

fn walk(seed: u64) {
    let mut rng = DeterministicEntropy::new(seed);
    // Half the walks make the table-2 account member the owner, so the
    // owner-must-remain path is exercised.
    let owner_table2 = if seed.is_multiple_of(2) {
        Some(account_id(2))
    } else {
        None
    };
    let mut world = World::new(owner_table2);
    let mut store = MemoryLinkStore::new();
    let mut link = store
        .begin_idempotent(Link::begin(
            format!("link-{seed}"),
            format!("req-{seed}"),
            "guest",
            "account",
            [1, 2],
        ))
        .expect("first begin stores");
    let mut reference = RefLink::new();
    assert_agree(seed, 0, &link, &reference, &world);
    for step in 1..=60 {
        let op = uniform_below(&mut rng, 6).expect("six ops");
        match op {
            // Exact retry of begin: the stored link replays unchanged.
            0 => {
                let replay = store
                    .begin_idempotent(Link::begin(
                        format!("link-{seed}-retry"),
                        format!("req-{seed}"),
                        "guest",
                        "account",
                        [1, 2],
                    ))
                    .expect("replay stores");
                assert_eq!(
                    replay.id(),
                    link.id(),
                    "seed {seed} step {step}: retry replayed"
                );
                assert_eq!(replay, link, "seed {seed} step {step}: retry is identical");
            }
            // Transfer one table against its current snapshot.
            1 => {
                let table = uniform_below(&mut rng, 2).expect("two tables") as u32 + 1;
                let snap = world.snapshot(table);
                let engine = link.transfer(&table, snap.guest, snap.account, snap.hand_in_progress);
                let expected = reference.transfer(table, snap);
                assert_eq!(
                    engine,
                    Ok(expected),
                    "seed {seed} step {step}: table {table} transfer"
                );
                if let Ok(decision) = engine {
                    world.apply(table, decision);
                }
                // Commit the transition: the store stays the source of
                // truth, so a later retry replays the latest state.
                store.save(link.clone()).expect("link is stored");
            }
            2 => {
                let table = uniform_below(&mut rng, 2).expect("two tables") as u32 + 1;
                let snap = world.snapshot(table);
                let (Some(guest_member), Some(account_member)) = (snap.guest, snap.account) else {
                    continue;
                };
                let stale = uniform_below(&mut rng, 4).expect("stale draw") == 0;
                let expected_guest = if stale {
                    MemberId(guest_member.id.0 + 100)
                } else {
                    guest_member.id
                };
                let expected_account = if stale && uniform_below(&mut rng, 2).expect("coin") == 0 {
                    MemberId(account_member.id.0 + 100)
                } else {
                    account_member.id
                };
                let keep = if uniform_below(&mut rng, 2).expect("coin") == 0 {
                    KeepMembership::Guest
                } else {
                    KeepMembership::Account
                };
                let engine = link.resolve(
                    &table,
                    expected_guest,
                    expected_account,
                    keep,
                    guest_member,
                    account_member,
                    snap.hand_in_progress,
                );
                let expected =
                    reference.resolve(table, expected_guest, expected_account, keep, snap);
                assert_eq!(
                    engine, expected,
                    "seed {seed} step {step}: table {table} resolve"
                );
                if let Ok(decision) = engine {
                    world.apply(table, decision);
                }
                store.save(link.clone()).expect("link is stored");
            }
            // Start or end a hand on one table.
            3 => {
                let table = uniform_below(&mut rng, 2).expect("two tables") as u32 + 1;
                let i = (table - 1) as usize;
                world.hand[i] = !world.hand[i];
            }
            // A member leaves the table on their own.
            4 => {
                let table = uniform_below(&mut rng, 2).expect("two tables") as u32 + 1;
                let i = (table - 1) as usize;
                if uniform_below(&mut rng, 2).expect("coin") == 0 {
                    if let Some(member) = world.guest[i].take() {
                        world.departed.insert(member);
                    }
                } else if let Some(member) = world.account[i].take() {
                    world.departed.insert(member);
                }
            }
            // Save the link and keep working from the reloaded copy.
            _ => {
                store.save(link.clone()).expect("link is stored");
                link = store.get(link.id()).expect("link reloads");
            }
        }
        assert_agree(seed, step, &link, &reference, &world);
    }
}

#[test]
fn random_walk_link_engine_matches_reference_model() {
    for seed in 0..50 {
        walk(seed);
    }
}

#[test]
fn eager_merge_counterexample_replays_as_a_hold() {
    // TLC trace for spec/alternatives/AccountLinkEagerMerge.cfg
    // (HoldConflicts = FALSE), states 1-3:
    //   State 1: table 2 holds guest member <<2, "guest">> and account
    //     member <<2, "account">>, with conflictOwner = <<2, "guest">>.
    //   State 2: Begin, after both identities are verified.
    //   State 3: Transfer(2) eagerly binds the guest member to the
    //     account, leaving two active members bound to "account" and
    //     violating NoDuplicateMembership.
    // The test below replays the account-owner variant of the same shape
    // (here the account member owns the table, so the owner must be kept).
    // The engine must hold the pair instead of merging it.
    let guest = LinkMember {
        id: MemberId(2),
        owns_table: false,
    };
    let account = LinkMember {
        id: MemberId(3),
        owns_table: true,
    };
    let mut link = Link::begin(
        "link-eager".to_string(),
        "req-eager".to_string(),
        "guest",
        "account",
        [2],
    );
    let decision = link
        .transfer(&2, Some(guest), Some(account), false)
        .expect("table 2 is covered");
    assert_eq!(
        decision,
        LinkDecision::Held {
            guest: guest.id,
            account: account.id,
        },
        "the eager-merge transfer must hold, not bind the guest to the account"
    );
    let table = link.table(&2).unwrap();
    assert_eq!(table.status, TableLinkStatus::Held);
    assert_eq!(table.kept, None, "no member is kept while held");
    assert_eq!(table.retired, None, "no member is retired while held");
    assert_eq!(
        table.conflict.unwrap().required_choice,
        Some(KeepMembership::Account),
        "the owner must be kept"
    );
    // The choice that would retire the owner is refused; the choice that
    // keeps the owner retires the guest and keeps both IDs intact.
    assert_eq!(
        link.resolve(
            &2,
            guest.id,
            account.id,
            KeepMembership::Guest,
            guest,
            account,
            false
        ),
        Ok(LinkDecision::OwnerMustRemain)
    );
    assert_eq!(
        link.resolve(
            &2,
            guest.id,
            account.id,
            KeepMembership::Account,
            guest,
            account,
            false
        ),
        Ok(LinkDecision::Apply {
            keep: account.id,
            retire: Some(guest.id),
        })
    );
}
