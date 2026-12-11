//! The account table index (#257): one keyed-index entry per principal
//! per table, maintained atomically with the table head.
//!
//! The key is `{issuer}/{subject}/{table}` in the `"accounts"` keyed
//! index, so `ListMySessions` (#86) can enumerate a principal's tables
//! with one bounded prefix scan ([`dekki_store::Store::list_entries`])
//! and verify each entry against its table's head. The issuer scopes
//! the subject: the same subject under another issuer is a different
//! account. Subjects never contain `/` (Identity Platform UIDs, UUIDs
//! and local principal IDs), so the `/` after the subject delimits the
//! prefix exactly — a `principal-1/` scan never matches `principal-10/`.
//!
//! ## Retention rule (pinned here, per #70 and #86)
//!
//! A retired member keeps access to the history they took part in, so
//! leaving or being removed does **not** delete the entry: it updates
//! the value to [`AccountMembership::Retired`], and the table stays
//! listed as archived / history-only. The entry is deleted only when
//! the account itself is deleted (#97, per #70: "deletes the account
//! index entry"). A member who rejoins with a fresh invite puts the
//! entry back to [`AccountMembership::Member`] under the same key.
//!
//! A member who leaves mid-hand is [`AccountMembership::Leaving`]:
//! retirement is queued at settlement, and the value flips to
//! `Retired` when the hand settles (`EndHand`, game-flow slice — a
//! follow-up on #257, since the machine has no `EndHand` yet). Either
//! value is history-only: neither can access live state.

use dekki_auth::Principal;
use dekki_store::{IndexOp, TableId};
use dekki_table::{command::Commit, lifecycle::Phase};

use crate::machine::{SessionState, TableCommand, TableEvent};

/// The keyed index holding one entry per principal per table.
pub const ACCOUNTS_INDEX: &str = "accounts";

/// The value of an account table index entry: the member's standing on
/// that table, as of the last membership change committed to the head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountMembership {
    /// An active member: the table is resumable.
    Member,
    /// Left mid-hand; retirement is queued at settlement.
    Leaving,
    /// Left or removed: history-only, never live.
    Retired,
}

impl AccountMembership {
    /// The stored value: `member`, `leaving` or `retired`.
    #[must_use]
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Member => b"member",
            Self::Leaving => b"leaving",
            Self::Retired => b"retired",
        }
    }

    /// Parse a stored value; `None` for anything this module never wrote.
    #[must_use]
    pub fn from_bytes(value: &[u8]) -> Option<Self> {
        match value {
            b"member" => Some(Self::Member),
            b"leaving" => Some(Self::Leaving),
            b"retired" => Some(Self::Retired),
            _ => None,
        }
    }
}

/// The account table index key for `principal` on `table`:
/// `{issuer}/{subject}/{table}`.
#[must_use]
pub fn account_key(principal: &Principal, table: &TableId) -> String {
    format!("{}/{}/{}", principal.issuer, principal.subject, table.0)
}

/// The prefix of every account table index key for `principal`:
/// `{issuer}/{subject}/`.
#[must_use]
pub fn account_key_prefix(principal: &Principal) -> String {
    format!("{}/{}/", principal.issuer, principal.subject)
}

/// The [`IndexOp::Put`] that records `principal`'s standing on `table`.
#[must_use]
pub fn put_op(principal: &Principal, table: &TableId, standing: AccountMembership) -> IndexOp {
    IndexOp::Put {
        index: ACCOUNTS_INDEX.to_owned(),
        key: account_key(principal, table),
        value: standing.as_bytes().to_vec(),
    }
}

/// The index operations a committed command implies for the account
/// table index, derived from the command and the committed head. Pure:
/// `execute_indexed` calls it again on every conflict retry, and the
/// operations re-derive from the fresh commit each time.
///
/// * `Join` puts the joiner as a member; `CreateSession` puts the
///   creator the same way, through `create_indexed` instead.
/// * `Leave` puts the leaver as leaving (mid-hand) or retired (idle).
/// * `RemoveMember` puts the removed member as retired.
/// * Every other command changes no membership, so it implies nothing;
///   archiving and restoring a table leave the entries alone — the
///   head's phase is what makes the table archived for the list.
#[must_use]
pub fn accounts_ops(
    table: &TableId,
    command: &TableCommand,
    actor: &Principal,
    commit: &Commit<SessionState, TableEvent, Principal>,
) -> Vec<IndexOp> {
    match command {
        TableCommand::Join { .. } => vec![put_op(actor, table, AccountMembership::Member)],
        TableCommand::Leave => {
            let standing = if commit.head.state.lifecycle().phase() == Phase::Playing {
                AccountMembership::Leaving
            } else {
                AccountMembership::Retired
            };
            vec![put_op(actor, table, standing)]
        }
        TableCommand::RemoveMember { member } => {
            let Some(principal) = commit.head.state.membership.principal_for(*member) else {
                // Unreachable: removal only commits for a member the
                // table knows, and retirement keeps the binding. No
                // operation is safer than a wrong one.
                return Vec::new();
            };
            vec![put_op(principal, table, AccountMembership::Retired)]
        }
        // An applied account link (#66): the account is a member here
        // now. The guest keeps a retired entry when its own ID was the one
        // retired, so its history stays listed; when its ID moved to the
        // account, the guest principal is bound to nothing on this table
        // and its entry goes.
        TableCommand::LinkAccount { account, .. } => {
            let membership = &commit.head.state.membership;
            let guest_op = if membership.member_for(actor).is_some() {
                put_op(actor, table, AccountMembership::Retired)
            } else {
                IndexOp::Delete {
                    index: ACCOUNTS_INDEX.to_owned(),
                    key: account_key(actor, table),
                }
            };
            vec![put_op(account, table, AccountMembership::Member), guest_op]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_auth::PrincipalKind;
    use dekki_ledger::AdjustKind;
    use dekki_proto::v1::Game as ProtoGame;
    use dekki_proto::v1::GameRules;
    use dekki_table::{
        command::{
            Applied, Context, Head, Machine, PayloadDigest, Receipt, ReceiptKey, RequestId,
            Sequenced,
        },
        lifecycle::MemberId,
    };

    use crate::machine::{MintedInvite, TableError, TableMachine};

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

    fn holdem_rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    fn apply(
        machine: &TableMachine,
        state: &SessionState,
        who: &Principal,
        command: &TableCommand,
    ) -> Result<Applied<SessionState, TableEvent>, TableError> {
        machine.apply(state, who, command, &ctx())
    }

    /// A minted invite for command tests: the machine never opens the
    /// envelope, so placeholder bytes stand in for a sealed code.
    fn minted_invite() -> MintedInvite {
        MintedInvite {
            envelope: dekki_invite::InviteEnvelope {
                wrapped_key: vec![1; 48],
                ciphertext: vec![2; 28],
            },
            tags: dekki_invite::InviteIndexTags {
                current: dekki_invite::IndexTag {
                    version: 1,
                    tag: [3; 32],
                },
                previous: None,
            },
            created_at_ms: 1_000,
        }
    }

    /// Hold'em hand deals the ledger's stacks, so the members need chips
    /// before `BeginHand` (#288). Mirrors the `fund_both` helper in the
    /// `machine` tests: the grant is the host funding the test table.
    fn fund_both(machine: &TableMachine, state: &SessionState, owner: &Principal) -> SessionState {
        let mut state = state.clone();
        for member in [MemberId(1), MemberId(2)] {
            let granted = apply(
                machine,
                &state,
                owner,
                &TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
            )
            .expect("host grants the test stack");
            state = granted.state;
        }
        state
    }

    /// A commit carrying `applied`, as `execute_indexed` would derive
    /// operations from it. Only the head state matters here.
    fn commit_for(
        applied: Applied<SessionState, TableEvent>,
    ) -> Commit<SessionState, TableEvent, Principal> {
        Commit {
            head: Head {
                state: applied.state,
                version: 1,
                next_cursor: 2,
                authority_epoch: 1,
            },
            events: applied
                .events
                .into_iter()
                .enumerate()
                .map(|(index, event)| Sequenced {
                    cursor: index as u64 + 1,
                    version: 1,
                    event,
                })
                .collect(),
            receipt: Receipt {
                key: ReceiptKey {
                    principal: principal("actor"),
                    request_id: RequestId(1),
                },
                digest: PayloadDigest([0; 32]),
                expected_version: 0,
                expected_turn_token: 0,
                authority_epoch: 1,
                committed_version: 1,
                first_cursor: 1,
                end_cursor: 1,
                committed_at_ms: 1_000,
            },
        }
    }

    fn table() -> TableId {
        TableId("table-1".to_owned())
    }

    fn owner_state() -> SessionState {
        SessionState::create(
            "Friday game".to_owned(),
            principal("owner"),
            "Owner".to_owned(),
            "table-1".to_owned(),
        )
    }

    fn joined_state() -> SessionState {
        let machine = TableMachine::default();
        let state = owner_state();
        let joined = apply(
            &machine,
            &state,
            &principal("guest"),
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        joined.state
    }

    fn playing_state() -> SessionState {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = joined_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("owner selects a game");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        state = fund_both(&machine, &state, &owner);
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        begun.state
    }

    #[test]
    fn join_puts_the_joiner_as_member() {
        let machine = TableMachine::default();
        let guest = principal("guest");
        let command = TableCommand::Join {
            invite_epoch: 1,
            display_name: "Guest".to_owned(),
        };
        let applied = apply(&machine, &owner_state(), &guest, &command).expect("join succeeds");
        assert_eq!(
            accounts_ops(&table(), &command, &guest, &commit_for(applied)),
            vec![put_op(&guest, &table(), AccountMembership::Member)]
        );
    }

    #[test]
    fn leave_idle_puts_the_leaver_as_retired() {
        let machine = TableMachine::default();
        let guest = principal("guest");
        let command = TableCommand::Leave;
        let applied = apply(&machine, &joined_state(), &guest, &command).expect("leave succeeds");
        assert_eq!(
            accounts_ops(&table(), &command, &guest, &commit_for(applied)),
            vec![put_op(&guest, &table(), AccountMembership::Retired)]
        );
    }

    #[test]
    fn leave_mid_hand_puts_the_leaver_as_leaving() {
        let machine = TableMachine::default();
        let guest = principal("guest");
        let command = TableCommand::Leave;
        let applied = apply(&machine, &playing_state(), &guest, &command).expect("leave succeeds");
        assert_eq!(
            accounts_ops(&table(), &command, &guest, &commit_for(applied)),
            vec![put_op(&guest, &table(), AccountMembership::Leaving)]
        );
    }

    #[test]
    fn remove_member_puts_the_target_as_retired() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let command = TableCommand::RemoveMember {
            member: MemberId(2),
        };
        let applied = apply(&machine, &joined_state(), &owner, &command).expect("remove succeeds");
        // The operation names the removed member's principal, not the actor's.
        assert_eq!(
            accounts_ops(&table(), &command, &owner, &commit_for(applied)),
            vec![put_op(&guest, &table(), AccountMembership::Retired)]
        );
    }

    #[test]
    fn rejoin_puts_the_entry_back_to_member() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = joined_state();
        let left = apply(&machine, &state, &guest, &TableCommand::Leave).expect("leave succeeds");
        state = left.state;
        // Retirement recorded the invite epoch (1), and a join must
        // present the table's current epoch, so rejoining needs a
        // rotated invite first.
        let rotated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect("rotate succeeds");
        state = rotated.state;
        let command = TableCommand::Join {
            invite_epoch: 2,
            display_name: "Guest".to_owned(),
        };
        let applied = apply(&machine, &state, &guest, &command).expect("rejoin succeeds");
        assert_eq!(
            accounts_ops(&table(), &command, &guest, &commit_for(applied)),
            vec![put_op(&guest, &table(), AccountMembership::Member)]
        );
    }

    #[test]
    fn archive_restore_and_other_commands_imply_nothing() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let state = joined_state();
        for command in [
            TableCommand::RotateInvite {
                invite: minted_invite(),
            },
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            TableCommand::SetReady { ready: true },
        ] {
            let applied = apply(&machine, &state, &owner, &command)
                .unwrap_or_else(|error| panic!("{command:?} applies: {error}"));
            assert_eq!(
                accounts_ops(&table(), &command, &owner, &commit_for(applied)),
                Vec::<IndexOp>::new(),
                "{command:?} changes no membership"
            );
        }
        // Archive, then restore the archived table: neither touches
        // membership — the head's phase is what makes the table
        // archived for the list.
        let archived =
            apply(&machine, &state, &owner, &TableCommand::Archive).expect("archive applies");
        let archived_state = archived.state.clone();
        assert_eq!(
            accounts_ops(
                &table(),
                &TableCommand::Archive,
                &owner,
                &commit_for(archived)
            ),
            Vec::<IndexOp>::new(),
            "archive changes no membership"
        );
        let restored = apply(
            &machine,
            &archived_state,
            &owner,
            &TableCommand::Restore {
                invite: minted_invite(),
            },
        )
        .expect("restore applies");
        assert_eq!(
            accounts_ops(
                &table(),
                &TableCommand::Restore {
                    invite: minted_invite(),
                },
                &owner,
                &commit_for(restored)
            ),
            Vec::<IndexOp>::new(),
            "restore changes no membership"
        );
    }

    #[test]
    fn keys_and_prefixes_delimit_the_subject() {
        let owner = principal("owner");
        assert_eq!(account_key(&owner, &table()), "dekki-test/owner/table-1");
        assert_eq!(account_key_prefix(&owner), "dekki-test/owner/");
        // "owner" is a string prefix of "owner2", but the "/" after the
        // subject delimits the scan.
        let other = principal("owner2");
        assert!(!account_key(&other, &table()).starts_with(&account_key_prefix(&owner)));
        assert!(account_key(&owner, &table()).starts_with(&account_key_prefix(&owner)));
    }

    #[test]
    fn membership_values_round_trip() {
        for standing in [
            AccountMembership::Member,
            AccountMembership::Leaving,
            AccountMembership::Retired,
        ] {
            assert_eq!(
                AccountMembership::from_bytes(standing.as_bytes()),
                Some(standing)
            );
        }
        assert_eq!(AccountMembership::from_bytes(b"unknown"), None);
    }

    /// An applied account link (#66) puts the account as a member and
    /// drops the guest's entry when its ID moved to the account, or marks
    /// it retired when the guest's own ID was the one retired.
    #[test]
    fn link_account_moves_the_index_entry_to_the_account() {
        use dekki_table::account::KeepMembership;
        let machine = TableMachine::default();
        let (guest, account) = (principal("guest"), principal("account"));
        let state = joined_state();
        let link = TableCommand::LinkAccount {
            account: account.clone(),
            resolution: None,
        };
        let applied = apply(&machine, &state, &guest, &link).expect("transfer applies");
        assert_eq!(
            accounts_ops(&table(), &link, &guest, &commit_for(applied)),
            vec![
                put_op(&account, &table(), AccountMembership::Member),
                IndexOp::Delete {
                    index: ACCOUNTS_INDEX.to_owned(),
                    key: account_key(&guest, &table()),
                },
            ]
        );

        let join = TableCommand::Join {
            invite_epoch: 1,
            display_name: "Account".to_owned(),
        };
        let both = apply(&machine, &state, &account, &join)
            .expect("account joins")
            .state;
        let guest_id = both.active_member(&guest).expect("guest");
        let account_id = both.active_member(&account).expect("account");
        let resolve = TableCommand::LinkAccount {
            account: account.clone(),
            resolution: Some((guest_id, account_id, KeepMembership::Account)),
        };
        let applied = apply(&machine, &both, &guest, &resolve).expect("resolution applies");
        assert_eq!(
            accounts_ops(&table(), &resolve, &guest, &commit_for(applied)),
            vec![
                put_op(&account, &table(), AccountMembership::Member),
                put_op(&guest, &table(), AccountMembership::Retired),
            ]
        );
    }
}
