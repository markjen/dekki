use dekki_table::lifecycle::{
    DeleteOutcome, Game, LifecycleAction as Action, LifecycleError as Error, MemberId, MemberState,
    Membership, Mode,
};
use proptest::prelude::*;

const OWNER: MemberId = MemberId(0);
const FIRST: MemberId = MemberId(1);
const NEXT: MemberId = MemberId(2);

fn table() -> Membership<&'static str> {
    let mut state = Membership::create(Mode::Cloud, OWNER, "owner");
    state.join("guest", FIRST, 1).unwrap();
    state
}

#[test]
fn removal_retains_the_historical_id_and_requires_a_newer_invite() {
    let mut state = table();
    assert_eq!(state.remove(FIRST, OWNER, 0), Err(Error::PermissionDenied));
    state.remove(OWNER, FIRST, 0).unwrap();
    assert_eq!(state.state(FIRST), Some(MemberState::Retired));
    assert!(!state.can_access_live(FIRST));
    assert_eq!(state.connect(FIRST), Err(Error::NotMember));
    assert_eq!(state.join("guest", NEXT, 1), Err(Error::InviteInactive));
    state
        .apply(Action::RotateInvite { actor: OWNER }, 0)
        .unwrap();
    assert_eq!(state.join("guest", FIRST, 2), Err(Error::AlreadyMember));
    state.join("guest", NEXT, 2).unwrap();
    assert!(state.can_access_live(NEXT));
    assert_eq!(state.active_member(&"guest"), Some(NEXT));
    assert_eq!(state.state(FIRST), Some(MemberState::Retired));
}

#[test]
fn mid_hand_leave_goes_away_and_retires_with_settlement() {
    let mut state = table();
    state
        .apply(
            Action::SelectGame {
                actor: OWNER,
                game: Game::Hearts,
            },
            0,
        )
        .unwrap();
    state
        .apply(
            Action::BeginHand {
                actor: OWNER,
                computers: 0,
            },
            0,
        )
        .unwrap();
    assert_eq!(state.remove(OWNER, FIRST, 0), Err(Error::HandInProgress));
    assert_eq!(state.leave(FIRST, 0), Ok(MemberState::Leaving));
    assert!(state.table().members().contains(&FIRST));
    assert!(!state.table().present().contains(&FIRST));
    assert!(!state.can_access_live(FIRST));
    assert_eq!(
        state.apply(Action::Link { member: FIRST }, 0),
        Err(Error::PermissionDenied)
    );
    let prior = state.table().version();
    assert_eq!(
        state.apply(Action::EndHand { actor: OWNER }, 0),
        Ok(vec![FIRST])
    );
    assert_eq!(state.table().version(), prior + 1);
    assert_eq!(state.state(FIRST), Some(MemberState::Retired));
}

#[test]
fn deletion_retires_at_once_when_idle() {
    let mut state = table();
    assert_eq!(state.request_delete(FIRST, 0), Ok(DeleteOutcome::Completed));
    assert_eq!(state.state(FIRST), Some(MemberState::Retired));
    assert!(!state.deletion_pending(FIRST));
    assert!(state.take_completed_deletions().is_empty());
    // A retired member cannot delete twice.
    assert_eq!(state.request_delete(FIRST, 0), Err(Error::PermissionDenied));
}

#[test]
fn deletion_waits_for_settlement_mid_hand_and_reports_completion() {
    let mut state = table();
    state
        .apply(
            Action::SelectGame {
                actor: OWNER,
                game: Game::Hearts,
            },
            0,
        )
        .unwrap();
    state
        .apply(
            Action::BeginHand {
                actor: OWNER,
                computers: 0,
            },
            0,
        )
        .unwrap();
    assert_eq!(
        state.request_delete(FIRST, 0),
        Ok(DeleteOutcome::PendingUntilSettlement)
    );
    assert!(state.deletion_pending(FIRST));
    assert_eq!(state.state(FIRST), Some(MemberState::Leaving));
    assert!(state.table().members().contains(&FIRST));
    assert!(
        state.take_completed_deletions().is_empty(),
        "nothing completes before settlement"
    );
    assert_eq!(
        state.apply(Action::EndHand { actor: OWNER }, 0),
        Ok(vec![FIRST])
    );
    assert_eq!(state.state(FIRST), Some(MemberState::Retired));
    assert!(!state.deletion_pending(FIRST));
    assert_eq!(state.take_completed_deletions(), vec![FIRST]);
    assert!(
        state.take_completed_deletions().is_empty(),
        "a completed deletion is reported once"
    );
}

#[test]
fn deletion_refuses_the_owner_and_non_members() {
    let mut state = table();
    assert_eq!(
        state.request_delete(OWNER, 0),
        Err(Error::PermissionDenied),
        "the owner keeps the table until it is archived (privacy-data.md §3)"
    );
    assert_eq!(state.request_delete(NEXT, 0), Err(Error::PermissionDenied));
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(58),
        ..ProptestConfig::with_cases(512)
    })]

    #[test]
    fn idle_admission_and_retirement_match_the_model(steps in prop::collection::vec((0u8..4, 1u64..6, 0u32..8), 0..60)) {
        let mut state = Membership::create(Mode::Cloud, OWNER, "owner");
        let mut used = [false; 6];
        let mut member = None;
        let mut epoch = 1;
        let mut retired_at = 0;
        for (action, id, offered) in steps {
            let id = usize::try_from(id).unwrap();
            let member_id = MemberId(u64::try_from(id).unwrap());
            match action {
                0 => {
                    let permitted = !used[id] && member.is_none() && offered == epoch && offered > retired_at;
                    prop_assert_eq!(state.join("guest", member_id, offered).is_ok(), permitted);
                    if permitted {
                        member = Some(id);
                        used[id] = true;
                    }
                }
                1 | 2 => {
                    let result = if action == 1 {
                        state.leave(member_id, 0).map(|_| ())
                    } else {
                        state.remove(OWNER, member_id, 0)
                    };
                    prop_assert_eq!(result.is_ok(), member == Some(id));
                    if result.is_ok() {
                        member = None;
                        retired_at = epoch;
                    }
                }
                _ => {
                    state.apply(Action::RotateInvite { actor: OWNER }, 0).unwrap();
                    epoch += 1;
                }
            }
            prop_assert_eq!(state.table().invite_epoch(), epoch);
            for (index, assigned) in used.iter().enumerate().skip(1) {
                let id = MemberId(u64::try_from(index).unwrap());
                let expected = if *assigned {
                    Some(if member == Some(index) { MemberState::Active } else { MemberState::Retired })
                } else {
                    None
                };
                prop_assert_eq!(state.state(id), expected);
                prop_assert_eq!(state.table().members().contains(&id), member == Some(index));
            }
        }
    }
}

mod account_link {
    //! `Membership::link_account` against `spec/AccountLink.tla` (#66):
    //! `Transfer` binds the guest's established ID to the account,
    //! a pair is `held` until an explicit `Resolve`, the owner is never
    //! retired, retirements wait for settlement, and no step creates a
    //! member.
    use super::*;
    use dekki_table::account::{KeepMembership, LinkDecision};

    const ACCOUNT_ID: MemberId = MemberId(2);

    fn both() -> Membership<&'static str> {
        let mut state = table();
        state.join("account", ACCOUNT_ID, 1).unwrap();
        state
    }

    fn live_count(state: &Membership<&'static str>, principal: &'static str) -> usize {
        state
            .table()
            .members()
            .iter()
            .filter(|member| state.principal_for(**member) == Some(&principal))
            .count()
    }

    #[test]
    fn transfer_keeps_the_guest_member_id_and_replays_as_no_change() {
        let mut state = table();
        let version = state.table().version();
        assert_eq!(
            state.link_account(&"guest", "account", None, 0),
            Ok(LinkDecision::Apply {
                keep: FIRST,
                retire: None
            })
        );
        assert_eq!(state.active_member(&"account"), Some(FIRST));
        assert_eq!(state.active_member(&"guest"), None);
        assert!(state.table().accounts().contains(&FIRST));
        assert_eq!(state.table().version(), version + 1);
        // A retry after the commit finds no guest membership left.
        assert_eq!(
            state.link_account(&"guest", "account", None, 0),
            Ok(LinkDecision::NoChange)
        );
        assert_eq!(state.table().version(), version + 1);
    }

    #[test]
    fn eager_merge_counterexample_holds_the_pair_unchanged() {
        // AccountLinkEagerMerge.cfg: both principals are members.
        let mut state = both();
        let before = state.clone();
        assert_eq!(
            state.link_account(&"guest", "account", None, 0),
            Ok(LinkDecision::Held {
                guest: FIRST,
                account: ACCOUNT_ID
            })
        );
        assert_eq!(state, before);
        // A choice for a different pair is not this pair's choice.
        let stale = Some((FIRST, MemberId(9), KeepMembership::Guest));
        assert!(matches!(
            state.link_account(&"guest", "account", stale, 0),
            Ok(LinkDecision::Held { .. })
        ));
        assert_eq!(state, before);
    }

    #[test]
    fn resolve_keeps_one_id_retires_the_other_and_never_duplicates() {
        for (keep, kept, retired) in [
            (KeepMembership::Guest, FIRST, ACCOUNT_ID),
            (KeepMembership::Account, ACCOUNT_ID, FIRST),
        ] {
            let mut state = both();
            let decision = state
                .link_account(&"guest", "account", Some((FIRST, ACCOUNT_ID, keep)), 0)
                .unwrap();
            assert_eq!(
                decision,
                LinkDecision::Apply {
                    keep: kept,
                    retire: Some(retired)
                }
            );
            assert_eq!(state.active_member(&"account"), Some(kept));
            assert_eq!(
                state.member_for(&"account"),
                Some(kept),
                "live binding wins"
            );
            assert_eq!(state.state(retired), Some(MemberState::Retired));
            assert_eq!(live_count(&state, "account"), 1);
            assert_eq!(live_count(&state, "guest"), 0);
            assert_eq!(state.active_member(&"guest"), None);
        }
    }

    #[test]
    fn the_owner_is_never_retired() {
        // conflictOwner: the guest owns the table.
        let mut state = Membership::create(Mode::Cloud, OWNER, "guest");
        state.join("account", ACCOUNT_ID, 1).unwrap();
        let before = state.clone();
        assert_eq!(
            state.link_account(
                &"guest",
                "account",
                Some((OWNER, ACCOUNT_ID, KeepMembership::Account)),
                0
            ),
            Ok(LinkDecision::OwnerMustRemain)
        );
        assert_eq!(state, before);
        state
            .link_account(
                &"guest",
                "account",
                Some((OWNER, ACCOUNT_ID, KeepMembership::Guest)),
                0,
            )
            .unwrap();
        assert_eq!(state.active_member(&"account"), Some(OWNER));
        assert_eq!(state.table().owner(), OWNER);
    }

    #[test]
    fn retirements_and_leaving_members_wait_for_settlement() {
        let mut state = both();
        state
            .apply(
                Action::SelectGame {
                    actor: OWNER,
                    game: Game::Hearts,
                },
                0,
            )
            .unwrap();
        state
            .apply(
                Action::BeginHand {
                    actor: OWNER,
                    computers: 0,
                },
                0,
            )
            .unwrap();
        let resolution = Some((FIRST, ACCOUNT_ID, KeepMembership::Guest));
        let before = state.clone();
        assert_eq!(
            state.link_account(&"guest", "account", resolution, 0),
            Ok(LinkDecision::WaitForSettlement)
        );
        assert_eq!(state, before);
        // A member Away until settlement defers even a plain transfer.
        let mut away = table();
        away.apply(
            Action::SelectGame {
                actor: OWNER,
                game: Game::Hearts,
            },
            0,
        )
        .unwrap();
        away.apply(
            Action::BeginHand {
                actor: OWNER,
                computers: 0,
            },
            0,
        )
        .unwrap();
        away.leave(FIRST, 0).unwrap();
        assert_eq!(
            away.link_account(&"guest", "account", None, 0),
            Ok(LinkDecision::WaitForSettlement)
        );
        // A plain transfer mid-hand retires nothing, so it applies.
        let mut playing = table();
        playing
            .apply(
                Action::SelectGame {
                    actor: OWNER,
                    game: Game::Hearts,
                },
                0,
            )
            .unwrap();
        playing
            .apply(
                Action::BeginHand {
                    actor: OWNER,
                    computers: 0,
                },
                0,
            )
            .unwrap();
        assert!(matches!(
            playing.link_account(&"guest", "account", None, 0),
            Ok(LinkDecision::Apply { retire: None, .. })
        ));
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            rng_seed: proptest::test_runner::RngSeed::Fixed(66),
            ..ProptestConfig::with_cases(256)
        })]

        /// `NoDuplicateMembership` and `MembersAndChipsPreserved`: over
        /// random joins, transfers, resolutions and hand phases, no
        /// principal ever holds two live memberships, no ID is created by
        /// a link, and the guest never keeps a live membership after a
        /// committed transfer.
        #[test]
        fn random_link_walk_never_duplicates_or_creates(
            account_joins in any::<bool>(),
            steps in prop::collection::vec(0u8..5, 0..24),
        ) {
            let mut state = table();
            if account_joins {
                state.join("account", ACCOUNT_ID, 1).unwrap();
            }
            let ids: Vec<MemberId> = state.table().members().iter().copied().collect();
            for step in steps {
                let before_ids = state.table().members().len();
                match step {
                    0 => { let _ = state.link_account(&"guest", "account", None, 0); }
                    1 | 2 => {
                        let keep = if step == 1 { KeepMembership::Guest } else { KeepMembership::Account };
                        let _ = state.link_account(&"guest", "account", Some((FIRST, ACCOUNT_ID, keep)), 0);
                    }
                    3 => {
                        let _ = state.apply(Action::SelectGame { actor: OWNER, game: Game::Hearts }, 0);
                        let _ = state.apply(Action::BeginHand {
            actor: OWNER,
            computers: 0,
        }, 0);
                    }
                    _ => { let _ = state.apply(Action::EndHand { actor: OWNER }, 0); }
                }
                prop_assert!(state.table().members().len() <= before_ids, "a link never creates a member");
                prop_assert!(live_count(&state, "account") <= 1);
                prop_assert!(live_count(&state, "guest") <= 1);
                prop_assert!(live_count(&state, "account") + live_count(&state, "guest") <= 2);
                for member in state.table().members() {
                    prop_assert!(ids.contains(member), "only established IDs stay live");
                }
            }
        }
    }
}
