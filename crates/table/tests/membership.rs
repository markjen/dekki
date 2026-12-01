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
    state.apply(Action::BeginHand { actor: OWNER }, 0).unwrap();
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
    state.apply(Action::BeginHand { actor: OWNER }, 0).unwrap();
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
