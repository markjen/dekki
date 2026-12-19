//! Tests derived from `spec/ChipLedger.tla` and `spec/LedgerCore.tla`.
//!
//! * `reference` restates the model's ledger actions over fixed arrays for
//!   members 0..3, with i128 arithmetic so it cannot overflow.
//! * Transition tests cover each operation and its refusals.
//! * `random_walk` applies seeded operations to the ledger and the
//!   reference together and checks, after every step: the same stacks,
//!   escrow, issued total and phase; `ChipConservation`; no negative or
//!   over-maximum stack; `ReceiptCorrect` (one commit entry per request in
//!   the hand, and a retry replays it); the entries the operations returned
//!   — the caller's event log, since the head keeps no history (#294) —
//!   replay to the stacks with continuous sequence numbers; and a refused
//!   operation changes nothing.

use std::collections::BTreeMap;

use dekki_ledger::{
    AdjustKind, Entry, Ledger, LedgerError as E, Limits, Reason, RequestId,
    absent_turn_runout_absent_is_chosen, absent_turn_runout_is_chosen, action_is_admissible,
    add_credit_amount, aggressor_consistent, aggressors_are_consistent, all_in_call_is_admissible,
    all_in_call_is_chosen, all_in_is_admissible, all_in_is_call, all_in_is_offered,
    all_in_offer_absent_is_chosen, all_in_refusal_absent_is_chosen, all_in_refusal_is_chosen,
    all_in_runout_is_chosen, all_in_wager_is_chosen, apply_action_dispatch_is_chosen,
    apply_close_streets_call_is_chosen, apply_events_vector_creation_is_chosen,
    apply_next_cards_clone_is_chosen, apply_next_state_clone_is_chosen,
    apply_ok_transition_construction_is_chosen, apply_seat_index_lookup_is_chosen,
    apply_street_ready_computation_is_chosen, apply_trailing_unreachable_else_is_chosen,
    apply_turn_advance_assignment_is_chosen, apply_wager_current_bet_update_is_chosen,
    apply_wager_last_acted_bet_update_is_chosen, apply_wager_last_aggressor_update_is_chosen,
    apply_wager_last_full_raise_resize_absent_is_chosen,
    apply_wager_last_full_raise_resize_is_chosen, apply_wager_street_bet_update_is_chosen,
    automatic_action_is_available, automatic_action_is_unavailable,
    automatic_action_options_lookup_is_chosen, automatic_check_is_chosen, automatic_fold_is_chosen,
    bad_stacks_refusal_is_chosen, best_rank, betting_is_live, betting_resumes,
    betting_resumption_is_chosen, betting_turn_is_live, blind_payment, blind_raise_consistent,
    blind_seats_are_ready, blind_seats_are_selectable, blinds_are_valid, board_card_count,
    board_is_complete, board_refusal_absent_is_chosen, board_refusal_is_chosen, burn_card_count,
    button_deal_is_admissible, button_is_dealable, button_refusal_absent_is_chosen,
    button_refusal_is_chosen, call_is_offered, call_offer_absent_is_chosen, call_payment,
    call_refusal_absent_is_chosen, call_refusal_is_chosen, candidate_seat_return_absent_is_chosen,
    candidate_seat_return_is_chosen, capped_seat_count, capped_seat_value,
    card_is_visible_by_reveal_or_default, card_visible_default_visibility_check_is_chosen,
    card_visible_owner_seated_check_is_chosen, card_visible_reveal_consistency_check_is_chosen,
    card_visible_reveal_or_default_join_is_chosen, card_visible_showdown_hand_match_is_chosen,
    check_is_free, check_is_offered, check_offer_absent_is_chosen, check_refusal_absent_is_chosen,
    check_refusal_is_chosen, check_wager_additional_chips_is_chosen,
    check_wager_full_raise_classification_is_chosen, check_wager_success_return_is_chosen,
    chips_conserved, close_streets_board_deal_is_chosen, close_streets_board_dealt_event_is_chosen,
    close_streets_current_bet_reset_is_chosen, close_streets_last_acted_bet_reset_is_chosen,
    close_streets_last_aggressor_reset_is_chosen, close_streets_last_full_raise_reset_is_chosen,
    close_streets_resumption_return_is_chosen, close_streets_river_aggressor_reset_is_chosen,
    close_streets_runout_continuation_is_chosen, close_streets_street_advance_is_chosen,
    close_streets_street_bet_reset_is_chosen, close_streets_turn_seating_is_chosen,
    composition_standard_deck_is_chosen, config_invalid_blinds_refusal_is_chosen, config_is_valid,
    config_refusal_absent_is_chosen, config_refusal_is_chosen,
    configured_button_deal_is_admissible, configured_button_deal_refusal_absent_is_chosen,
    configured_button_deal_refusal_is_chosen, configured_deal_is_admissible,
    configured_deal_refusal_absent_is_chosen, configured_deal_refusal_is_chosen,
    conserved_total_after_chips, contender_drop_absent_is_chosen, contender_drop_is_chosen,
    contender_is_admissible, contender_is_rankable, contender_listing_absent_is_chosen,
    contributes_to_layer, contribution_after_excess_debit, contribution_after_excess_return,
    contribution_after_moving_to_pot, contribution_consistent, count_contributor, count_winner,
    current_bet_consistent, current_pots_decomposed_extraction_is_chosen,
    current_pots_decomposed_return_is_chosen, current_pots_decomposition_is_chosen,
    current_pots_empty_fallback_is_chosen, current_pots_winners_clear_is_chosen,
    current_pots_winners_clearing_is_chosen, current_pots_winners_clearing_iteration_is_chosen,
    dead_button_refusal_is_chosen, deal_button_draw_is_chosen, deal_equal_stacks_is_chosen,
    deal_invalid_starting_stack_refusal_is_chosen, deal_is_admissible,
    deal_with_button_handoff_is_chosen, deal_with_dealer_handoff_is_chosen,
    deal_with_stacks_button_draw_is_chosen, deal_with_stacks_handoff_is_chosen,
    deal_wrong_seat_count_refusal_absent_is_chosen, deal_wrong_seat_count_refusal_is_chosen,
    decompose_entry_bad_seat_refusal_is_chosen, decompose_entry_duplicate_refusal_is_chosen,
    decompose_entry_is_admissible, decompose_entry_refusal_absent_is_chosen,
    decompose_entry_refusal_is_chosen, default_card_is_visible, drawn_offset_or_first,
    eligible_contender_scan_absent_is_chosen, eligible_for_layer, eligible_seat_absent_is_chosen,
    eligible_seats_are_valid, empty_credit_absent_is_chosen, empty_credit_is_chosen,
    empty_decompose_absent_is_chosen, empty_decompose_is_chosen, empty_showdown_absent_is_chosen,
    empty_showdown_is_chosen, excess_contribution_update_is_chosen,
    excess_contributor_scan_is_chosen, excess_destructuring_is_chosen,
    excess_entry_assignment_is_chosen, excess_entry_binding_is_chosen,
    excess_entry_lookup_scan_is_chosen, excess_return_absent_is_chosen,
    excess_return_computation_is_chosen, excess_return_is_admissible, excess_return_is_chosen,
    excess_virtual_return_absent_is_chosen, excess_virtual_return_is_chosen, extend_layer_amount,
    final_run_flush_absent_is_chosen, final_run_flush_is_chosen, first_shower_search_is_chosen,
    fold_is_offered, fold_offer_absent_is_chosen, fold_refusal_absent_is_chosen,
    fold_refusal_is_chosen, fold_win_absent_is_chosen, fold_win_contribution_clear_is_chosen,
    fold_win_current_bet_clear_is_chosen, fold_win_event_record_is_chosen, fold_win_is_chosen,
    fold_win_outcome_record_is_chosen, fold_win_phase_complete_is_chosen,
    fold_win_pot_after_contribution, fold_win_street_bet_clear_is_chosen,
    fold_win_success_return_is_chosen, fold_win_turn_clear_is_chosen,
    hand_complete_refusal_is_chosen, hand_is_complete, hand_muck_is_chosen, hand_must_reveal,
    hand_reveal_is_chosen, has_contribution_level, has_eligible_contender, has_enough_players,
    has_ranked_contender, has_run_contributor, has_winner, heads_up_blind_seats_is_chosen,
    heads_up_first_actor_is_chosen, hole_card_count, hole_card_evaluation_absent_is_chosen,
    hole_card_evaluation_is_chosen, hole_hand_is_complete, hole_hand_refusal_absent_is_chosen,
    hole_hand_refusal_is_chosen, illegal_action_refusal_is_chosen,
    invalid_blinds_refusal_is_chosen, invalid_starting_stack_refusal_is_chosen,
    is_complete_phase_complete_check_is_chosen, is_fold_win, is_heads_up, is_new_level,
    is_refund_layer, is_seated, is_tied_best, issued_total_after_stack,
    last_acted_marker_consistent, last_kept_update_absent_is_chosen, last_kept_update_is_chosen,
    layer_amount, layer_is_refunded, layer_refund_absent_is_chosen,
    legal_actions_list_creation_is_chosen, legal_actions_options_lookup_is_chosen,
    legal_actions_return_is_chosen, legal_options_are_admissible, legal_options_are_blocked,
    listed_eligible_seat_return_absent_is_chosen, listed_eligible_seat_return_is_chosen,
    live_action_is_admissible, live_action_live_turn_scan_is_chosen,
    live_action_refusal_absent_is_chosen, live_action_refusal_is_chosen,
    live_legal_options_are_admissible, live_legal_options_live_turn_scan_is_chosen,
    live_legal_options_refusal_absent_is_chosen, live_legal_options_refusal_is_chosen,
    live_turn_action_is_consistent, live_turn_aggressors_are_consistent,
    live_turn_bet_is_consistent, live_turn_chips_are_consistent,
    live_turn_contributions_are_consistent, live_turn_is_admissible, live_turn_is_consistent,
    live_turn_markers_are_consistent, live_turn_unseated_are_consistent, max_wager_target,
    may_raise_after, may_raise_is_admissible, may_raise_reopening_scan_is_chosen,
    min_full_wager_target, move_to_pot_contribution_credit_is_chosen,
    move_to_pot_stack_debit_is_chosen, move_to_pot_street_bet_credit_is_chosen,
    move_to_pot_success_return_is_chosen, multiway_blind_seats_is_chosen,
    multiway_first_actor_is_chosen, next_clockwise_seat, next_last_full_raise,
    not_seated_refusal_is_chosen, not_your_turn_refusal_is_chosen, odd_chip_distance,
    offered_all_in_total, open_run_flush_absent_is_chosen, open_run_is_flushed,
    opening_current_bet, pot_holds_chips, ranked_seat_reveal_absent_is_chosen,
    ranked_seat_reveal_is_chosen, refund_credit_absent_is_chosen, refund_credit_is_chosen,
    refund_pot_bad_seat_refusal_is_chosen, refund_pot_is_admissible,
    refund_pot_refusal_absent_is_chosen, refund_pot_refusal_is_chosen,
    refund_pot_with_winners_refusal_is_chosen, river_aggressor_consistent,
    river_aggressor_record_absent_is_chosen, river_aggressor_record_is_chosen,
    river_aggressor_shows_first, river_aggressor_shows_first_absent_is_chosen,
    river_showdown_absent_is_chosen, river_showdown_is_chosen, same_contributor_membership,
    seat_can_act, seat_count_is_valid, seat_has_hole_cards, seat_holds_turn,
    seat_index_from_number, seat_is_after_button, seat_is_all_in, seat_is_candidate,
    seat_is_contender, seat_is_contributor, seat_is_duplicate, seat_is_eligible, seat_is_folded,
    seat_is_listed_contender, seat_is_listed_eligible, seat_is_mucked, seat_is_other,
    seat_is_ranked, seat_is_shown, seat_needs_action, seat_number_from_index, seat_number_is_valid,
    seat_owes_chips, segment_merges_into_run, segment_starts_new_run_absent_is_chosen,
    segment_starts_new_run_is_chosen, show_order_entry_absent_is_chosen, show_order_is_complete,
    show_order_scan_is_chosen, show_seat_drop_absent_is_chosen, show_seat_drop_is_chosen,
    showdown_awards_application_is_chosen, showdown_awards_credits_is_chosen,
    showdown_board_conversion_is_chosen, showdown_complete_contender_reveal_is_consistent,
    showdown_contender_reveal_is_consistent, showdown_contribution_clear_is_chosen,
    showdown_contributions_listing_is_chosen, showdown_current_bet_clear_is_chosen,
    showdown_evaluation_is_chosen, showdown_event_push_is_chosen,
    showdown_hole_hand_conversion_is_chosen, showdown_hole_hand_record_is_chosen,
    showdown_is_all_in, showdown_outcome_record_is_chosen, showdown_phase_complete_is_chosen,
    showdown_pot_decomposition_is_chosen, showdown_reveal_is_consistent,
    showdown_reveal_scan_is_chosen, showdown_seated_complete_contender_reveal_is_consistent,
    showdown_street_bet_clear_is_chosen, showdown_success_return_is_chosen,
    showdown_turn_clear_is_chosen, split_pot, stack_after_excess_return, stack_after_fold_win,
    stack_after_moving_to_pot, stack_after_showdown_award, stacks_match_seats,
    starting_stack_is_valid, street_bet_after_moving_to_pot, street_close_is_chosen,
    street_is_flop, street_is_preflop, street_is_river, street_ready_to_close,
    table_shape_is_valid, too_few_players_refusal_is_chosen, top_seat_update_absent_is_chosen,
    top_seat_update_is_chosen, turn_advance_is_chosen, turn_is_absent, uncalled_excess_amount,
    uncalled_scan_step, unseated_seat_is_empty, viewer_is_hand_owner, wager_additional_chips,
    wager_ceiling_absent_is_chosen, wager_ceiling_is_chosen, wager_is_admissible, wager_is_full,
    wager_is_offered, wager_may_be_offered, wager_min_target_listing_is_chosen,
    wager_offer_absent_is_chosen, wager_range, wager_range_absent_is_chosen, wager_range_is_chosen,
    wager_refusal_absent_is_chosen, wager_refusal_is_chosen, wager_target_is_legal,
    winner_absent_is_chosen, winner_bad_seat_refusal_is_chosen, winner_duplicate_absent_is_chosen,
    winner_duplicate_refusal_is_chosen, winner_ineligible_refusal_is_chosen, winner_is_admissible,
    winner_is_eligible, winner_refusal_absent_is_chosen, winner_refusal_is_chosen, winner_share,
    winnerless_pot_absent_is_chosen, winnerless_pot_is_refused, winnerless_pot_is_skipped,
    wrong_seat_count_refusal_is_chosen, zone_is_publicly_visible,
};
use proptest::prelude::*;

const N: usize = 3;
const SESSION: u32 = 77;
const LIMITS: Limits = Limits {
    table_maximum: 12,
    ceiling: 20,
};

mod reference {
    use super::{LIMITS, N};

    #[derive(Clone, Debug, Default)]
    pub struct Ref {
        pub stack: [i128; N],
        pub known: [bool; N],
        pub in_pot: [i128; N],
        pub issued: i128,
        pub playing: bool,
        /// (member, request) -> amount, for the current hand.
        pub receipts: Vec<(usize, u64, i128)>,
    }

    fn max() -> i128 {
        i128::from(LIMITS.table_maximum)
    }

    impl Ref {
        pub fn adjust(&mut self, m: usize, delta: i128, sign_ok: bool, has_note: bool) -> bool {
            let s = self.stack[m] + delta;
            let i = self.issued + delta;
            let ok = !self.playing
                && has_note
                && delta != 0
                && sign_ok
                && s >= 0
                && (delta < 0 || s <= max())
                && (0..=i128::from(LIMITS.ceiling)).contains(&i);
            if ok {
                self.stack[m] = s;
                self.issued = i;
                self.known[m] = true;
            }
            ok
        }

        pub fn begin(&mut self) -> bool {
            let ok = !self.playing;
            if ok {
                self.playing = true;
                self.receipts.clear();
            }
            ok
        }

        /// `Some(true)` applied, `Some(false)` replayed a receipt, `None` refused.
        pub fn commit(&mut self, m: usize, amount: i128, req: u64) -> Option<bool> {
            if !self.playing {
                return None;
            }
            if let Some(&(_, _, a)) = self
                .receipts
                .iter()
                .find(|(rm, rr, _)| *rm == m && *rr == req)
            {
                return (a == amount).then_some(false);
            }
            if amount == 0 || !self.known[m] || amount > self.stack[m] {
                return None;
            }
            self.stack[m] -= amount;
            self.in_pot[m] += amount;
            self.receipts.push((m, req, amount));
            Some(true)
        }

        pub fn refund(&mut self, m: usize, amount: i128) -> bool {
            let ok = self.playing && amount != 0 && amount <= self.in_pot[m];
            if ok {
                self.in_pot[m] -= amount;
                self.stack[m] += amount;
            }
            ok
        }

        pub fn settle(&mut self, awards: &[i128; N]) -> bool {
            let pot: i128 = self.in_pot.iter().sum();
            let ok = self.playing
                && awards.iter().sum::<i128>() == pot
                && (0..N).all(|m| awards[m] == 0 || self.known[m]);
            if ok {
                for m in 0..N {
                    self.stack[m] += awards[m];
                }
                self.in_pot = [0; N];
                self.playing = false;
            }
            ok
        }
    }
}

fn ledger() -> Ledger<u32, usize> {
    Ledger::new(SESSION, LIMITS).unwrap()
}

fn funded() -> Ledger<u32, usize> {
    let mut l = ledger();
    l.adjust(0, 0, AdjustKind::Grant, 10, "buy-in").unwrap();
    l.adjust(1, 1, AdjustKind::Grant, 10, "buy-in").unwrap();
    l
}

#[test]
fn grants_corrections_and_removals_between_hands() {
    let mut l = ledger();
    let e = l
        .adjust(1, 0, AdjustKind::Grant, 8, "starting stack")
        .unwrap();
    assert_eq!((e.seq, e.amount, e.balance, e.hand), (1, 8, 8, None));
    assert_eq!(e.member, 0, "the entry is about the target member");
    assert_eq!(e.actor, Some(1), "the entry records the acting leader");
    assert_eq!(e.reason, Reason::Grant("starting stack".into()));
    l.adjust(0, 0, AdjustKind::Correction, -3, "typo").unwrap();
    l.adjust(0, 0, AdjustKind::Removal, -5, "left").unwrap();
    assert_eq!((l.stack(0), l.issued()), (0, 0));
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Removal, -1, "x"),
        Err(E::InsufficientChips)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 0, "x"),
        Err(E::ZeroAmount)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "  "),
        Err(E::MissingReason)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, -1, "x"),
        Err(E::WrongSign)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Removal, 1, "x"),
        Err(E::WrongSign)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 13, "x"),
        Err(E::ExceedsTableMaximum)
    );
    l.adjust(0, 0, AdjustKind::Grant, 12, "x").unwrap();
    assert_eq!(
        l.adjust(1, 1, AdjustKind::Grant, 9, "x"),
        Err(E::ExceedsCeiling)
    );
    assert!(l.is_conserved());
}

#[test]
fn adjustments_wait_for_the_hand_to_end() {
    let mut l = funded();
    assert_eq!(l.begin_hand(), Ok(1));
    assert_eq!(l.begin_hand(), Err(E::HandInProgress));
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "x"),
        Err(E::HandInProgress)
    );
}

#[test]
fn commits_escrow_chips_and_retries_replay_the_receipt() {
    let mut l = funded();
    assert_eq!(l.commit(0, 2, RequestId(1)), Err(E::NoHandInProgress));
    l.begin_hand().unwrap();
    let first = l.commit(0, 2, RequestId(1)).unwrap();
    assert_eq!((first.amount, first.balance, first.hand), (-2, 8, Some(1)));
    let before = (l.stack(0), l.escrow(0), l.issued());
    assert_eq!(
        l.commit(0, 2, RequestId(1)),
        Ok(first),
        "a retry replays the receipt"
    );
    assert_eq!(
        (l.stack(0), l.escrow(0), l.issued()),
        before,
        "and changes nothing"
    );
    assert_eq!(l.commit(0, 3, RequestId(1)), Err(E::RequestReused));
    assert_eq!(l.commit(0, 9, RequestId(2)), Err(E::InsufficientChips));
    assert_eq!(l.commit(2, 1, RequestId(3)), Err(E::UnknownMember));
    assert_eq!(l.commit(0, 0, RequestId(4)), Err(E::ZeroAmount));
    assert_eq!((l.escrow(0), l.pot()), (2, Ok(2)));
    assert!(l.is_conserved());
}

#[test]
fn refunds_return_uncalled_excess() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 6, RequestId(1)).unwrap();
    let r = l.refund(0, 4).unwrap();
    assert_eq!((r.reason, r.amount, r.balance), (Reason::Refund, 4, 8));
    assert_eq!(l.refund(0, 3), Err(E::InsufficientChips));
    assert_eq!(l.refund(1, 1), Err(E::InsufficientChips));
    assert!(l.is_conserved());
}

#[test]
fn settlement_pays_exactly_the_pot_and_closes_the_hand() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 2, RequestId(1)).unwrap();
    l.commit(1, 2, RequestId(1)).unwrap();
    let short = BTreeMap::from([(0, 3)]);
    assert_eq!(
        l.settle(&short),
        Err(E::SettleMismatch { awards: 3, pot: 4 })
    );
    let stranger = BTreeMap::from([(0, 2), (2, 2)]);
    assert_eq!(l.settle(&stranger), Err(E::UnknownMember));
    let split = BTreeMap::from([(0, 4), (1, 0)]);
    let awards = l.settle(&split).unwrap();
    assert_eq!(awards.len(), 1, "zero awards write no entry");
    assert_eq!((awards[0].member, awards[0].balance), (0, 12));
    assert_eq!(
        (l.stack(0), l.stack(1), l.pot(), l.hand()),
        (12, 8, Ok(0), None)
    );
    assert_eq!(
        l.settle(&split),
        Err(E::NoHandInProgress),
        "no double settlement"
    );
    assert!(l.is_conserved());
}

/// #149: with a table maximum below the ceiling, a legal winner-takes-pot
/// award above the table maximum still settles; only host adjustments are capped.
#[test]
fn a_legal_pot_settles_even_above_the_table_maximum() {
    let limits = Limits {
        table_maximum: 100,
        ceiling: 200,
    };
    let mut l: Ledger<u32, usize> = Ledger::new(SESSION, limits).unwrap();
    l.adjust(0, 0, AdjustKind::Grant, 100, "buy-in").unwrap();
    l.adjust(1, 1, AdjustKind::Grant, 100, "buy-in").unwrap();
    l.begin_hand().unwrap();
    l.commit(0, 100, RequestId(1)).unwrap();
    l.commit(1, 100, RequestId(1)).unwrap();
    let paid = l.settle(&BTreeMap::from([(0, 200)])).unwrap();
    assert_eq!((paid[0].balance, l.stack(0), l.hand()), (200, 200, None));
    assert!(l.is_conserved());
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "more"),
        Err(E::ExceedsTableMaximum),
        "a host grant cannot push a stack further above the table maximum"
    );
    assert_eq!(
        l.adjust(1, 1, AdjustKind::Grant, 101, "top-up"),
        Err(E::ExceedsTableMaximum),
        "host adjustments stay capped"
    );
    let cut = l
        .adjust(0, 0, AdjustKind::Removal, -50, "settle a side bet")
        .unwrap();
    assert_eq!(
        cut.balance, 150,
        "a stack above the maximum can still be reduced"
    );
}

#[test]
fn a_wrong_award_total_reports_the_settle_guard_first() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 2, RequestId(1)).unwrap();
    // Paying an unknown member would also fail; the guard is checked first.
    let bad = BTreeMap::from([(2, 9)]);
    assert_eq!(l.settle(&bad), Err(E::SettleMismatch { awards: 9, pot: 2 }));
}

#[test]
fn every_entry_carries_the_session() {
    let mut l = ledger();
    let mut entries = Vec::new();
    entries.push(l.adjust(0, 0, AdjustKind::Grant, 10, "buy-in").unwrap());
    entries.push(l.adjust(1, 1, AdjustKind::Grant, 10, "buy-in").unwrap());
    l.begin_hand().unwrap();
    entries.push(l.commit(0, 1, RequestId(1)).unwrap());
    assert_eq!(l.session(), SESSION);
    assert!(entries.iter().all(|e| e.session == SESSION));
}

#[test]
fn a_new_hand_clears_the_receipts() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 1, RequestId(7)).unwrap();
    l.settle(&BTreeMap::from([(0, 1)])).unwrap();
    l.begin_hand().unwrap();
    let again = l.commit(0, 1, RequestId(7)).unwrap();
    assert_eq!(
        again.hand,
        Some(2),
        "the same ID in a new hand is a new request"
    );
}

/// #294: a member who cashed out to zero keeps their stack entry across
/// hand boundaries, so the head still distinguishes them from a member
/// who was never funded (#317 depends on this).
#[test]
fn zero_balance_stack_entries_survive_hand_boundaries() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 10, RequestId(1)).unwrap();
    l.settle(&BTreeMap::from([(1, 10)])).unwrap();
    assert_eq!(l.stack(0), 0);
    assert_eq!(
        l.stack_entry(0),
        Some(0),
        "a zero balance keeps its stack entry"
    );
    l.begin_hand().unwrap();
    assert_eq!(l.stack_entry(0), Some(0));
    l.settle(&BTreeMap::new()).unwrap();
    assert_eq!(l.stack_entry(0), Some(0));
    assert_eq!(l.stack_entry(2), None, "never funded, still no entry");
}

/// #294: the head holds no history, so its serialized size stays flat
/// across hands. Two members funded with 100 each; every hand both commit
/// 2, member 0 takes the 4-chip pot, then corrections restore both stacks
/// to 100 — so the ledger state at each checkpoint is identical except
/// for the `hands` and `next_seq` counters and the sequence numbers inside
/// the current hand's receipts, whose digit widths grow by a few bytes at
/// most. Baseline (pre-compaction, same script): 965 bytes after hand 1
/// growing linearly to 108,619 after hand 200 (~542 bytes/hand).
#[test]
fn head_size_stays_flat_across_hands() {
    let mut l: Ledger<u32, usize> = Ledger::new(SESSION, Limits::default()).unwrap();
    l.adjust(0, 0, AdjustKind::Grant, 100, "buy-in").unwrap();
    l.adjust(1, 1, AdjustKind::Grant, 100, "buy-in").unwrap();
    let mut seqs = vec![1, 2];
    let mut sizes = Vec::new();
    let mut played = 0u32;
    for checkpoint in [1u32, 10, 50, 100, 200] {
        for _ in played..checkpoint {
            l.begin_hand().unwrap();
            seqs.push(l.commit(0, 2, RequestId(1)).unwrap().seq);
            seqs.push(l.commit(1, 2, RequestId(2)).unwrap().seq);
            for award in l.settle(&BTreeMap::from([(0, 4)])).unwrap() {
                seqs.push(award.seq);
            }
            seqs.push(
                l.adjust(0, 0, AdjustKind::Correction, -2, "top-up")
                    .unwrap()
                    .seq,
            );
            seqs.push(
                l.adjust(1, 1, AdjustKind::Correction, 2, "top-up")
                    .unwrap()
                    .seq,
            );
        }
        played = checkpoint;
        assert_eq!((l.stack(0), l.stack(1)), (100, 100));
        assert!(l.is_conserved());
        sizes.push(serde_json::to_vec(&l).unwrap().len());
    }
    // Sequence numbers stay continuous with no stored history.
    assert_eq!(
        seqs,
        (1..=seqs.len() as u64).collect::<Vec<_>>(),
        "seq is continuous across compaction"
    );
    assert_eq!(seqs.len(), 2 + 5 * 200, "five entries per hand");
    // Flat: only counter digit widths move — hand 100 to 200 is one byte
    // (`next_seq` 502 to 1002); hand 1 to 200 is nine.
    assert!(
        sizes[4].saturating_sub(sizes[3]) <= 4,
        "head grew from {} to {} bytes between hands 100 and 200: {sizes:?}",
        sizes[3],
        sizes[4]
    );
    assert!(
        sizes[4].saturating_sub(sizes[0]) <= 16,
        "head grew from {} to {} bytes over 200 hands: {sizes:?}",
        sizes[0],
        sizes[4]
    );
}

#[test]
fn split_pot_pays_the_pot_exactly_with_odd_chips_first() {
    // The Verus contract (#79) pins `winners * base + odd == amount` and
    // `odd < winners`; these cases pin the same split at the API the
    // Hold'em module calls, including the refusal and the extremes.
    assert_eq!(split_pot(100, 0), None);
    assert_eq!(split_pot(0, 3), Some((0, 0)));
    assert_eq!(split_pot(99, 3), Some((33, 0)));
    assert_eq!(split_pot(100, 3), Some((33, 1)));
    assert_eq!(split_pot(7, 2), Some((3, 1)));
    assert_eq!(split_pot(u64::MAX, 1), Some((u64::MAX, 0)));
    assert_eq!(split_pot(u64::MAX, 2), Some((u64::MAX / 2, 1)));
}

#[test]
fn layer_amount_is_height_times_contributors_or_refused() {
    // The Verus contract (#79) pins the amount to
    // `(run_end - run_start) * contributors`, refusing exactly the
    // inverted-range and overflow cases; these cases pin the same
    // arithmetic at the API the Hold'em module calls.
    assert_eq!(layer_amount(0, 2, 3), Some(6));
    assert_eq!(layer_amount(2, 16, 2), Some(28));
    assert_eq!(layer_amount(16, 17, 1), Some(1));
    assert_eq!(layer_amount(5, 5, 4), Some(0));
    assert_eq!(layer_amount(0, 10, 0), Some(0));
    assert_eq!(layer_amount(17, 16, 2), None);
    assert_eq!(layer_amount(0, u64::MAX, 1), Some(u64::MAX));
    assert_eq!(layer_amount(0, u64::MAX, 2), None);
    assert_eq!(
        layer_amount(u64::MAX - 1, u64::MAX, u64::MAX),
        Some(u64::MAX)
    );
    assert_eq!(layer_amount(u64::MAX - 2, u64::MAX, u64::MAX), None);
}

#[test]
fn extend_layer_amount_merges_a_segment_or_refuses() {
    // The Verus contract (#79) pins the merged total to the amount
    // so far plus `(segment_end - segment_start) * contributors`,
    // refusing exactly the inverted-segment and overflow cases;
    // these cases pin the same run merging at the API the Hold'em
    // module calls, including the boundaries.
    // A run built segment by segment: 0-2 with three contributors,
    // then the same three over 2-5, merges to the closed-form total.
    assert_eq!(extend_layer_amount(0, 0, 2, 3), Some(6));
    assert_eq!(extend_layer_amount(6, 2, 5, 3), Some(15));
    assert_eq!(extend_layer_amount(15, 5, 5, 3), Some(15));
    assert_eq!(extend_layer_amount(15, 5, 9, 0), Some(15));
    // An inverted segment refuses however much the run already holds.
    assert_eq!(extend_layer_amount(0, 17, 16, 2), None);
    assert_eq!(extend_layer_amount(u64::MAX, 17, 16, 2), None);
    // The merged total may reach exactly u64::MAX but not pass it,
    // whether the segment alone or the addition overflows.
    assert_eq!(extend_layer_amount(0, 0, u64::MAX, 1), Some(u64::MAX));
    assert_eq!(extend_layer_amount(1, 0, u64::MAX, 1), None);
    assert_eq!(extend_layer_amount(u64::MAX, 0, 1, 1), None);
    assert_eq!(extend_layer_amount(0, 0, u64::MAX, 2), None);
    assert_eq!(
        extend_layer_amount(u64::MAX - 1, u64::MAX - 1, u64::MAX, 1),
        Some(u64::MAX)
    );
}

#[test]
fn layer_selection_matches_contributors_contenders_and_refund() {
    // The Verus contracts (#79) pin selection to the model's
    // `Contributors` / `Contenders` / `Refund` cases
    // (`spec/HoldemPots.tla`); these cases pin the same selection at
    // the API the Hold'em module calls, including the boundaries.
    // Contributors: positive level, contribution at least the level.
    assert!(contributes_to_layer(10, 1));
    assert!(contributes_to_layer(10, 10));
    assert!(!contributes_to_layer(10, 11));
    assert!(!contributes_to_layer(0, 1));
    assert!(!contributes_to_layer(u64::MAX, 0));
    assert!(contributes_to_layer(u64::MAX, u64::MAX));
    // Eligible: a contributor that has not folded.
    assert!(eligible_for_layer(10, 10, false));
    assert!(!eligible_for_layer(10, 10, true));
    assert!(!eligible_for_layer(9, 10, false));
    assert!(!eligible_for_layer(10, 0, false));
    // Refund: exactly the single-contributor layer.
    assert!(is_refund_layer(1));
    assert!(!is_refund_layer(0));
    assert!(!is_refund_layer(2));
    assert!(!is_refund_layer(u64::MAX));
}

#[test]
fn same_contributor_membership_matches_contributor_set_equality() {
    // The Verus contract (#79) pins membership equality to
    // contributing to both levels or neither — the per-seat half of
    // the model's `Contributors(h) = Contributors(l)`
    // (`spec/HoldemPots.tla`, `Width`); these cases pin the same
    // predicate at the API the Hold'em module calls, including the
    // boundaries.
    // Contributes to both levels, including exactly at the higher.
    assert!(same_contributor_membership(10, 4, 10));
    assert!(same_contributor_membership(10, 10, 4));
    assert!(same_contributor_membership(u64::MAX, 1, u64::MAX));
    // Contributes to neither: below both levels, or no contribution.
    assert!(same_contributor_membership(3, 4, 10));
    assert!(same_contributor_membership(0, 1, 2));
    // Membership changes exactly when the contribution reaches one
    // level but not the other — the seat drops out of the higher
    // layer, so the contributor sets differ and segments do not
    // merge.
    assert!(!same_contributor_membership(4, 4, 10));
    assert!(!same_contributor_membership(9, 4, 10));
    assert!(!same_contributor_membership(10, 10, 11));
    // Level zero is not a layer: nobody contributes to it, so it
    // matches only a level the seat also misses.
    assert!(same_contributor_membership(0, 0, 1));
    assert!(same_contributor_membership(10, 0, 11));
    assert!(!same_contributor_membership(10, 0, 10));
    assert!(same_contributor_membership(u64::MAX, 0, 0));
    // The same level always has the same membership.
    assert!(same_contributor_membership(7, 7, 7));
    assert!(same_contributor_membership(0, 0, 0));
}

#[test]
fn winner_tie_selection_and_odd_chip_order_match_the_model() {
    // The Verus contracts (#79) pin winner tie-selection to equal
    // packed ranks with a missing rank below every present one, and
    // odd-chip order to the model's `Distance`
    // (`spec/HoldemPots.tla`); these cases pin the same selection and
    // order at the API the Hold'em module calls, including the
    // boundaries and refusals.
    // Tied best: equal packed ranks tie, anything else does not.
    assert!(is_tied_best(Some(5), Some(5)));
    assert!(!is_tied_best(Some(4), Some(5)));
    assert!(!is_tied_best(Some(6), Some(5)));
    assert!(is_tied_best(Some(u64::MAX), Some(u64::MAX)));
    // A missing rank ranks below every present rank, even rank zero,
    // and ties only when no contender has a rank.
    assert!(!is_tied_best(None, Some(0)));
    assert!(!is_tied_best(Some(0), None));
    assert!(is_tied_best(None, None));
    // Odd-chip order: seat left of the button first, button last,
    // wrapping past the last seat.
    assert_eq!(odd_chip_distance(2, 1, 3), Some(0));
    assert_eq!(odd_chip_distance(3, 1, 3), Some(1));
    assert_eq!(odd_chip_distance(1, 1, 3), Some(2));
    assert_eq!(odd_chip_distance(1, 3, 3), Some(0));
    assert_eq!(odd_chip_distance(2, 3, 3), Some(1));
    assert_eq!(odd_chip_distance(3, 3, 3), Some(2));
    assert_eq!(odd_chip_distance(1, 1, 1), Some(0));
    assert_eq!(odd_chip_distance(10, 9, 10), Some(0));
    assert_eq!(odd_chip_distance(9, 9, 10), Some(9));
    // Seats outside the hand are refused, not wrapped.
    assert_eq!(odd_chip_distance(0, 1, 3), None);
    assert_eq!(odd_chip_distance(4, 1, 3), None);
    assert_eq!(odd_chip_distance(1, 0, 3), None);
    assert_eq!(odd_chip_distance(1, 4, 3), None);
    assert_eq!(odd_chip_distance(1, 1, 0), None);
    // The extremes do not overflow: the button is last however large
    // the hand, and the seat left of it is first.
    assert_eq!(
        odd_chip_distance(u64::MAX, u64::MAX, u64::MAX),
        Some(u64::MAX - 1)
    );
    assert_eq!(odd_chip_distance(1, u64::MAX, u64::MAX), Some(0));
    assert_eq!(odd_chip_distance(u64::MAX, 1, u64::MAX), Some(u64::MAX - 2));
}

#[test]
fn is_new_level_compresses_to_distinct_positive_levels() {
    // The Verus contract (#79) pins the keep decision to exactly a
    // positive level strictly above the last kept one (the model's
    // `Levels`, `spec/HoldemPots.tla`); these cases pin the same
    // predicate at the API the Hold'em module calls, including the
    // boundaries.
    // The first positive level is always kept, however small or
    // large; zero is not a layer and never is.
    assert!(is_new_level(1, None));
    assert!(is_new_level(u64::MAX, None));
    assert!(!is_new_level(0, None));
    // A level strictly above the last kept one is new; a duplicate
    // of it, or anything at or below it, drops out.
    assert!(is_new_level(10, Some(4)));
    assert!(is_new_level(5, Some(4)));
    assert!(!is_new_level(4, Some(4)));
    assert!(!is_new_level(3, Some(4)));
    assert!(!is_new_level(0, Some(4)));
    // The extremes: nothing is above the maximum level, and the
    // maximum is new above anything below it.
    assert!(is_new_level(u64::MAX, Some(u64::MAX - 1)));
    assert!(!is_new_level(u64::MAX, Some(u64::MAX)));
    assert!(!is_new_level(1, Some(u64::MAX)));
    // Scanning sorted amounts with the predicate keeps exactly the
    // distinct positive levels, strictly ascending.
    let mut last_kept = None;
    let kept: Vec<u64> = [0, 0, 4, 4, 10, 10, 10]
        .into_iter()
        .filter(|&level| {
            let keep = is_new_level(level, last_kept);
            if keep {
                last_kept = Some(level);
            }
            keep
        })
        .collect();
    assert_eq!(kept, vec![4, 10]);
}

#[test]
fn winner_share_pays_the_odd_chips_first_or_refuses() {
    // The Verus contract (#79) pins each tied winner's share to
    // `base + 1` for the first `odd` positions in odd-chip order
    // and `base` for the rest (the model's `TiedShare`,
    // `spec/HoldemPots.tla`), refusing exactly an overflowing
    // extra chip; these cases pin the same share at the API the
    // Hold'em module calls, including the boundaries.
    // 10 chips among 3 winners: base 3, one odd chip.
    assert_eq!(winner_share(3, 1, 0), Some(4));
    assert_eq!(winner_share(3, 1, 1), Some(3));
    assert_eq!(winner_share(3, 1, 2), Some(3));
    // No odd chips: every winner gets exactly the base, however
    // far down the order.
    assert_eq!(winner_share(5, 0, 0), Some(5));
    assert_eq!(winner_share(5, 0, u64::MAX), Some(5));
    // The boundary is strict: index == odd is the first winner
    // without an extra chip.
    assert_eq!(winner_share(0, 2, 1), Some(1));
    assert_eq!(winner_share(0, 2, 2), Some(0));
    // The extra chip may reach exactly u64::MAX but not pass it;
    // past the odd positions the maximum base pays out as-is.
    assert_eq!(winner_share(u64::MAX - 1, 1, 0), Some(u64::MAX));
    assert_eq!(winner_share(u64::MAX, 1, 0), None);
    assert_eq!(winner_share(u64::MAX, 1, 1), Some(u64::MAX));
    assert_eq!(winner_share(u64::MAX, u64::MAX, u64::MAX - 1), None);
    assert_eq!(winner_share(u64::MAX, u64::MAX, u64::MAX), Some(u64::MAX));
}

#[derive(Clone, Debug)]
enum Step {
    Adjust(usize, AdjustKind, i64, bool),
    Begin,
    Commit(usize, u64, u64),
    Refund(usize, u64),
    /// Weights; `exact` splits the pot by weight so the guard passes.
    Settle([u64; N], bool),
}

fn kind() -> impl Strategy<Value = AdjustKind> {
    prop_oneof![
        Just(AdjustKind::Grant),
        Just(AdjustKind::Correction),
        Just(AdjustKind::Removal)
    ]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (0..N, kind(), -8i64..9, prop::bool::weighted(0.9)).prop_map(|(m, k, a, n)| Step::Adjust(m, k, a, n)),
        2 => Just(Step::Begin),
        4 => (0..N, 0u64..6, 0u64..4).prop_map(|(m, a, r)| Step::Commit(m, a, r)),
        1 => (0..N, 0u64..4).prop_map(|(m, a)| Step::Refund(m, a)),
        2 => (prop::array::uniform3(0u64..4), prop::bool::weighted(0.8)).prop_map(|(w, e)| Step::Settle(w, e)),
    ]
}

fn awards_for(weights: [u64; N], pot: u64, exact: bool) -> [u64; N] {
    if !exact {
        return weights;
    }
    let total: u64 = weights.iter().sum();
    if total == 0 {
        return [pot, 0, 0];
    }
    let mut out = weights.map(|w| pot * w / total);
    let paid: u64 = out.iter().sum();
    let first = weights.iter().position(|w| *w > 0).unwrap();
    out[first] += pot - paid;
    out
}

fn same(l: &Ledger<u32, usize>, r: &reference::Ref) -> bool {
    (0..N).all(|m| i128::from(l.stack(m)) == r.stack[m] && i128::from(l.escrow(m)) == r.in_pot[m])
        && i128::from(l.issued()) == r.issued
        && l.hand().is_some() == r.playing
}

/// The entries replay to the current stacks, and each balance follows from the last.
fn replays(entries: &[Entry<u32, usize>], l: &Ledger<u32, usize>) -> bool {
    let mut stacks = [0i128; N];
    for (i, e) in entries.iter().enumerate() {
        stacks[e.member] += i128::from(e.amount);
        if e.seq != i as u64 + 1
            || e.session != SESSION
            || stacks[e.member] != i128::from(e.balance)
        {
            return false;
        }
    }
    (0..N).all(|m| stacks[m] == i128::from(l.stack(m)))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_walk(steps in prop::collection::vec(step(), 0..80)) {
        let mut l = ledger();
        let mut r = reference::Ref::default();
        // The caller's event log: every entry the operations returned, in
        // order. The head keeps no history (#294), so the walk mirrors
        // the log itself and replays it against the ledger.
        let mut log: Vec<Entry<u32, usize>> = Vec::new();
        for (i, s) in steps.into_iter().enumerate() {
            let before = l.clone();
            let applied = match s {
                Step::Adjust(m, k, a, note) => {
                    let sign_ok = !(k == AdjustKind::Grant && a < 0) && !(k == AdjustKind::Removal && a > 0);
                    let got = l.adjust(m, m, k, a, if note { "note" } else { "" });
                    let want = r.adjust(m, i128::from(a), sign_ok, note);
                    prop_assert_eq!(got.is_ok(), want, "step {} {:?}: {:?}", i, s, got);
                    if let Ok(entry) = got {
                        log.push(entry);
                    }
                    want
                }
                Step::Begin => {
                    let got = l.begin_hand();
                    prop_assert_eq!(got.is_ok(), r.begin(), "step {} begin: {:?}", i, got);
                    got.is_ok()
                }
                Step::Commit(m, a, req) => {
                    let got = l.commit(m, a, RequestId(req));
                    let want = r.commit(m, i128::from(a), req);
                    prop_assert_eq!(got.is_ok(), want.is_some(), "step {} {:?}: {:?}", i, s, got);
                    if want == Some(false) {
                        prop_assert_eq!(&l, &before, "a retry changes nothing");
                        // The retry rebuilds the original entry from its
                        // receipt: it must match the logged commit for this
                        // hand — the same request ID in an earlier hand is
                        // a different request (receipts clear per hand).
                        let replayed = got.unwrap();
                        let logged = log.iter().find(|e| {
                            e.hand == l.hand()
                                && e.member == m
                                && matches!(e.reason, Reason::Commit(r) if r == RequestId(req))
                        });
                        prop_assert_eq!(Some(&replayed), logged, "a retry replays the logged entry");
                    } else if let Ok(entry) = got {
                        log.push(entry);
                    }
                    want == Some(true)
                }
                Step::Refund(m, a) => {
                    let got = l.refund(m, a);
                    prop_assert_eq!(got.is_ok(), r.refund(m, i128::from(a)), "step {} {:?}: {:?}", i, s, got);
                    let applied = got.is_ok();
                    if let Ok(entry) = got {
                        log.push(entry);
                    }
                    applied
                }
                Step::Settle(w, exact) => {
                    let pot = l.pot().unwrap();
                    let awards = awards_for(w, pot, exact);
                    let map: BTreeMap<usize, u64> = (0..N).filter(|m| awards[*m] > 0).map(|m| (m, awards[m])).collect();
                    let got = l.settle(&map);
                    prop_assert_eq!(got.is_ok(), r.settle(&awards.map(i128::from)), "step {} {:?} awards {:?}: {:?}", i, s, awards, got);
                    let applied = got.is_ok();
                    if let Ok(entries) = got {
                        log.extend(entries);
                    }
                    applied
                }
            };
            if !applied && !matches!(s, Step::Commit(..)) {
                prop_assert_eq!(&l, &before, "step {}: a refusal changed the ledger", i);
            }
            prop_assert!(same(&l, &r), "step {}: ledger and reference diverged", i);
            prop_assert!(l.is_conserved(), "ChipConservation after step {}", i);
            prop_assert!(l.members().all(|m| l.stack(m) <= LIMITS.ceiling), "every stack within the ceiling");
            prop_assert!(l.issued() <= LIMITS.ceiling, "ceiling");
            prop_assert!(replays(&log, &l), "the logged entries replay to the stacks");
            // ReceiptCorrect: each request in this hand has exactly one commit entry, by its member.
            if let Some(hand) = l.hand() {
                let commits: Vec<(usize, RequestId)> = log.iter()
                    .filter(|e| e.hand == Some(hand))
                    .filter_map(|e| match e.reason { Reason::Commit(req) => Some((e.member, req)), _ => None })
                    .collect();
                let mut unique = commits.clone();
                unique.sort();
                unique.dedup();
                prop_assert_eq!(unique.len(), commits.len(), "one commit entry per request");
            }
        }
    }
}

#[test]
fn add_credit_amount_accumulates_exactly_or_refuses() {
    // The Verus contract (#79) pins the new credit total to exactly
    // the sum of the total so far and the added share or refund,
    // refusing only an overflowing sum (the accumulation half of
    // the model's `Conservation`, `spec/HoldemPots.tla`); these
    // cases pin the same step at the API the Hold'em module calls,
    // including the boundaries.
    assert_eq!(add_credit_amount(0, 0), Some(0));
    assert_eq!(add_credit_amount(0, 42), Some(42));
    assert_eq!(add_credit_amount(30, 12), Some(42));
    assert_eq!(add_credit_amount(42, 0), Some(42));
    // Accumulating shares one pot at a time preserves their sum.
    let total = [30, 12, 7, 0, 1].into_iter().try_fold(0, add_credit_amount);
    assert_eq!(total, Some(50));
    // The maximum total is reachable exactly, and one chip past it
    // refuses instead of wrapping.
    assert_eq!(add_credit_amount(u64::MAX - 1, 1), Some(u64::MAX));
    assert_eq!(add_credit_amount(0, u64::MAX), Some(u64::MAX));
    assert_eq!(add_credit_amount(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(add_credit_amount(u64::MAX, 1), None);
    assert_eq!(add_credit_amount(u64::MAX - 1, 2), None);
    assert_eq!(add_credit_amount(u64::MAX, u64::MAX), None);
}

#[test]
fn best_rank_folds_to_the_maximum_or_stays_missing() {
    // The Verus contract (#79) pins each fold step to one of the two
    // ranks, at least each present rank, missing exactly when both
    // are missing (the maximum half of the model's `Winners`,
    // `spec/HoldemPots.tla`); these cases pin the same step at the
    // API the Hold'em module calls, including the boundaries.
    assert_eq!(best_rank(None, None), None);
    assert_eq!(best_rank(None, Some(0)), Some(0));
    assert_eq!(best_rank(Some(0), None), Some(0));
    assert_eq!(best_rank(Some(3), Some(7)), Some(7));
    assert_eq!(best_rank(Some(7), Some(3)), Some(7));
    assert_eq!(best_rank(Some(7), Some(7)), Some(7));
    assert_eq!(best_rank(Some(u64::MAX), Some(0)), Some(u64::MAX));
    assert_eq!(best_rank(None, Some(u64::MAX)), Some(u64::MAX));
    // Folding every contender ends at the true maximum, wherever it
    // sits, and unranked contenders never lower it.
    let folded = [Some(3), None, Some(9), Some(4), None]
        .into_iter()
        .fold(None, best_rank);
    assert_eq!(folded, Some(9));
    let unranked = [None, None].into_iter().fold(None, best_rank);
    assert_eq!(unranked, None);
}

#[test]
fn count_contributor_counts_units_or_refuses() {
    // The Verus contract (#79) pins each fold step to the count so
    // far plus one exactly for a contributor to the level (the
    // model's `Units`, `spec/HoldemPots.tla`), refusing only the
    // overflowing increment; these cases pin the same step at the
    // API the Hold'em module calls, including the boundaries.
    assert_eq!(count_contributor(0, 0, 1), Some(0));
    assert_eq!(count_contributor(0, 1, 1), Some(1));
    assert_eq!(count_contributor(2, 10, 10), Some(3));
    assert_eq!(count_contributor(2, 9, 10), Some(2));
    // Level zero is not a layer: nobody counts toward it.
    assert_eq!(count_contributor(2, u64::MAX, 0), Some(2));
    assert_eq!(count_contributor(u64::MAX, 0, 1), Some(u64::MAX));
    assert_eq!(count_contributor(u64::MAX, 1, 1), None);
    // Folding every seat ends at Units(level): contributors at or
    // above the level, wherever they sit.
    let units = [10u64, 4, 10, 0, 7]
        .into_iter()
        .try_fold(0u64, |count, amount| count_contributor(count, amount, 10));
    assert_eq!(units, Some(2));
    let units = [10u64, 4, 10, 0, 7]
        .into_iter()
        .try_fold(0u64, |count, amount| count_contributor(count, amount, 4));
    assert_eq!(units, Some(4));
}

#[test]
fn count_winner_counts_tied_winners_or_refuses() {
    // The Verus contract (#79) pins each fold step to exactly the
    // count so far plus one (the divisor in the model's
    // `TiedShare`, `spec/HoldemPots.tla`), refusing only the
    // overflowing increment; these cases pin the same step at the
    // API the Hold'em module calls, including the boundaries.
    assert_eq!(count_winner(0), Some(1));
    assert_eq!(count_winner(1), Some(2));
    assert_eq!(count_winner(9), Some(10));
    assert_eq!(count_winner(u64::MAX - 1), Some(u64::MAX));
    assert_eq!(count_winner(u64::MAX), None);
    // Folding every tied winner ends at Cardinality(Winners(l)):
    // one per winner, and no winners fold to the zero divisor
    // `split_pot` refuses.
    let winners = [(), (), ()]
        .into_iter()
        .try_fold(0u64, |count, ()| count_winner(count));
    assert_eq!(winners, Some(3));
    let none = std::iter::empty::<()>().try_fold(0u64, |count, ()| count_winner(count));
    assert_eq!(none, Some(0));
    assert_eq!(split_pot(10, none.expect("empty fold")), None);
}

#[test]
fn is_seated_is_exactly_the_seat_range() {
    // The Verus contract (#79) pins membership to exactly
    // `1..=seat_count` (the model's `Seats`, `spec/HoldemPots.tla`:
    // `button \in Seats`, `folded \subseteq Seats`); these cases
    // pin the same decision at the API the Hold'em module calls,
    // including the boundaries.
    assert!(!is_seated(0, 9));
    assert!(is_seated(1, 9));
    assert!(is_seated(9, 9));
    assert!(!is_seated(10, 9));
    // A zero seat count seats nobody, not even seat 1 or seat 0.
    assert!(!is_seated(1, 0));
    assert!(!is_seated(0, 0));
    // Heads-up and the widest table the module deals.
    assert!(is_seated(1, 1));
    assert!(is_seated(10, 10));
    assert!(!is_seated(11, 10));
    assert!(is_seated(u64::MAX, u64::MAX));
    assert!(!is_seated(u64::MAX, 10));
}

#[test]
fn next_clockwise_seat_advances_and_wraps() {
    // The Verus contract (#79) pins the successor to the model's
    // `NextCW(p, n) == (p % n) + 1` (`spec/HoldemBetting.tla`); these
    // cases pin the same decision at the API the Hold'em module
    // calls, including the boundaries.
    assert_eq!(next_clockwise_seat(1, 9), 2);
    assert_eq!(next_clockwise_seat(8, 9), 9);
    // The last seat wraps to seat 1, heads-up included.
    assert_eq!(next_clockwise_seat(9, 9), 1);
    assert_eq!(next_clockwise_seat(1, 2), 2);
    assert_eq!(next_clockwise_seat(2, 2), 1);
    assert_eq!(next_clockwise_seat(10, 10), 1);
    // Degenerate input keeps the helpers' existing wrap: a seat at
    // or past the count (or any seat with no table) wraps to seat 1,
    // and seat 0 advances to seat 1.
    assert_eq!(next_clockwise_seat(11, 10), 1);
    assert_eq!(next_clockwise_seat(0, 9), 1);
    assert_eq!(next_clockwise_seat(1, 0), 1);
    assert_eq!(next_clockwise_seat(0, 0), 1);
    assert_eq!(next_clockwise_seat(u64::MAX, u64::MAX), 1);
    assert_eq!(next_clockwise_seat(u64::MAX - 1, u64::MAX), u64::MAX);
    // Every seated seat's successor stays seated, at every table
    // size the module deals.
    for seat_count in 2..=10u64 {
        for seat in 1..=seat_count {
            let next = next_clockwise_seat(seat, seat_count);
            assert!(is_seated(next, seat_count), "{seat} of {seat_count}");
            assert_eq!(next, seat % seat_count + 1);
        }
    }
}

#[test]
fn call_payment_pays_the_lesser_of_stack_and_owed() {
    // The Verus contract (#79) pins the payment to the model's
    // `paid == Min(stack[p], owed)` in `Call(p)`
    // (`spec/HoldemBetting.tla`); these cases pin the same decision
    // at the API the Hold'em module calls, including the boundaries.
    // A covering stack pays exactly what is owed.
    assert_eq!(call_payment(100, 2, 0), Some(2));
    assert_eq!(call_payment(100, 8, 6), Some(2));
    // A stack exactly covering what is owed pays it all.
    assert_eq!(call_payment(2, 2, 0), Some(2));
    assert_eq!(call_payment(2, 8, 6), Some(2));
    // A short stack pays its whole stack: an all-in call for less.
    assert_eq!(call_payment(1, 2, 0), Some(1));
    assert_eq!(call_payment(1, 8, 6), Some(1));
    assert_eq!(call_payment(0, 2, 0), Some(0));
    // Nothing owed — matched, over-matched, or no bet — is no call.
    assert_eq!(call_payment(100, 2, 2), None);
    assert_eq!(call_payment(100, 2, 8), None);
    assert_eq!(call_payment(100, 0, 0), None);
    assert_eq!(call_payment(0, 0, 0), None);
    // The extremes do not wrap: owing the whole `u64` range pays
    // the stack, and a maximal stack pays exactly what is owed.
    assert_eq!(call_payment(7, u64::MAX, 0), Some(7));
    assert_eq!(call_payment(u64::MAX, u64::MAX, 0), Some(u64::MAX));
    assert_eq!(call_payment(u64::MAX, u64::MAX, 1), Some(u64::MAX - 1));
    assert_eq!(call_payment(u64::MAX, 1, u64::MAX), None);
    // Every payment is bounded by both the stack and what is owed,
    // and equals one of them.
    for stack in [0u64, 1, 2, 5, 100] {
        for current_bet in [0u64, 1, 2, 8, 100] {
            for street_bet in [0u64, 1, 2, 8, 100] {
                match call_payment(stack, current_bet, street_bet) {
                    None => assert!(street_bet >= current_bet),
                    Some(paid) => {
                        let owed = current_bet - street_bet;
                        assert_eq!(paid, stack.min(owed), "{stack} {current_bet} {street_bet}");
                    }
                }
            }
        }
    }
}

#[test]
fn min_full_wager_target_is_current_bet_plus_last_full_raise() {
    // The Verus contract (#79) pins the target to the model's
    // `minFullTarget == currentBet + lastFullRaise` in
    // `WagerTo(p, target)` (`spec/HoldemBetting.tla`), saturating
    // instead of wrapping; these cases pin the same decision at
    // the API the Hold'em module calls, including the boundaries.
    // Opening bet: no current bet, the big blind is the minimum.
    assert_eq!(min_full_wager_target(0, 2), 2);
    // A raise must add at least the last full raise size.
    assert_eq!(min_full_wager_target(2, 2), 4);
    assert_eq!(min_full_wager_target(8, 6), 14);
    assert_eq!(min_full_wager_target(100, 1), 101);
    // A zero last full raise (never in engine states, where it is
    // at least the big blind) leaves the target at the current bet.
    assert_eq!(min_full_wager_target(8, 0), 8);
    assert_eq!(min_full_wager_target(0, 0), 0);
    // The extremes saturate instead of wrapping below the current
    // bet, so overflow cannot make a short wager a full raise.
    assert_eq!(min_full_wager_target(u64::MAX, 1), u64::MAX);
    assert_eq!(min_full_wager_target(u64::MAX, u64::MAX), u64::MAX);
    assert_eq!(min_full_wager_target(u64::MAX - 1, 1), u64::MAX);
    assert_eq!(min_full_wager_target(u64::MAX - 1, 2), u64::MAX);
    // Every target is the exact sum when it fits and never below
    // the current bet.
    for current_bet in [0u64, 1, 2, 8, 100, u64::MAX - 1, u64::MAX] {
        for last_full_raise in [0u64, 1, 2, 6, 100, u64::MAX] {
            let target = min_full_wager_target(current_bet, last_full_raise);
            assert!(target >= current_bet, "{current_bet} {last_full_raise}");
            assert_eq!(
                target,
                current_bet.saturating_add(last_full_raise),
                "{current_bet} {last_full_raise}"
            );
            if let Some(exact) = current_bet.checked_add(last_full_raise) {
                assert_eq!(target - current_bet, last_full_raise);
                assert_eq!(target, exact);
            }
        }
    }
}

#[test]
fn may_raise_after_is_the_models_may_raise() {
    // The Verus contract (#79) pins reopening to the model's
    // `MayRaise(p, lab, cur, lfr) == lab[p] = -1 \/ (cur - lab[p])
    // >= lfr` (`spec/HoldemBetting.tla`); these cases pin the same
    // decision at the API the Hold'em module calls, including the
    // boundaries.
    // Not yet acted this street: may always bet or raise.
    assert!(may_raise_after(None, 0, 2));
    assert!(may_raise_after(None, 8, 6));
    assert!(may_raise_after(None, u64::MAX, u64::MAX));
    // Acted, and the bet has not moved: no reopening.
    assert!(!may_raise_after(Some(8), 8, 6));
    assert!(!may_raise_after(Some(0), 0, 2));
    // A short all-in raise (rise below the last full raise) does
    // not reopen raising for a seat that already acted.
    assert!(!may_raise_after(Some(8), 11, 6));
    assert!(!may_raise_after(Some(8), 13, 6));
    // A rise of exactly the last full raise reopens, as does more.
    assert!(may_raise_after(Some(8), 14, 6));
    assert!(may_raise_after(Some(8), 100, 6));
    assert!(may_raise_after(Some(0), 2, 2));
    // A marker above the current bet counts as no rise instead of
    // underflowing into a reopening.
    assert!(!may_raise_after(Some(100), 8, 6));
    assert!(!may_raise_after(Some(u64::MAX), 0, 1));
    // A zero last full raise (never in engine states, where it is
    // at least the big blind) reopens on any rise, including none.
    assert!(may_raise_after(Some(8), 8, 0));
    assert!(may_raise_after(Some(8), 9, 0));
    // Every decision is exactly not-acted or a rise of at least
    // the last full raise, saturating at zero.
    for last in [
        None,
        Some(0u64),
        Some(2),
        Some(8),
        Some(100),
        Some(u64::MAX),
    ] {
        for current_bet in [0u64, 1, 2, 8, 14, 100, u64::MAX] {
            for last_full_raise in [0u64, 1, 2, 6, 100, u64::MAX] {
                let expected = match last {
                    None => true,
                    Some(last) => current_bet.saturating_sub(last) >= last_full_raise,
                };
                assert_eq!(
                    may_raise_after(last, current_bet, last_full_raise),
                    expected,
                    "{last:?} {current_bet} {last_full_raise}"
                );
            }
        }
    }
}

#[test]
fn uncalled_excess_amount_is_the_models_uncalled_info() {
    // The Verus contract (#79) pins the return to the model's
    // `UncalledInfo` (`spec/HoldemBetting.tla`): `hasExcess`
    // exactly when the top seat is unique and `top > 0`, with
    // `excess == top - second`; these cases pin the same decision
    // at the API the Hold'em module calls, including boundaries.
    // A unique top bet returns its excess over the second-highest.
    assert_eq!(uncalled_excess_amount(10, 6, false), Some(4));
    assert_eq!(uncalled_excess_amount(2, 0, false), Some(2));
    assert_eq!(uncalled_excess_amount(1, 0, false), Some(1));
    assert_eq!(uncalled_excess_amount(u64::MAX, 0, false), Some(u64::MAX));
    assert_eq!(
        uncalled_excess_amount(u64::MAX, u64::MAX - 1, false),
        Some(1)
    );
    // A tied top was called: nothing returns, however high.
    assert_eq!(uncalled_excess_amount(10, 6, true), None);
    assert_eq!(uncalled_excess_amount(10, 10, true), None);
    assert_eq!(uncalled_excess_amount(u64::MAX, 0, true), None);
    // No chips wagered, or a top not above the second-highest
    // (never in engine states): nothing returns.
    assert_eq!(uncalled_excess_amount(0, 0, false), None);
    assert_eq!(uncalled_excess_amount(6, 6, false), None);
    assert_eq!(uncalled_excess_amount(6, 10, false), None);
    // Every decision is exactly an untied top above the
    // second-highest bet, and returning the excess leaves the
    // owner matched at that second-highest bet.
    for top in [0u64, 1, 2, 6, 10, 100, u64::MAX] {
        for second in [0u64, 1, 6, 10, 100, u64::MAX] {
            for tied_top in [false, true] {
                let expected = if tied_top || top <= second {
                    None
                } else {
                    Some(top - second)
                };
                assert_eq!(
                    uncalled_excess_amount(top, second, tied_top),
                    expected,
                    "{top} {second} {tied_top}"
                );
                if let Some(excess) = expected {
                    assert!(excess > 0, "{top} {second} {tied_top}");
                    assert_eq!(second + excess, top, "{top} {second} {tied_top}");
                }
            }
        }
    }
}

#[test]
fn wager_range_is_the_models_wager_to_range() {
    // The Verus contract (#79) pins the offered range to the
    // model's `WagerTo(p, target)` (`spec/HoldemBetting.tla`):
    // `maxTarget == streetBet[p] + stack[p]`,
    // `minFullTarget == currentBet + lastFullRaise`, a legal target
    // exceeds `currentBet` and is full or all-in; these cases pin
    // the same decision at the API the Hold'em module calls,
    // including the boundaries.
    // A covering stack offers the full-raise minimum to all-in.
    assert_eq!(wager_range(0, 100, 0, 2), Some((2, 100)));
    assert_eq!(wager_range(8, 100, 8, 6), Some((14, 108)));
    assert_eq!(wager_range(2, 100, 8, 6), Some((14, 102)));
    // Exactly enough for a full raise: the range is that target.
    assert_eq!(wager_range(8, 6, 8, 6), Some((14, 14)));
    // Only a short all-in raise is possible: the all-in total is
    // both ends of the range.
    assert_eq!(wager_range(8, 3, 8, 6), Some((11, 11)));
    assert_eq!(wager_range(2, 7, 8, 6), Some((9, 9)));
    // The all-in total does not exceed the current bet: at most a
    // call, so no wager range.
    assert_eq!(wager_range(8, 0, 8, 6), None);
    assert_eq!(wager_range(2, 6, 8, 6), None);
    assert_eq!(wager_range(2, 3, 8, 6), None);
    assert_eq!(wager_range(0, 0, 0, 2), None);
    // An all-in total overflowing `u64` (a restored state) offers
    // no range instead of wrapping.
    assert_eq!(wager_range(u64::MAX, 1, 8, 6), None);
    assert_eq!(wager_range(8, u64::MAX, 8, 6), None);
    // A minimum full target saturating at the ceiling is capped at
    // a representable all-in total below it.
    assert_eq!(
        wager_range(0, 100, u64::MAX - 1, u64::MAX),
        None,
        "all-in total below the current bet"
    );
    assert_eq!(
        wager_range(u64::MAX - 10, 10, u64::MAX - 10, 100),
        Some((u64::MAX, u64::MAX))
    );
    // Every decision is exactly the model's range: present exactly
    // when the all-in total fits and exceeds the current bet, never
    // inverted, topping out at that total, with the minimum the
    // full-raise target capped at the total.
    for street_bet in [0u64, 2, 8, 100, u64::MAX - 10, u64::MAX] {
        for stack in [0u64, 1, 3, 6, 100, u64::MAX] {
            for current_bet in [0u64, 2, 8, 100, u64::MAX - 10, u64::MAX] {
                for last_full_raise in [0u64, 1, 2, 6, 100, u64::MAX] {
                    let expected = match street_bet.checked_add(stack) {
                        Some(max_target) if max_target > current_bet => Some((
                            min_full_wager_target(current_bet, last_full_raise).min(max_target),
                            max_target,
                        )),
                        _ => None,
                    };
                    assert_eq!(
                        wager_range(street_bet, stack, current_bet, last_full_raise),
                        expected,
                        "{street_bet} {stack} {current_bet} {last_full_raise}"
                    );
                    if let Some((min_target, max_target)) = expected {
                        assert!(
                            min_target <= max_target,
                            "{street_bet} {stack} {current_bet} {last_full_raise}"
                        );
                        assert!(
                            max_target > current_bet,
                            "{street_bet} {stack} {current_bet} {last_full_raise}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn blind_payment_is_the_models_posted_blind() {
    // The Verus contract (#79) pins the payment to the model's
    // `sbAmt == Min(initStack[sbS], SmallBlind)` and
    // `bbAmt == Min(initStack[bbS], BigBlind)` at the deal
    // (`spec/HoldemBetting.tla`); these cases pin the same decision
    // at the API the Hold'em module calls, including boundaries.
    // A covering stack posts the full blind.
    assert_eq!(blind_payment(100, 1), 1);
    assert_eq!(blind_payment(100, 2), 2);
    assert_eq!(blind_payment(2, 2), 2);
    assert_eq!(blind_payment(u64::MAX, u64::MAX), u64::MAX);
    // A short stack posts all-in for its whole stack.
    assert_eq!(blind_payment(1, 2), 1);
    assert_eq!(blind_payment(0, 2), 0);
    assert_eq!(blind_payment(u64::MAX - 1, u64::MAX), u64::MAX - 1);
    // A zero blind posts nothing, whatever the stack.
    assert_eq!(blind_payment(100, 0), 0);
    assert_eq!(blind_payment(0, 0), 0);
    // Every payment is exactly the model's `Min(stack, blind)`:
    // never above either, the whole stack when short, the full
    // blind when covered.
    for stack in [0u64, 1, 2, 6, 100, u64::MAX] {
        for blind in [0u64, 1, 2, 6, 100, u64::MAX] {
            let paid = blind_payment(stack, blind);
            assert_eq!(paid, stack.min(blind), "{stack} {blind}");
            assert!(paid <= stack, "{stack} {blind}");
            assert!(paid <= blind, "{stack} {blind}");
        }
    }
}

#[test]
fn opening_current_bet_is_the_models_opening_bet() {
    // The Verus contract (#79) pins the opening bet to the model's
    // `cur == MaxOf(1..nSeats, sb)` in `Init`
    // (`spec/HoldemBetting.tla`), where the posted blinds are the
    // only nonzero street bets; these cases pin the same decision
    // at the API the Hold'em module calls, including boundaries.
    // Full blinds: the big blind is the bet to match.
    assert_eq!(opening_current_bet(1, 2), 2);
    assert_eq!(opening_current_bet(2, 2), 2);
    assert_eq!(opening_current_bet(u64::MAX, u64::MAX), u64::MAX);
    // A short big blind posts less than the small blind, so the
    // small blind is the bet to match.
    assert_eq!(opening_current_bet(2, 1), 2);
    assert_eq!(opening_current_bet(u64::MAX, u64::MAX - 1), u64::MAX);
    // A short small blind leaves the big blind on top.
    assert_eq!(opening_current_bet(0, 2), 2);
    // Neither blind posted: no opening bet.
    assert_eq!(opening_current_bet(0, 0), 0);
    assert_eq!(opening_current_bet(1, 0), 1);
    // Every opening bet is exactly the model's maximum of the two
    // postings: never below either, the larger one exactly.
    for small in [0u64, 1, 2, 6, 100, u64::MAX] {
        for big in [0u64, 1, 2, 6, 100, u64::MAX] {
            let opening = opening_current_bet(small, big);
            assert_eq!(opening, small.max(big), "{small} {big}");
            assert!(opening >= small, "{small} {big}");
            assert!(opening >= big, "{small} {big}");
        }
    }
}

#[test]
fn seat_needs_action_is_the_models_needs_action() {
    // The Verus contract (#79) pins membership to the model's
    // `NeedsAction` (`spec/HoldemBetting.tla`); these cases pin
    // the same decision at the API the Hold'em module calls,
    // including boundaries.
    // Several contenders with chips: not yet acted needs action
    // even when matched (a blind poster still gets its turn), an
    // acted matched seat does not, and owing chips always does.
    assert!(seat_needs_action(false, 10, 2, 2, None, 3));
    assert!(!seat_needs_action(false, 10, 2, 2, Some(2), 3));
    assert!(seat_needs_action(false, 10, 0, 2, Some(0), 3));
    assert!(seat_needs_action(false, 10, 0, 2, None, 2));
    // A fresh street: nobody acted, current bet zero, every
    // contender with chips still needs action.
    assert!(seat_needs_action(false, 10, 0, 0, None, 3));
    assert!(!seat_needs_action(false, 10, 0, 0, Some(0), 3));
    // At most one contender with chips: only owing chips needs
    // action — a matched seat does not act again unacted.
    assert!(!seat_needs_action(false, 10, 2, 2, None, 1));
    assert!(seat_needs_action(false, 10, 0, 2, None, 1));
    assert!(!seat_needs_action(false, 10, 0, 0, None, 1));
    assert!(seat_needs_action(false, 10, 0, 2, Some(0), 0));
    // Folded and all-in seats never need action, whatever they owe
    // or whether they acted.
    assert!(!seat_needs_action(true, 10, 0, 2, None, 3));
    assert!(!seat_needs_action(false, 0, 0, 2, None, 3));
    assert!(!seat_needs_action(true, 0, 0, 2, None, 1));
    // Every decision is exactly the model's membership restated.
    for folded in [false, true] {
        for stack in [0u64, 1, 10] {
            for street_bet in [0u64, 2, 5] {
                for current_bet in [0u64, 2, 5] {
                    for last_acted in [None, Some(0), Some(2)] {
                        for can_act_count in [0u64, 1, 2, 10] {
                            let expected = !folded
                                && stack > 0
                                && if can_act_count <= 1 {
                                    street_bet < current_bet
                                } else {
                                    last_acted.is_none() || street_bet < current_bet
                                };
                            assert_eq!(
                                seat_needs_action(
                                    folded,
                                    stack,
                                    street_bet,
                                    current_bet,
                                    last_acted,
                                    can_act_count,
                                ),
                                expected,
                                "{folded} {stack} {street_bet} {current_bet} {last_acted:?} {can_act_count}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn street_ready_to_close_is_the_models_street_ready_to_close() {
    // The Verus contract (#79) pins the decision to the model's
    // `StreetReadyToClose` (`spec/HoldemBetting.tla`): at most one
    // contender, or nobody needs to act. These cases pin the same
    // decision at the API the Hold'em module calls, including
    // boundaries.
    // A fold win closes the street even if the count of seats
    // needing action is somehow nonzero.
    assert!(street_ready_to_close(0, 0));
    assert!(street_ready_to_close(1, 0));
    assert!(street_ready_to_close(1, 3));
    assert!(street_ready_to_close(0, 2));
    // Nobody needs to act: the street closes with any number of
    // contenders (everyone matched, or all-in).
    assert!(street_ready_to_close(2, 0));
    assert!(street_ready_to_close(9, 0));
    assert!(street_ready_to_close(u64::MAX, 0));
    // Two or more contenders and anyone still to act: betting
    // continues.
    assert!(!street_ready_to_close(2, 1));
    assert!(!street_ready_to_close(2, 2));
    assert!(!street_ready_to_close(10, 1));
    assert!(!street_ready_to_close(u64::MAX, u64::MAX));
}

#[test]
fn seat_can_act_is_the_models_can_act() {
    // The Verus contract (#79) pins the decision to the model's
    // `CanAct(f, st) == {p in Contenders(f) : st[p] > 0}`
    // (`spec/HoldemBetting.tla`): a seat can act exactly when it
    // has not folded and still holds chips. These cases pin the
    // same decision at the API the Hold'em module calls, including
    // boundaries.
    // A contender holding any chips can act, from one chip up.
    assert!(seat_can_act(false, 1));
    assert!(seat_can_act(false, 10));
    assert!(seat_can_act(false, u64::MAX));
    // An all-in contender holds no chips behind and cannot act.
    assert!(!seat_can_act(false, 0));
    // A folded seat never acts again, whatever it still holds.
    assert!(!seat_can_act(true, 1));
    assert!(!seat_can_act(true, 10));
    assert!(!seat_can_act(true, u64::MAX));
    assert!(!seat_can_act(true, 0));
    // Every decision is exactly the model's membership restated.
    for folded in [false, true] {
        for stack in [0u64, 1, 10, u64::MAX] {
            assert_eq!(
                seat_can_act(folded, stack),
                !folded && stack > 0,
                "{folded} {stack}"
            );
        }
    }
}

#[test]
fn seat_is_contender_is_the_models_contenders() {
    // The Verus contract (#79) pins the decision to the model's
    // `Contenders(f) == ActiveSeats \ f` (`spec/HoldemBetting.tla`):
    // a seated seat is a contender exactly when it has not folded,
    // whatever chips it holds behind. These cases pin the same
    // decision at the API the Hold'em module calls.
    assert!(seat_is_contender(false));
    assert!(!seat_is_contender(true));
    // Every decision is exactly the model's membership restated.
    for folded in [false, true] {
        assert_eq!(seat_is_contender(folded), !folded, "{folded}");
    }
}

#[test]
fn check_is_free_is_the_models_check_guard() {
    // The Verus contract (#79) pins the decision to the model's
    // `Check(p)` guard `streetBet[p] = currentBet`
    // (`spec/HoldemBetting.tla`): a seat may check exactly when it
    // has already matched the current bet. These cases pin the
    // same decision at the API the Hold'em module calls, including
    // boundaries.
    // Matched bets check for free, including a fresh street at zero.
    assert!(check_is_free(0, 0));
    assert!(check_is_free(2, 2));
    assert!(check_is_free(u64::MAX, u64::MAX));
    // Below the current bet the seat owes chips and cannot check.
    assert!(!check_is_free(0, 2));
    assert!(!check_is_free(1, 2));
    assert!(!check_is_free(0, u64::MAX));
    // Above the current bet (restored states only) also refuses.
    assert!(!check_is_free(2, 0));
    assert!(!check_is_free(u64::MAX, 0));
    // Every decision is exactly the model's guard restated.
    for street_bet in [0u64, 1, 2, 10, u64::MAX] {
        for current_bet in [0u64, 1, 2, 10, u64::MAX] {
            assert_eq!(
                check_is_free(street_bet, current_bet),
                street_bet == current_bet,
                "{street_bet} {current_bet}"
            );
        }
    }
}

#[test]
fn seat_owes_chips_is_the_models_call_fold_guard() {
    // The Verus contract (#79) pins the decision to the guard the
    // model's `Call(p)` and `Fold(p)` share,
    // `streetBet[p] < currentBet` (`spec/HoldemBetting.tla`): a
    // seat owes chips exactly while it is below the current bet.
    // These cases pin the same decision at the API the Hold'em
    // module calls, including boundaries.
    // Below the current bet the seat owes chips.
    assert!(seat_owes_chips(0, 2));
    assert!(seat_owes_chips(1, 2));
    assert!(seat_owes_chips(0, u64::MAX));
    // Matched bets owe nothing, including a fresh street at zero.
    assert!(!seat_owes_chips(0, 0));
    assert!(!seat_owes_chips(2, 2));
    assert!(!seat_owes_chips(u64::MAX, u64::MAX));
    // Above the current bet (restored states only) also owes nothing.
    assert!(!seat_owes_chips(2, 0));
    assert!(!seat_owes_chips(u64::MAX, 0));
    // Every decision is exactly the model's guard restated, and a
    // call amount exists exactly when the seat owes chips.
    for street_bet in [0u64, 1, 2, 10, u64::MAX] {
        for current_bet in [0u64, 1, 2, 10, u64::MAX] {
            assert_eq!(
                seat_owes_chips(street_bet, current_bet),
                street_bet < current_bet,
                "{street_bet} {current_bet}"
            );
            assert_eq!(
                seat_owes_chips(street_bet, current_bet),
                call_payment(10, current_bet, street_bet).is_some(),
                "{street_bet} {current_bet}"
            );
        }
    }
}

#[test]
fn wager_target_is_legal_is_the_models_wager_to_guard() {
    // The Verus contract (#79) pins the decision to the target
    // guards of the model's `WagerTo(p, target)`
    // (`spec/HoldemBetting.tla`): above `currentBet`, at most
    // `maxTarget`, and full (`target >= minFullTarget`) or all-in
    // (`target = maxTarget`), plus the applied street-bet floor
    // for restored states. These cases pin the same decision at
    // the API the Hold'em module calls, including boundaries.
    // Current bet 10, street bet 4, all-in total 30, minimum full
    // target 20.
    assert!(wager_target_is_legal(20, 10, 4, 30, 20));
    assert!(wager_target_is_legal(30, 10, 4, 30, 20));
    // A short raise below the minimum full target is legal only
    // all-in: here the all-in total itself is short.
    assert!(wager_target_is_legal(15, 10, 4, 15, 20));
    assert!(!wager_target_is_legal(15, 10, 4, 30, 20));
    assert!(!wager_target_is_legal(19, 10, 4, 30, 20));
    // At or below the current bet is a call or check, not a wager.
    assert!(!wager_target_is_legal(10, 10, 4, 30, 20));
    assert!(!wager_target_is_legal(4, 10, 4, 30, 20));
    // Above the all-in total wagers chips the seat does not hold.
    assert!(!wager_target_is_legal(31, 10, 4, 30, 20));
    // Restored state: street bet above the current bet floors the
    // target above the street bet too.
    assert!(!wager_target_is_legal(12, 10, 12, 30, 20));
    assert!(wager_target_is_legal(20, 10, 12, 30, 20));
    // A fresh street: any full target up to the all-in total.
    assert!(wager_target_is_legal(2, 0, 0, 100, 2));
    assert!(!wager_target_is_legal(1, 0, 0, 100, 2));
    assert!(wager_target_is_legal(1, 0, 0, 1, 2));
    // Saturated minimum full target: only the all-in total at the
    // ceiling is legal.
    assert!(wager_target_is_legal(u64::MAX, 10, 4, u64::MAX, u64::MAX));
    assert!(!wager_target_is_legal(
        u64::MAX - 1,
        10,
        4,
        u64::MAX,
        u64::MAX
    ));
    // Every decision is exactly the model's guards restated.
    for target in [0u64, 1, 4, 10, 15, 20, 30, u64::MAX] {
        for current_bet in [0u64, 10] {
            for street_bet in [0u64, 4, 12] {
                for max_target in [1u64, 15, 30, u64::MAX] {
                    for min_full_target in [2u64, 20, u64::MAX] {
                        assert_eq!(
                            wager_target_is_legal(
                                target,
                                current_bet,
                                street_bet,
                                max_target,
                                min_full_target
                            ),
                            target > current_bet
                                && target > street_bet
                                && target <= max_target
                                && (target >= min_full_target || target == max_target),
                            "{target} {current_bet} {street_bet} {max_target} {min_full_target}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn wager_is_full_is_the_models_is_full() {
    // The Verus contract (#79) pins the decision to the model's
    // `isFull == target >= minFullTarget` in `WagerTo(p, target)`
    // (`spec/HoldemBetting.tla`). These cases pin the same
    // decision at the API the Hold'em module calls, including
    // boundaries. Minimum full target 20 (current bet 10 plus a
    // last full raise of 10).
    assert!(wager_is_full(20, 20));
    assert!(wager_is_full(21, 20));
    assert!(wager_is_full(u64::MAX, 20));
    // Below the minimum a legal wager is only a short all-in: it
    // does not reopen the action or resize `lastFullRaise`.
    assert!(!wager_is_full(19, 20));
    assert!(!wager_is_full(11, 20));
    assert!(!wager_is_full(0, 20));
    // A fresh street: the minimum full target is the big blind.
    assert!(wager_is_full(2, 2));
    assert!(!wager_is_full(1, 2));
    assert!(!wager_is_full(0, 2));
    // Saturated minimum full target: only a target at the
    // ceiling itself is full.
    assert!(wager_is_full(u64::MAX, u64::MAX));
    assert!(!wager_is_full(u64::MAX - 1, u64::MAX));
    // Every decision is exactly the model's `isFull` restated.
    for target in [0u64, 1, 2, 11, 19, 20, 21, u64::MAX - 1, u64::MAX] {
        for min_full_target in [0u64, 2, 20, u64::MAX] {
            assert_eq!(
                wager_is_full(target, min_full_target),
                target >= min_full_target,
                "{target} {min_full_target}"
            );
        }
    }
}

#[test]
fn next_last_full_raise_is_the_models_new_full_raise() {
    // The Verus contract (#79) pins the update to the model's
    // `newFullRaise == IF isFull THEN target - currentBet ELSE
    // lastFullRaise` in `WagerTo(p, target)`
    // (`spec/HoldemBetting.tla`). These cases pin the same
    // update at the API the Hold'em module calls, including
    // boundaries. Current bet 10, last full raise 10, so the
    // minimum full target is 20.
    // A full wager resizes the last full raise to its size over
    // the current bet: exactly the minimum, and larger.
    assert_eq!(next_last_full_raise(true, 20, 10, 10), 10);
    assert_eq!(next_last_full_raise(true, 35, 10, 10), 25);
    // An opening bet on a fresh street: current bet 0, last full
    // raise the big blind 2.
    assert_eq!(next_last_full_raise(true, 2, 0, 2), 2);
    assert_eq!(next_last_full_raise(true, 7, 0, 2), 7);
    // A short all-in below the minimum full target leaves the
    // last full raise unchanged, however close it comes.
    assert_eq!(next_last_full_raise(false, 19, 10, 10), 10);
    assert_eq!(next_last_full_raise(false, 11, 10, 10), 10);
    assert_eq!(next_last_full_raise(false, 1, 0, 2), 2);
    // A target at or below the current bet is never a legal
    // wager; classified full, it saturates to a zero-size raise
    // instead of underflowing, and classified short it still
    // leaves the last full raise unchanged.
    assert_eq!(next_last_full_raise(true, 10, 10, 10), 0);
    assert_eq!(next_last_full_raise(true, 3, 10, 10), 0);
    assert_eq!(next_last_full_raise(false, 3, 10, 10), 10);
    // Ceiling values: a full wager to the ceiling over a current
    // bet one below it is a one-chip raise size.
    assert_eq!(next_last_full_raise(true, u64::MAX, u64::MAX - 1, 10), 1);
    assert_eq!(next_last_full_raise(false, u64::MAX, 0, u64::MAX), u64::MAX);
    // Every update is exactly the model's `newFullRaise`
    // restated, with the saturating subtraction.
    for is_full in [false, true] {
        for target in [0u64, 1, 2, 10, 11, 19, 20, 35, u64::MAX - 1, u64::MAX] {
            for current_bet in [0u64, 2, 10, u64::MAX] {
                for last_full_raise in [0u64, 2, 10, u64::MAX] {
                    let expected = if is_full {
                        target.saturating_sub(current_bet)
                    } else {
                        last_full_raise
                    };
                    assert_eq!(
                        next_last_full_raise(is_full, target, current_bet, last_full_raise),
                        expected,
                        "{is_full} {target} {current_bet} {last_full_raise}"
                    );
                }
            }
        }
    }
}

#[test]
fn wager_additional_chips_is_the_models_delta() {
    // The Verus contract (#79) pins the amount to the model's
    // `delta == target - streetBet[p]` in `WagerTo(p, target)`
    // (`spec/HoldemBetting.tla`). These cases pin the same amount
    // at the API the Hold'em module calls, including boundaries.
    // An opening bet on a fresh street moves the whole target.
    assert_eq!(wager_additional_chips(2, 0), Some(2));
    assert_eq!(wager_additional_chips(7, 0), Some(7));
    // A raise over chips already committed moves only the gap:
    // street bet 10 raised to the minimum full target 20, and
    // larger; a short all-in to 19 moves 9.
    assert_eq!(wager_additional_chips(20, 10), Some(10));
    assert_eq!(wager_additional_chips(35, 10), Some(25));
    assert_eq!(wager_additional_chips(19, 10), Some(9));
    assert_eq!(wager_additional_chips(11, 10), Some(1));
    // A target at or below the street bet moves no chips and is
    // refused: no legal wager reaches it, since the target
    // legality predicate floors the target above the street bet.
    assert_eq!(wager_additional_chips(10, 10), None);
    assert_eq!(wager_additional_chips(3, 10), None);
    assert_eq!(wager_additional_chips(0, 0), None);
    // Ceiling values: a wager to the ceiling over a street bet
    // one below it moves one chip; over nothing it moves the
    // whole ceiling.
    assert_eq!(wager_additional_chips(u64::MAX, u64::MAX - 1), Some(1));
    assert_eq!(wager_additional_chips(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(wager_additional_chips(u64::MAX, u64::MAX), None);
    // Every amount is exactly the model's `delta` restated, and
    // adding it to the street bet reaches the target.
    for target in [0u64, 1, 2, 10, 11, 19, 20, 35, u64::MAX - 1, u64::MAX] {
        for street_bet in [0u64, 2, 10, 20, u64::MAX] {
            let expected = if target > street_bet {
                Some(target - street_bet)
            } else {
                None
            };
            assert_eq!(
                wager_additional_chips(target, street_bet),
                expected,
                "{target} {street_bet}"
            );
            if let Some(delta) = expected {
                assert_eq!(street_bet + delta, target, "{target} {street_bet}");
            }
        }
    }
}

#[test]
fn max_wager_target_is_the_models_max_target() {
    // The Verus contract (#79) pins the total to the model's
    // `maxTarget == streetBet[p] + stack[p]` in
    // `WagerTo(p, target)` (`spec/HoldemBetting.tla`). These cases
    // pin the same total at the API the Hold'em module calls,
    // including boundaries.
    // A fresh street: the all-in total is the whole stack, and an
    // empty stack behind nothing committed totals zero.
    assert_eq!(max_wager_target(0, 100), Some(100));
    assert_eq!(max_wager_target(0, 2), Some(2));
    assert_eq!(max_wager_target(0, 0), Some(0));
    // Over chips already committed, the total is their sum: a
    // street bet of 10 with 90 behind reaches 100 all-in, and a
    // seat with nothing behind is already at its total.
    assert_eq!(max_wager_target(10, 90), Some(100));
    assert_eq!(max_wager_target(10, 1), Some(11));
    assert_eq!(max_wager_target(10, 0), Some(10));
    // Ceiling values: a total landing exactly on the ceiling is
    // representable from either side.
    assert_eq!(max_wager_target(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(max_wager_target(0, u64::MAX), Some(u64::MAX));
    assert_eq!(max_wager_target(u64::MAX - 1, 1), Some(u64::MAX));
    // A total past the ceiling is refused: only a restored state
    // can carry a street bet and stack that large together.
    assert_eq!(max_wager_target(u64::MAX, 1), None);
    assert_eq!(max_wager_target(1, u64::MAX), None);
    assert_eq!(max_wager_target(u64::MAX, u64::MAX), None);
    // Every total is exactly the model's `maxTarget` restated,
    // and the gap above the street bet is the stack behind.
    for street_bet in [0u64, 1, 2, 10, 90, u64::MAX - 1, u64::MAX] {
        for stack in [0u64, 1, 2, 10, 90, u64::MAX] {
            let expected = street_bet.checked_add(stack);
            assert_eq!(
                max_wager_target(street_bet, stack),
                expected,
                "{street_bet} {stack}"
            );
            if let Some(max_target) = expected {
                assert!(max_target >= street_bet, "{street_bet} {stack}");
                assert!(max_target >= stack, "{street_bet} {stack}");
                assert_eq!(max_target - street_bet, stack, "{street_bet} {stack}");
            }
        }
    }
}

#[test]
fn offered_all_in_total_is_the_models_call_or_wager_all_in() {
    // The Verus contract (#79) pins the offered total to the
    // representable all-in total exactly when chips remain
    // behind and it is legal as a call not exceeding the
    // current bet (the model's `Call(p)` guard) or as an
    // offered wager (`WagerTo(p, maxTarget)`,
    // `spec/HoldemBetting.tla`). These cases pin the same
    // decision at the API the Hold'em module calls.
    // All-in call: the total does not cover what is owed, or
    // exactly covers it, while chips are owed.
    assert_eq!(
        offered_all_in_total(30, Some(40), 100, true, false),
        Some(40)
    );
    assert_eq!(
        offered_all_in_total(90, Some(100), 100, true, false),
        Some(100)
    );
    // All-in wager: the total exceeds the current bet and a
    // wager range is offered, whether or not chips are owed.
    assert_eq!(
        offered_all_in_total(200, Some(200), 100, true, true),
        Some(200)
    );
    assert_eq!(
        offered_all_in_total(200, Some(200), 0, false, true),
        Some(200)
    );
    // Not offered: nothing behind (already all-in), an
    // unrepresentable total, a total above the current bet
    // with no wager offered, or a call-sized total when
    // nothing is owed and no wager is offered.
    assert_eq!(offered_all_in_total(0, Some(100), 100, true, true), None);
    assert_eq!(offered_all_in_total(30, None, 100, true, true), None);
    assert_eq!(offered_all_in_total(200, Some(200), 100, true, false), None);
    assert_eq!(offered_all_in_total(30, Some(40), 100, false, false), None);
    // Every decision is exactly the call-or-wager rule
    // restated, and an offered total is the all-in total.
    for stack in [0u64, 1, 30, 200] {
        for max_target in [None, Some(0), Some(40), Some(100), Some(200)] {
            for current_bet in [0u64, 40, 100] {
                for owes_chips in [false, true] {
                    for wager_offered in [false, true] {
                        let expected = match max_target {
                            Some(total)
                                if stack > 0
                                    && ((owes_chips && total <= current_bet) || wager_offered) =>
                            {
                                Some(total)
                            }
                            _ => None,
                        };
                        assert_eq!(
                            offered_all_in_total(
                                stack,
                                max_target,
                                current_bet,
                                owes_chips,
                                wager_offered
                            ),
                            expected,
                            "{stack} {max_target:?} {current_bet} {owes_chips} {wager_offered}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn wager_may_be_offered_is_the_models_may_raise_and_other_can_act() {
    // The Verus contract (#79) pins the wager-offer decision
    // to the model's `WagerTo(p, target)` guards
    // (`spec/HoldemBetting.tla`): `MayRaise(p, ...)` and
    // another contender with chips
    // (`\E q \in CanAct(folded, stack) : q # p`). These
    // cases pin the same decision at the API the Hold'em
    // module calls for both the offered range and the
    // applied-wager refusal.
    assert!(wager_may_be_offered(true, true));
    // Action not reopened: no wager however many others hold
    // chips.
    assert!(!wager_may_be_offered(false, true));
    // No other contender with chips to call it: no wager
    // however reopened the action is.
    assert!(!wager_may_be_offered(true, false));
    assert!(!wager_may_be_offered(false, false));
    // Every decision is exactly the two guards restated.
    for may_raise in [false, true] {
        for other_can_act in [false, true] {
            assert_eq!(
                wager_may_be_offered(may_raise, other_can_act),
                may_raise && other_can_act,
                "{may_raise} {other_can_act}"
            );
        }
    }
}

#[test]
fn last_acted_marker_consistent_is_the_models_last_acted_bet_invariant() {
    // The Verus contract (#79) pins marker consistency to the
    // model's `lastActedBet` invariant
    // (`spec/HoldemBetting.tla`): a present marker records the
    // seat's street total when it last acted, so it equals the
    // street bet, and a missing marker is consistent only
    // preflop (blinds sit markerless) or with nothing wagered.
    // These cases pin the same decision at the API the Hold'em
    // live-turn guard calls for every seated seat.
    assert!(last_acted_marker_consistent(Some(40), 40, false));
    assert!(last_acted_marker_consistent(Some(0), 0, false));
    // A marker above or below the street bet is one no action
    // sequence produces, preflop or not.
    assert!(!last_acted_marker_consistent(Some(41), 40, false));
    assert!(!last_acted_marker_consistent(Some(39), 40, true));
    // Markerless: preflop blinds and an untouched street are
    // consistent; a postflop contributor with no marker is not.
    assert!(last_acted_marker_consistent(None, 40, true));
    assert!(last_acted_marker_consistent(None, 0, false));
    assert!(!last_acted_marker_consistent(None, 40, false));
    // Every decision is exactly the invariant restated.
    for marker in [None, Some(0), Some(40), Some(41)] {
        for street_bet in [0u64, 40] {
            for preflop in [false, true] {
                let expected = match marker {
                    Some(marker) => marker == street_bet,
                    None => preflop || street_bet == 0,
                };
                assert_eq!(
                    last_acted_marker_consistent(marker, street_bet, preflop),
                    expected,
                    "{marker:?} {street_bet} {preflop}"
                );
            }
        }
    }
}

#[test]
fn contribution_consistent_is_the_models_contribution_street_bet_invariant() {
    // The Verus contract (#79) pins contribution consistency
    // to the model's `contribution`/`streetBet` invariant
    // (`spec/HoldemBetting.tla`): Init sets both to the posted
    // blinds, Call/WagerTo add the same amount to both, and
    // CloseStreet resets the street bet while the contribution
    // carries earlier streets — so the contribution covers
    // the street bet and preflop the two are equal. These
    // cases pin the same decision at the API the Hold'em
    // live-turn guard calls for every seated seat.
    assert!(contribution_consistent(40, 40, true));
    assert!(contribution_consistent(40, 40, false));
    assert!(contribution_consistent(0, 0, true));
    // Earlier streets' escrow above the street bet is
    // consistent only once a street has closed.
    assert!(contribution_consistent(90, 40, false));
    assert!(contribution_consistent(90, 0, false));
    assert!(!contribution_consistent(90, 40, true));
    // A contribution below the street bet is one no action
    // sequence produces, preflop or not.
    assert!(!contribution_consistent(39, 40, true));
    assert!(!contribution_consistent(39, 40, false));
    // Every decision is exactly the invariant restated.
    for contribution in [0u64, 39, 40, 90] {
        for street_bet in [0u64, 40] {
            for preflop in [false, true] {
                let expected =
                    contribution >= street_bet && (!preflop || contribution == street_bet);
                assert_eq!(
                    contribution_consistent(contribution, street_bet, preflop),
                    expected,
                    "{contribution} {street_bet} {preflop}"
                );
            }
        }
    }
}

#[test]
fn blind_raise_consistent_is_the_models_blind_raise_invariant() {
    // The Verus contract (#79) pins blind/raise consistency to
    // the model's `SmallBlind`/`BigBlind`/`lastFullRaise`
    // invariant (`spec/HoldemBetting.tla`): the deal accepts
    // only `0 < small_blind <= big_blind`, TypeOK has
    // `lastFullRaise >= BigBlind`, and Init/CloseStreet set it
    // to the big blind while a full WagerTo sets it to
    // `target - currentBet` as currentBet becomes target, so
    // it never exceeds `max(big_blind, current_bet)`. These
    // cases pin the same decision at the API the Hold'em
    // live-turn guard calls.
    assert!(blind_raise_consistent(1, 2, 2, 2));
    // A fresh street: the raise size sits at the big blind,
    // above a zero current bet.
    assert!(blind_raise_consistent(1, 2, 2, 0));
    // A full raise: the size equals the raise over the prior
    // bet and stays at or below the new current bet.
    assert!(blind_raise_consistent(1, 2, 40, 42));
    assert!(blind_raise_consistent(5, 5, 5, 5));
    // Zero or inverted blinds are ones no deal pinned.
    assert!(!blind_raise_consistent(0, 2, 2, 2));
    assert!(!blind_raise_consistent(0, 0, 0, 0));
    assert!(!blind_raise_consistent(5, 2, 2, 2));
    // A raise size below the big blind, or inflated above
    // every size the engine can leave behind, is inconsistent.
    assert!(!blind_raise_consistent(1, 2, 1, 2));
    assert!(!blind_raise_consistent(1, 2, 41, 40));
    assert!(!blind_raise_consistent(1, 2, 3, 0));
    // Every decision is exactly the invariant restated.
    for small_blind in [0u64, 1, 5] {
        for big_blind in [0u64, 2, 5] {
            for last_full_raise in [0u64, 1, 2, 40, 41] {
                for current_bet in [0u64, 2, 40] {
                    let expected = small_blind > 0
                        && small_blind <= big_blind
                        && last_full_raise >= big_blind
                        && last_full_raise <= big_blind.max(current_bet);
                    assert_eq!(
                        blind_raise_consistent(
                            small_blind,
                            big_blind,
                            last_full_raise,
                            current_bet
                        ),
                        expected,
                        "{small_blind} {big_blind} {last_full_raise} {current_bet}"
                    );
                }
            }
        }
    }
}

#[test]
fn river_aggressor_consistent_is_the_engines_aggressor_invariant() {
    // The Verus contract (#79) pins river-aggressor
    // consistency to the engine's aggressor invariant:
    // `apply_wager` is the only writer of either aggressor,
    // setting both to the wagering seat on a river wager and
    // only the last aggressor on earlier streets, while the
    // deal resets both and the river aggressor is cleared
    // before any later street starts — so on the river the
    // two agree and before it the river aggressor is absent.
    // These cases pin the same decision at the API the
    // Hold'em live-turn guard calls.
    assert!(river_aggressor_consistent(true, Some(2), Some(2)));
    // A checked-through river: neither aggressor is named.
    assert!(river_aggressor_consistent(true, None, None));
    // Before the river only the last aggressor may be named.
    assert!(river_aggressor_consistent(false, None, Some(2)));
    assert!(river_aggressor_consistent(false, None, None));
    // A river aggressor no river wager produced — naming a
    // different seat than the last aggressor, or any seat
    // before the river — is inconsistent, as is a river bet
    // whose river aggressor went missing.
    assert!(!river_aggressor_consistent(true, Some(2), Some(3)));
    assert!(!river_aggressor_consistent(true, Some(2), None));
    assert!(!river_aggressor_consistent(true, None, Some(2)));
    assert!(!river_aggressor_consistent(false, Some(2), Some(2)));
    assert!(!river_aggressor_consistent(false, Some(2), None));
    // Every decision is exactly the invariant restated.
    for river in [false, true] {
        for river_aggressor in [None, Some(2), Some(3)] {
            for last_aggressor in [None, Some(2), Some(3)] {
                let expected = if river {
                    river_aggressor == last_aggressor
                } else {
                    river_aggressor.is_none()
                };
                assert_eq!(
                    river_aggressor_consistent(river, river_aggressor, last_aggressor),
                    expected,
                    "{river} {river_aggressor:?} {last_aggressor:?}"
                );
            }
        }
    }
}

#[test]
fn unseated_seat_is_empty_is_the_engines_unseated_invariant() {
    // The Verus contract (#79) pins unseated-seat emptiness
    // to the engine's unseated-seat invariant: the deal
    // zeroes every per-seat array past the seat count and
    // actions only touch seated seats, so a seat past the
    // count holds no stack, street bet, or contribution.
    // These cases pin the same decision at the API the
    // Hold'em live-turn guard calls.
    assert!(unseated_seat_is_empty(0, 0, 0));
    // Chips parked on an unseated seat in any of the three
    // arrays are ones no action sequence produces: a stack
    // would be stranded at showdown, and street-bet or
    // contribution escrow would be collected by fold-win
    // settlement or burned at showdown.
    assert!(!unseated_seat_is_empty(1, 0, 0));
    assert!(!unseated_seat_is_empty(0, 1, 0));
    assert!(!unseated_seat_is_empty(0, 0, 1));
    assert!(!unseated_seat_is_empty(100, 2, 2));
    // Every decision is exactly the invariant restated.
    for stack in [0, 1, 100] {
        for street_bet in [0, 1, 2] {
            for contribution in [0, 1, 2] {
                assert_eq!(
                    unseated_seat_is_empty(stack, street_bet, contribution),
                    stack == 0 && street_bet == 0 && contribution == 0,
                    "{stack} {street_bet} {contribution}"
                );
            }
        }
    }
}

#[test]
fn aggressor_consistent_is_the_engines_aggressor_invariant() {
    // The Verus contract (#79) pins last-aggressor consistency
    // to the engine's aggressor invariant: `apply_wager` is the
    // only writer, setting the aggressor to the wagering seat
    // matched at the new current bet (all-in when below the big
    // blind), while the deal and every street close reset it.
    // These cases pin the same decision at the API the Hold'em
    // live-turn guard calls. Arguments: preflop, aggressor,
    // seats, folded, current_bet, street_bet, marker,
    // big_blind, stack.
    // A seated, non-folded aggressor matched at the bet, marker
    // included, is the state a wager leaves behind.
    assert!(aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        100,
        100,
        Some(100),
        20,
        500
    ));
    // Below the big blind the aggressor wagered its whole
    // stack: consistent only with nothing behind.
    assert!(aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        10,
        10,
        Some(10),
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        10,
        10,
        Some(10),
        20,
        1
    ));
    // Off-table, folded, unmatched, unmarked, and zero-bet
    // aggressors are ones no wager sequence produces.
    assert!(!aggressor_consistent(
        false,
        Some(0),
        6,
        false,
        100,
        100,
        Some(100),
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(7),
        6,
        false,
        100,
        100,
        Some(100),
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(3),
        6,
        true,
        100,
        100,
        Some(100),
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        100,
        90,
        Some(90),
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        100,
        100,
        None,
        20,
        0
    ));
    assert!(!aggressor_consistent(
        false,
        Some(3),
        6,
        false,
        0,
        0,
        Some(0),
        20,
        0
    ));
    // No aggressor: preflop blinds or a zero postflop bet are
    // consistent; a postflop bet nobody made is not.
    assert!(aggressor_consistent(
        true, None, 6, false, 20, 0, None, 20, 0
    ));
    assert!(aggressor_consistent(
        false, None, 6, false, 0, 0, None, 20, 0
    ));
    assert!(!aggressor_consistent(
        false, None, 6, false, 20, 0, None, 20, 0
    ));
    // Every decision is exactly the invariant restated.
    for preflop in [false, true] {
        for aggressor in [None, Some(0), Some(3), Some(7)] {
            for folded in [false, true] {
                for current_bet in [0, 10, 100] {
                    for street_bet in [0, 10, 100] {
                        for marker in [None, Some(10), Some(100)] {
                            for stack in [0, 1] {
                                let expected = match aggressor {
                                    Some(seat) => {
                                        (1..=6).contains(&seat)
                                            && !folded
                                            && current_bet > 0
                                            && street_bet == current_bet
                                            && marker == Some(current_bet)
                                            && (current_bet >= 20 || stack == 0)
                                    }
                                    None => preflop || current_bet == 0,
                                };
                                assert_eq!(
                                    aggressor_consistent(
                                        preflop,
                                        aggressor,
                                        6,
                                        folded,
                                        current_bet,
                                        street_bet,
                                        marker,
                                        20,
                                        stack
                                    ),
                                    expected,
                                    "{preflop} {aggressor:?} {folded} {current_bet} \
                                     {street_bet} {marker:?} {stack}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn current_bet_consistent_is_the_models_current_bet_invariant() {
    // The Verus contract (#79) pins current-bet consistency to
    // the model's `currentBet` invariant
    // (`spec/HoldemBetting.tla`): `currentBet` is the highest
    // `streetBet` on the current street — set from the blinds
    // at deal, set to each wager target, and reset to zero with
    // the street bets at street close. These cases pin the same
    // decision at the API the Hold'em live-turn guard calls.
    // A fresh street and a checked-through street sit at zero.
    assert!(current_bet_consistent(0, 0));
    // Blinds posted, a bet, and a raise each leave the current
    // bet at the highest street bet.
    assert!(current_bet_consistent(20, 20));
    assert!(current_bet_consistent(100, 100));
    // Below the highest street bet the turn seat could check
    // against chips already wagered above it; above every
    // street bet seats would call chips nobody wagered.
    assert!(!current_bet_consistent(0, 20));
    assert!(!current_bet_consistent(50, 100));
    assert!(!current_bet_consistent(20, 0));
    assert!(!current_bet_consistent(100, 50));
    // Every decision is exactly the invariant restated.
    for current_bet in [0, 20, 50, 100] {
        for highest_street_bet in [0, 20, 50, 100] {
            assert_eq!(
                current_bet_consistent(current_bet, highest_street_bet),
                current_bet == highest_street_bet,
                "{current_bet} {highest_street_bet}"
            );
        }
    }
}

#[test]
fn chips_conserved_is_the_models_conservation_invariant() {
    // The Verus contract (#79) pins chip conservation to the
    // model's `LC!Conserved` invariant (`spec/LedgerCore.tla`,
    // via `ChipConservation` in `spec/HoldemBetting.tla`): the
    // checked sum of stacks and contributions equals the
    // issued total. These cases pin the same decision at the
    // API the Hold'em live-turn guard calls.
    // An empty table and a dealt hand both conserve exactly.
    assert!(chips_conserved(Some(0), 0));
    assert!(chips_conserved(Some(300), 300));
    assert!(chips_conserved(Some(u64::MAX), u64::MAX));
    // Below the issued total chips were burned; above it chips
    // were minted that nobody was issued.
    assert!(!chips_conserved(Some(299), 300));
    assert!(!chips_conserved(Some(301), 300));
    assert!(!chips_conserved(Some(0), 300));
    // An overflowing checked sum is never conserved, whatever
    // issued total a restored state claims.
    assert!(!chips_conserved(None, 0));
    assert!(!chips_conserved(None, 300));
    assert!(!chips_conserved(None, u64::MAX));
    // Every decision is exactly the invariant restated.
    for checked_total in [None, Some(0), Some(300), Some(301)] {
        for issued in [0, 300, 301] {
            assert_eq!(
                chips_conserved(checked_total, issued),
                checked_total == Some(issued),
                "{checked_total:?} {issued}"
            );
        }
    }
}

#[test]
fn betting_is_live_is_the_models_active_outcome() {
    // The Verus contract (#79) pins live betting to the model's
    // active outcome with at least two contenders
    // (`spec/HoldemBetting.tla`): a fold win is exactly one
    // contender and a showdown needs at least two. These cases
    // pin the same decision at the API the Hold'em live-turn
    // guard calls.
    // No outcome recorded and two or more contenders: live.
    assert!(betting_is_live(false, 2));
    assert!(betting_is_live(false, 6));
    assert!(betting_is_live(false, u64::MAX));
    // A sole contender has already won by folds, and zero
    // contenders is no hand at all: not live either way.
    assert!(!betting_is_live(false, 1));
    assert!(!betting_is_live(false, 0));
    // A recorded outcome is never live, however many contenders
    // a restored state still lists.
    assert!(!betting_is_live(true, 2));
    assert!(!betting_is_live(true, 6));
    assert!(!betting_is_live(true, 0));
    // Every decision is exactly the model condition restated.
    for outcome_present in [false, true] {
        for contender_count in [0, 1, 2, 6] {
            assert_eq!(
                betting_is_live(outcome_present, contender_count),
                !outcome_present && contender_count >= 2,
                "{outcome_present} {contender_count}"
            );
        }
    }
}

#[test]
fn hand_must_reveal_is_the_mucking_rule() {
    // The Verus contract (#79) pins reveal to the mucking rule
    // (`docs/rules/holdem.md` §5): all-in reveals every
    // contender, otherwise the first shower reveals and each
    // later contender reveals exactly on beating or tying the
    // best hand shown so far. These cases pin the same
    // decision at the API the Hold'em showdown calls.
    // All-in: every contender reveals, however weak the hand.
    assert!(hand_must_reveal(true, 0, None));
    assert!(hand_must_reveal(true, 0, Some(u64::MAX)));
    assert!(hand_must_reveal(true, 7, Some(9)));
    // First shower (nothing shown yet) always reveals.
    assert!(hand_must_reveal(false, 0, None));
    assert!(hand_must_reveal(false, u64::MAX, None));
    // Beating or tying the best shown reveals; strictly worse
    // mucks and stays hidden.
    assert!(hand_must_reveal(false, 10, Some(9)));
    assert!(hand_must_reveal(false, 9, Some(9)));
    assert!(!hand_must_reveal(false, 8, Some(9)));
    assert!(!hand_must_reveal(false, 0, Some(1)));
    // Every decision is exactly the rule restated.
    for all_in in [false, true] {
        for rank in [0, 8, 9, 10] {
            for best_shown in [None, Some(9)] {
                assert_eq!(
                    hand_must_reveal(all_in, rank, best_shown),
                    all_in || best_shown.is_none_or(|best| rank >= best),
                    "{all_in} {rank} {best_shown:?}"
                );
            }
        }
    }
}

#[test]
fn is_fold_win_is_exactly_one_contender() {
    // The Verus contract (#79) pins a fold win to the model's
    // `isFoldWin == Cardinality(Contenders(folded)) = 1` in
    // `CloseStreet` (`spec/HoldemBetting.tla`). These cases pin
    // the same decision at the API the Hold'em street close
    // calls.
    assert!(is_fold_win(1));
    // No contender cannot be a fold win, and two or more
    // continue to the next street or showdown.
    assert!(!is_fold_win(0));
    assert!(!is_fold_win(2));
    assert!(!is_fold_win(10));
    assert!(!is_fold_win(u64::MAX));
    // Every decision is exactly the rule restated, and it never
    // overlaps live betting's at-least-two contenders.
    for contender_count in [0, 1, 2, 3, 10, u64::MAX] {
        assert_eq!(
            is_fold_win(contender_count),
            contender_count == 1,
            "{contender_count}"
        );
        assert!(
            !(is_fold_win(contender_count) && betting_is_live(false, contender_count)),
            "{contender_count}"
        );
    }
}

#[test]
fn betting_resumes_is_at_least_two_can_act() {
    // The Verus contract (#79) pins resumed betting to the
    // model's `CloseStreet`/`NeedsAction` decision
    // (`spec/HoldemBetting.tla`): a fresh street needs action
    // exactly when at least two contenders hold chips, and is
    // an all-in runout otherwise. These cases pin the same
    // decision at the API the Hold'em street close calls.
    assert!(betting_resumes(2));
    assert!(betting_resumes(10));
    assert!(betting_resumes(u64::MAX));
    // Fewer than two seats holding chips cannot bet against
    // each other, so the remaining streets run out.
    assert!(!betting_resumes(0));
    assert!(!betting_resumes(1));
    // Every decision is exactly the rule restated.
    for can_act_count in [0, 1, 2, 3, 10, u64::MAX] {
        assert_eq!(
            betting_resumes(can_act_count),
            can_act_count >= 2,
            "{can_act_count}"
        );
    }
}

#[test]
fn showdown_is_all_in_is_no_can_act() {
    // The Verus contract (#79) pins an all-in showdown to
    // exactly no contender holding chips: the model's
    // `CanAct` set (`spec/HoldemBetting.tla`) is empty, so
    // every contender reveals under `hand_must_reveal`
    // (`docs/rules/holdem.md` section 5). These cases pin
    // the same decision at the API the Hold'em showdown
    // calls.
    assert!(showdown_is_all_in(0));
    // One contender holding chips behind makes it a
    // non-all-in showdown where a worse hand may muck.
    assert!(!showdown_is_all_in(1));
    assert!(!showdown_is_all_in(2));
    assert!(!showdown_is_all_in(10));
    assert!(!showdown_is_all_in(u64::MAX));
    // Every decision is exactly the rule restated, and an
    // all-in showdown never overlaps resumed betting.
    for can_act_count in [0, 1, 2, 3, 10, u64::MAX] {
        assert_eq!(
            showdown_is_all_in(can_act_count),
            can_act_count == 0,
            "{can_act_count}"
        );
        assert!(
            !(showdown_is_all_in(can_act_count) && betting_resumes(can_act_count)),
            "{can_act_count}"
        );
    }
}

#[test]
fn seat_count_is_valid_is_two_to_ten() {
    // The Verus contract (#79) pins a valid seat count to
    // exactly 2..=10: fewer than two seats cannot deal a
    // hand, and more than ten exceeds the Hold'em engine's
    // per-seat arrays (MAX_SEATS), refused as
    // Error::WrongSeatCount. These cases pin the same
    // decision at the API the deal entry points call.
    assert!(!seat_count_is_valid(0));
    assert!(!seat_count_is_valid(1));
    assert!(seat_count_is_valid(2));
    assert!(seat_count_is_valid(3));
    assert!(seat_count_is_valid(9));
    assert!(seat_count_is_valid(10));
    assert!(!seat_count_is_valid(11));
    assert!(!seat_count_is_valid(u64::MAX));
    // Every decision is exactly the rule restated.
    for seat_count in [0, 1, 2, 3, 9, 10, 11, u64::MAX] {
        assert_eq!(
            seat_count_is_valid(seat_count),
            (2..=10).contains(&seat_count),
            "{seat_count}"
        );
    }
}

#[test]
fn has_enough_players_is_at_least_two() {
    // The Verus contract (#79) pins enough players to
    // exactly at least two eligible seats: fewer leaves no
    // opponent and no blind pair, refused as
    // Error::TooFewPlayers by the deal entry points. These
    // cases pin the same decision at the API they call.
    assert!(!has_enough_players(0));
    assert!(!has_enough_players(1));
    assert!(has_enough_players(2));
    assert!(has_enough_players(3));
    assert!(has_enough_players(10));
    assert!(has_enough_players(u64::MAX));
    // Every decision is exactly the rule restated.
    for eligible_count in [0, 1, 2, 3, 10, u64::MAX] {
        assert_eq!(
            has_enough_players(eligible_count),
            eligible_count >= 2,
            "{eligible_count}"
        );
    }
}

#[test]
fn is_heads_up_is_exactly_two() {
    // The Verus contract (#79) pins heads-up to exactly two
    // eligible seats: the one count where the button posts
    // the small blind and acts first preflop. These cases
    // pin the same decision at the API the Hold'em module
    // calls for blind-seat selection and the first actor.
    assert!(!is_heads_up(0));
    assert!(!is_heads_up(1));
    assert!(is_heads_up(2));
    assert!(!is_heads_up(3));
    assert!(!is_heads_up(10));
    assert!(!is_heads_up(u64::MAX));
    // Every decision is exactly the rule restated.
    for eligible_count in [0, 1, 2, 3, 10, u64::MAX] {
        assert_eq!(
            is_heads_up(eligible_count),
            eligible_count == 2,
            "{eligible_count}"
        );
    }
}

#[test]
fn stacks_match_seats_is_one_entry_per_seat() {
    // The Verus contract (#79) pins a stacks/seats match to
    // exactly one stack entry per seat: a short list leaves a
    // seat's chips unaccounted for and a long one carries
    // chips for a seat that does not exist, both refused as
    // Error::BadStacks by the deal entry points. These cases
    // pin the same decision at the API they call.
    assert!(stacks_match_seats(2, 2));
    assert!(stacks_match_seats(10, 10));
    assert!(!stacks_match_seats(0, 2));
    assert!(!stacks_match_seats(1, 2));
    assert!(!stacks_match_seats(3, 2));
    assert!(!stacks_match_seats(9, 10));
    assert!(!stacks_match_seats(11, 10));
    assert!(!stacks_match_seats(u64::MAX, 10));
    // Every decision is exactly the rule restated.
    for (stack_count, seat_count) in [
        (0, 2),
        (1, 2),
        (2, 2),
        (3, 2),
        (9, 10),
        (10, 10),
        (11, 10),
        (u64::MAX, 10),
    ] {
        assert_eq!(
            stacks_match_seats(stack_count, seat_count),
            stack_count == seat_count,
            "{stack_count} vs {seat_count}"
        );
    }
}

#[test]
fn seat_is_all_in_is_exactly_an_empty_stack() {
    // The Verus contract (#79) pins all-in to exactly no
    // chips remaining behind: after a call or wager, an
    // empty stack is the model's `isAllIn` (a wager to
    // `maxTarget`, or a call that put the whole stack in).
    // These cases pin the same decision at the API the
    // Hold'em Called/Wagered event flags call.
    assert!(seat_is_all_in(0));
    assert!(!seat_is_all_in(1));
    assert!(!seat_is_all_in(2));
    assert!(!seat_is_all_in(100));
    assert!(!seat_is_all_in(u64::MAX));
    // Every decision is exactly the rule restated.
    for stack in [0, 1, 2, 100, u64::MAX] {
        assert_eq!(seat_is_all_in(stack), stack == 0, "{stack}");
    }
}

#[test]
fn seat_is_eligible_is_exactly_holding_chips() {
    // The Verus contract (#79) pins eligibility to exactly
    // holding chips: an eligible seat (`stack > 0` in
    // docs/rules/holdem.md) is dealt in and can hold the
    // button, while a chipless seat sits out. These cases
    // pin the same decision at the API the Hold'em deal
    // entries call.
    assert!(!seat_is_eligible(0));
    assert!(seat_is_eligible(1));
    assert!(seat_is_eligible(2));
    assert!(seat_is_eligible(100));
    assert!(seat_is_eligible(u64::MAX));
    // Every decision is exactly the rule restated, and the
    // complement of the all-in predicate on the same stack.
    for stack in [0, 1, 2, 100, u64::MAX] {
        assert_eq!(seat_is_eligible(stack), stack > 0, "{stack}");
        assert_eq!(seat_is_eligible(stack), !seat_is_all_in(stack), "{stack}");
    }
}

#[test]
fn seat_holds_turn_is_exactly_the_recorded_turn() {
    // The Verus contract (#79) pins turn ownership to exactly
    // the recorded turn naming the seat: the model's
    // `p = turn` guard shared by Check/Call/Fold/WagerTo
    // (`spec/HoldemBetting.tla`). A missing turn belongs to
    // no seat. These cases pin the same decision at the API
    // the Hold'em legal-options and action entries call.
    assert!(seat_holds_turn(Some(1), 1));
    assert!(seat_holds_turn(Some(10), 10));
    assert!(!seat_holds_turn(Some(1), 2));
    assert!(!seat_holds_turn(Some(2), 1));
    assert!(!seat_holds_turn(None, 1));
    assert!(!seat_holds_turn(None, 0));
    // Every decision is exactly the rule restated.
    for turn in [None, Some(0), Some(1), Some(2), Some(10), Some(u64::MAX)] {
        for seat in [0, 1, 2, 10, u64::MAX] {
            assert_eq!(
                seat_holds_turn(turn, seat),
                turn == Some(seat),
                "{turn:?} {seat}"
            );
        }
    }
}

#[test]
fn pot_holds_chips_is_exactly_a_positive_amount() {
    // The Verus contract (#79) pins holds-chips to exactly a
    // positive amount: a pot holding chips must be paid out
    // (the model's `LayerConservation`), a zero pot drops
    // nothing, and a zero credit is omitted from the totals.
    // These cases pin the same decision at the API the
    // Hold'em credits payout calls.
    assert!(!pot_holds_chips(0));
    assert!(pot_holds_chips(1));
    assert!(pot_holds_chips(2));
    assert!(pot_holds_chips(100));
    assert!(pot_holds_chips(u64::MAX));
    // Every decision is exactly the rule restated.
    for amount in [0, 1, 2, 100, u64::MAX] {
        assert_eq!(pot_holds_chips(amount), amount > 0, "{amount}");
    }
}

#[test]
fn all_in_is_call_is_exactly_a_target_not_exceeding_the_current_bet() {
    // The Verus contract (#79) pins all-in-is-call to exactly
    // an all-in target not exceeding the current bet: at or
    // below it the all-in matches what is owed (possibly
    // short), above it the all-in is a wager. These cases pin
    // the same decision at the API the Hold'em all-in path
    // calls.
    assert!(all_in_is_call(0, 0));
    assert!(all_in_is_call(0, 100));
    assert!(all_in_is_call(50, 100));
    assert!(all_in_is_call(100, 100));
    assert!(!all_in_is_call(101, 100));
    assert!(!all_in_is_call(100, 0));
    assert!(all_in_is_call(u64::MAX, u64::MAX));
    assert!(!all_in_is_call(u64::MAX, u64::MAX - 1));
    // Every decision is exactly the rule restated.
    for (target, current_bet) in [
        (0, 0),
        (0, 100),
        (50, 100),
        (100, 100),
        (101, 100),
        (100, 0),
        (u64::MAX, u64::MAX),
        (u64::MAX, u64::MAX - 1),
    ] {
        assert_eq!(
            all_in_is_call(target, current_bet),
            target <= current_bet,
            "{target} {current_bet}"
        );
    }
}

#[test]
fn seat_is_other_is_exactly_a_distinct_seat() {
    // The Verus contract (#79) pins other-seat to exactly
    // distinct seat numbers: the acting seat never counts as
    // the other contender who could call a wager (the model's
    // `q # p` guard), and the heads-up big blind is the
    // eligible seat that is not the button. These cases pin
    // the same decision at the API the Hold'em module calls.
    assert!(!seat_is_other(1, 1));
    assert!(seat_is_other(2, 1));
    assert!(seat_is_other(1, 2));
    assert!(!seat_is_other(10, 10));
    assert!(seat_is_other(10, 1));
    assert!(!seat_is_other(0, 0));
    assert!(seat_is_other(0, 1));
    assert!(!seat_is_other(u64::MAX, u64::MAX));
    assert!(seat_is_other(u64::MAX, u64::MAX - 1));
    // Every decision is exactly the rule restated.
    for (other, seat) in [
        (1, 1),
        (2, 1),
        (1, 2),
        (10, 10),
        (10, 1),
        (0, 0),
        (0, 1),
        (u64::MAX, u64::MAX),
        (u64::MAX, u64::MAX - 1),
    ] {
        assert_eq!(seat_is_other(other, seat), other != seat, "{other} {seat}");
    }
}

#[test]
fn seat_number_is_valid_is_exactly_a_positive_seat() {
    // The Verus contract (#79) pins payee-seat validity to
    // exactly a positive seat number: seats are 1-based (the
    // model's `ActiveSeats == 1..nSeats`), so Seat(0) is not a
    // seat in any hand and credits refuses it as a refund seat
    // or a winner. These cases pin the same decision at the
    // API the Hold'em module calls.
    assert!(!seat_number_is_valid(0));
    assert!(seat_number_is_valid(1));
    assert!(seat_number_is_valid(2));
    assert!(seat_number_is_valid(10));
    assert!(seat_number_is_valid(u64::MAX));
    // Every decision is exactly the rule restated.
    for seat in [0, 1, 2, 10, u64::MAX] {
        assert_eq!(seat_number_is_valid(seat), seat > 0, "{seat}");
    }
}

#[test]
fn uncalled_scan_step_folds_each_bet_into_the_running_triple() {
    // The Verus contract (#79) pins the scan step to exactly
    // the model's `UncalledInfo` update: a bet above the
    // running top takes it outright (old top demoted to
    // second, tie cleared, new owner flagged), a matching bet
    // ties the top, and a bet below the top only raises the
    // second-highest. These cases pin the same step at the API
    // the Hold'em module calls.
    // First positive bet takes the top from the empty scan.
    assert_eq!(uncalled_scan_step(0, 0, false, 100), (100, 0, false, true));
    // A higher bet demotes the old top to second.
    assert_eq!(
        uncalled_scan_step(100, 40, false, 250),
        (250, 100, false, true)
    );
    // A higher bet also clears an earlier tie.
    assert_eq!(
        uncalled_scan_step(100, 40, true, 250),
        (250, 100, false, true)
    );
    // A matching bet ties the top; second is untouched.
    assert_eq!(
        uncalled_scan_step(100, 40, false, 100),
        (100, 40, true, false)
    );
    // A zero bet against the empty scan ties the zero top, so
    // no owner is ever flagged for it.
    assert_eq!(uncalled_scan_step(0, 0, false, 0), (0, 0, true, false));
    // A bet below the top raises the second-highest only.
    assert_eq!(
        uncalled_scan_step(100, 40, false, 60),
        (100, 60, false, false)
    );
    assert_eq!(
        uncalled_scan_step(100, 40, true, 60),
        (100, 60, true, false)
    );
    // A bet at or below the second-highest changes nothing.
    assert_eq!(
        uncalled_scan_step(100, 40, false, 40),
        (100, 40, false, false)
    );
    assert_eq!(
        uncalled_scan_step(100, 40, false, 0),
        (100, 40, false, false)
    );
    // Extremes stay exact.
    assert_eq!(
        uncalled_scan_step(u64::MAX - 1, 0, false, u64::MAX),
        (u64::MAX, u64::MAX - 1, false, true)
    );
    assert_eq!(
        uncalled_scan_step(u64::MAX, 0, false, u64::MAX),
        (u64::MAX, 0, true, false)
    );
    // Folding a whole street leaves the triple the return
    // decision reads: sole top 250 over second 100 returns 150,
    // while a tied top returns nothing.
    let (mut top, mut second, mut tied) = (0, 0, false);
    for bet in [100, 250, 60] {
        let step = uncalled_scan_step(top, second, tied, bet);
        (top, second, tied) = (step.0, step.1, step.2);
    }
    assert_eq!((top, second, tied), (250, 100, false));
    assert_eq!(uncalled_excess_amount(top, second, tied), Some(150));
    let step = uncalled_scan_step(top, second, tied, 250);
    assert_eq!(uncalled_excess_amount(step.0, step.1, step.2), None);
}

#[test]
fn capped_seat_count_never_exceeds_the_array_capacity() {
    // The Verus contract (#79) pins the cap to exactly the
    // lesser of the recorded count and the capacity: a count
    // within capacity passes through unchanged, and a larger
    // restored or hand-built count caps at the capacity so
    // indexing stays inside the per-seat arrays. These cases
    // pin the same bound at the API the Hold'em module calls
    // (capacity MAX_SEATS = 10 there).
    for seat_count in 0..=10 {
        assert_eq!(
            capped_seat_count(seat_count, 10),
            seat_count,
            "{seat_count}"
        );
    }
    for seat_count in [11, 12, 100, u64::MAX] {
        assert_eq!(capped_seat_count(seat_count, 10), 10, "{seat_count}");
    }
    // The bound is the lesser of the two for any capacity,
    // including a zero capacity and extremes.
    assert_eq!(capped_seat_count(0, 0), 0);
    assert_eq!(capped_seat_count(5, 0), 0);
    assert_eq!(capped_seat_count(0, u64::MAX), 0);
    assert_eq!(capped_seat_count(u64::MAX, u64::MAX), u64::MAX);
    assert_eq!(capped_seat_count(u64::MAX - 1, u64::MAX), u64::MAX - 1);
    for (seat_count, max_seats) in [(2, 6), (6, 6), (9, 6), (10, 9)] {
        assert_eq!(
            capped_seat_count(seat_count, max_seats),
            seat_count.min(max_seats),
            "{seat_count} capped at {max_seats}"
        );
    }
}

#[test]
fn contribution_after_excess_return_floors_at_zero() {
    // The Verus contract (#79) pins the virtual return to
    // exactly the contribution minus the excess when the
    // excess fits — remainder plus returned excess is the
    // whole contribution — and to zero when a restored
    // state's excess exceeds the contribution. These cases
    // pin the same floor at the API the Hold'em mid-hand pot
    // view calls.
    assert_eq!(contribution_after_excess_return(250, 150), 100);
    assert_eq!(contribution_after_excess_return(250, 250), 0);
    assert_eq!(contribution_after_excess_return(250, 0), 250);
    assert_eq!(contribution_after_excess_return(0, 0), 0);
    // Excess above the contribution floors at zero instead
    // of wrapping.
    assert_eq!(contribution_after_excess_return(100, 101), 0);
    assert_eq!(contribution_after_excess_return(0, 1), 0);
    assert_eq!(contribution_after_excess_return(0, u64::MAX), 0);
    // Extremes stay exact when the excess fits.
    assert_eq!(contribution_after_excess_return(u64::MAX, 0), u64::MAX);
    assert_eq!(contribution_after_excess_return(u64::MAX, u64::MAX), 0);
    assert_eq!(contribution_after_excess_return(u64::MAX, u64::MAX - 1), 1);
    for (contribution, excess) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            contribution_after_excess_return(contribution, excess),
            contribution.saturating_sub(excess),
            "{contribution} after returning {excess}"
        );
    }
}

#[test]
fn stack_after_moving_to_pot_debits_exactly_and_refuses_overdraw() {
    // The Verus contract (#79) pins the remaining stack to
    // exactly the stack minus the amount moved when the
    // amount fits — chips left behind plus chips escrowed
    // are the whole stack — and to refusal exactly when the
    // amount exceeds the stack. These cases pin the same
    // debit at the API the Hold'em escrow move calls.
    assert_eq!(stack_after_moving_to_pot(250, 150), Some(100));
    assert_eq!(stack_after_moving_to_pot(250, 250), Some(0));
    assert_eq!(stack_after_moving_to_pot(250, 0), Some(250));
    assert_eq!(stack_after_moving_to_pot(0, 0), Some(0));
    // An amount above the stack is refused instead of
    // wrapping.
    assert_eq!(stack_after_moving_to_pot(100, 101), None);
    assert_eq!(stack_after_moving_to_pot(0, 1), None);
    assert_eq!(stack_after_moving_to_pot(0, u64::MAX), None);
    // Extremes stay exact when the amount fits.
    assert_eq!(stack_after_moving_to_pot(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(stack_after_moving_to_pot(u64::MAX, u64::MAX), Some(0));
    assert_eq!(stack_after_moving_to_pot(u64::MAX, u64::MAX - 1), Some(1));
    for (stack, amount) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            stack_after_moving_to_pot(stack, amount),
            stack.checked_sub(amount),
            "{stack} after moving {amount} to the pot"
        );
    }
}

#[test]
fn street_bet_after_moving_to_pot_credits_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the new street bet to
    // exactly the old street bet plus the amount moved when
    // that sum fits — the credit adds precisely the chips the
    // stack debit escrowed — and to refusal exactly when the
    // sum overflows. These cases pin the same credit at the
    // API the Hold'em escrow move calls.
    assert_eq!(street_bet_after_moving_to_pot(100, 150), Some(250));
    assert_eq!(street_bet_after_moving_to_pot(250, 0), Some(250));
    assert_eq!(street_bet_after_moving_to_pot(0, 250), Some(250));
    assert_eq!(street_bet_after_moving_to_pot(0, 0), Some(0));
    // A sum above u64::MAX is refused instead of wrapping.
    assert_eq!(street_bet_after_moving_to_pot(u64::MAX, 1), None);
    assert_eq!(street_bet_after_moving_to_pot(1, u64::MAX), None);
    assert_eq!(street_bet_after_moving_to_pot(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(street_bet_after_moving_to_pot(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(street_bet_after_moving_to_pot(0, u64::MAX), Some(u64::MAX));
    assert_eq!(
        street_bet_after_moving_to_pot(u64::MAX - 1, 1),
        Some(u64::MAX)
    );
    for (street_bet, amount) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            street_bet_after_moving_to_pot(street_bet, amount),
            street_bet.checked_add(amount),
            "{street_bet} after moving {amount} to the pot"
        );
    }
}

#[test]
fn contribution_after_moving_to_pot_credits_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the new contribution to
    // exactly the old contribution plus the amount moved when
    // that sum fits — the credit adds precisely the chips the
    // stack debit escrowed — and to refusal exactly when the
    // sum overflows. These cases pin the same credit at the
    // API the Hold'em escrow move calls.
    assert_eq!(contribution_after_moving_to_pot(100, 150), Some(250));
    assert_eq!(contribution_after_moving_to_pot(250, 0), Some(250));
    assert_eq!(contribution_after_moving_to_pot(0, 250), Some(250));
    assert_eq!(contribution_after_moving_to_pot(0, 0), Some(0));
    // A sum above u64::MAX is refused instead of wrapping.
    assert_eq!(contribution_after_moving_to_pot(u64::MAX, 1), None);
    assert_eq!(contribution_after_moving_to_pot(1, u64::MAX), None);
    assert_eq!(contribution_after_moving_to_pot(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(
        contribution_after_moving_to_pot(u64::MAX, 0),
        Some(u64::MAX)
    );
    assert_eq!(
        contribution_after_moving_to_pot(0, u64::MAX),
        Some(u64::MAX)
    );
    assert_eq!(
        contribution_after_moving_to_pot(u64::MAX - 1, 1),
        Some(u64::MAX)
    );
    for (contribution, amount) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            contribution_after_moving_to_pot(contribution, amount),
            contribution.checked_add(amount),
            "{contribution} after moving {amount} to the pot"
        );
    }
}

#[test]
fn stack_after_excess_return_credits_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the new stack to exactly
    // the old stack plus the excess returned when that sum
    // fits — the credit returns precisely the chips the
    // excess debit removes from the contribution — and to
    // refusal exactly when the sum overflows. These cases pin
    // the same credit at the API the Hold'em street close
    // calls.
    assert_eq!(stack_after_excess_return(100, 50), Some(150));
    assert_eq!(stack_after_excess_return(150, 0), Some(150));
    assert_eq!(stack_after_excess_return(0, 50), Some(50));
    assert_eq!(stack_after_excess_return(0, 0), Some(0));
    // A sum above u64::MAX is refused instead of wrapping.
    assert_eq!(stack_after_excess_return(u64::MAX, 1), None);
    assert_eq!(stack_after_excess_return(1, u64::MAX), None);
    assert_eq!(stack_after_excess_return(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(stack_after_excess_return(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(stack_after_excess_return(0, u64::MAX), Some(u64::MAX));
    assert_eq!(stack_after_excess_return(u64::MAX - 1, 1), Some(u64::MAX));
    for (stack, excess) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            stack_after_excess_return(stack, excess),
            stack.checked_add(excess),
            "{stack} after excess return of {excess}"
        );
    }
}

#[test]
fn contribution_after_excess_debit_debits_exactly_and_refuses_overdraw() {
    // The Verus contract (#79) pins the new contribution to
    // exactly the old contribution minus the excess returned
    // when the excess fits — the debit removes precisely the
    // chips the stack credit returns — and to refusal exactly
    // when the excess exceeds the contribution. These cases
    // pin the same debit at the API the Hold'em street close
    // calls.
    assert_eq!(contribution_after_excess_debit(250, 150), Some(100));
    assert_eq!(contribution_after_excess_debit(250, 250), Some(0));
    assert_eq!(contribution_after_excess_debit(250, 0), Some(250));
    assert_eq!(contribution_after_excess_debit(0, 0), Some(0));
    // An excess above the contribution is refused instead of
    // wrapping (unlike the saturating virtual return).
    assert_eq!(contribution_after_excess_debit(100, 101), None);
    assert_eq!(contribution_after_excess_debit(0, 1), None);
    assert_eq!(contribution_after_excess_debit(0, u64::MAX), None);
    // Extremes stay exact when the excess fits.
    assert_eq!(contribution_after_excess_debit(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(contribution_after_excess_debit(u64::MAX, u64::MAX), Some(0));
    assert_eq!(
        contribution_after_excess_debit(u64::MAX, u64::MAX - 1),
        Some(1)
    );
    for (contribution, excess) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            contribution_after_excess_debit(contribution, excess),
            contribution.checked_sub(excess),
            "{contribution} after excess debit of {excess}"
        );
    }
}

#[test]
fn stack_after_fold_win_credits_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the new stack to exactly
    // the old stack plus the whole pot when that sum fits —
    // the credit pays precisely the chips the contributions
    // held — and to refusal exactly when the sum overflows
    // `u64`. These cases pin the same credit at the API the
    // Hold'em fold-win settlement calls.
    assert_eq!(stack_after_fold_win(90, 30), Some(120));
    assert_eq!(stack_after_fold_win(90, 0), Some(90));
    assert_eq!(stack_after_fold_win(0, 30), Some(30));
    assert_eq!(stack_after_fold_win(0, 0), Some(0));
    // A sum above `u64::MAX` is refused instead of wrapping.
    assert_eq!(stack_after_fold_win(u64::MAX, 1), None);
    assert_eq!(stack_after_fold_win(1, u64::MAX), None);
    assert_eq!(stack_after_fold_win(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(stack_after_fold_win(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(stack_after_fold_win(0, u64::MAX), Some(u64::MAX));
    assert_eq!(stack_after_fold_win(u64::MAX - 1, 1), Some(u64::MAX));
    for (stack, pot) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            stack_after_fold_win(stack, pot),
            stack.checked_add(pot),
            "{stack} after fold win of {pot}"
        );
    }
}

#[test]
fn stack_after_showdown_award_credits_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the new stack to exactly
    // the old stack plus the award when that sum fits — the
    // credit pays precisely the seat's share of the pots —
    // and to refusal exactly when the sum overflows `u64`.
    // These cases pin the same credit at the API the Hold'em
    // showdown settlement calls.
    assert_eq!(stack_after_showdown_award(90, 30), Some(120));
    assert_eq!(stack_after_showdown_award(90, 0), Some(90));
    assert_eq!(stack_after_showdown_award(0, 30), Some(30));
    assert_eq!(stack_after_showdown_award(0, 0), Some(0));
    // A sum above `u64::MAX` is refused instead of wrapping.
    assert_eq!(stack_after_showdown_award(u64::MAX, 1), None);
    assert_eq!(stack_after_showdown_award(1, u64::MAX), None);
    assert_eq!(stack_after_showdown_award(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(stack_after_showdown_award(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(stack_after_showdown_award(0, u64::MAX), Some(u64::MAX));
    assert_eq!(stack_after_showdown_award(u64::MAX - 1, 1), Some(u64::MAX));
    for (stack, award) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            stack_after_showdown_award(stack, award),
            stack.checked_add(award),
            "{stack} after showdown award of {award}"
        );
    }
}

#[test]
fn fold_win_pot_after_contribution_accumulates_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the running fold-win pot
    // total to exactly the previous total plus this seat's
    // contribution when that sum fits — the accumulated pot
    // holds precisely the chips the contributions escrowed —
    // and to refusal exactly when the sum overflows `u64`.
    // These cases pin the same accumulation at the API the
    // Hold'em fold-win settlement calls.
    assert_eq!(fold_win_pot_after_contribution(90, 30), Some(120));
    assert_eq!(fold_win_pot_after_contribution(90, 0), Some(90));
    assert_eq!(fold_win_pot_after_contribution(0, 30), Some(30));
    assert_eq!(fold_win_pot_after_contribution(0, 0), Some(0));
    // A sum above `u64::MAX` is refused instead of wrapping.
    assert_eq!(fold_win_pot_after_contribution(u64::MAX, 1), None);
    assert_eq!(fold_win_pot_after_contribution(1, u64::MAX), None);
    assert_eq!(fold_win_pot_after_contribution(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(fold_win_pot_after_contribution(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(fold_win_pot_after_contribution(0, u64::MAX), Some(u64::MAX));
    assert_eq!(
        fold_win_pot_after_contribution(u64::MAX - 1, 1),
        Some(u64::MAX)
    );
    for (total_so_far, contribution) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            fold_win_pot_after_contribution(total_so_far, contribution),
            total_so_far.checked_add(contribution),
            "{total_so_far} after contribution of {contribution}"
        );
    }
}

#[test]
fn conserved_total_after_chips_accumulates_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the running conserved
    // total to exactly the previous total plus this stack or
    // contribution amount when that sum fits — the accumulated
    // total holds precisely the chips the stacks and
    // contributions hold — and to refusal exactly when the sum
    // overflows `u64`, so a non-conserved restored state can
    // never wrap into looking conserved. These cases pin the
    // same accumulation at the API the Hold'em live-turn guard
    // calls before `chips_conserved`.
    assert_eq!(conserved_total_after_chips(90, 30), Some(120));
    assert_eq!(conserved_total_after_chips(90, 0), Some(90));
    assert_eq!(conserved_total_after_chips(0, 30), Some(30));
    assert_eq!(conserved_total_after_chips(0, 0), Some(0));
    // A sum above `u64::MAX` is refused instead of wrapping.
    assert_eq!(conserved_total_after_chips(u64::MAX, 1), None);
    assert_eq!(conserved_total_after_chips(1, u64::MAX), None);
    assert_eq!(conserved_total_after_chips(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(conserved_total_after_chips(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(conserved_total_after_chips(0, u64::MAX), Some(u64::MAX));
    assert_eq!(conserved_total_after_chips(u64::MAX - 1, 1), Some(u64::MAX));
    for (total_so_far, chips) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            conserved_total_after_chips(total_so_far, chips),
            total_so_far.checked_add(chips),
            "{total_so_far} after chips of {chips}"
        );
    }
}

#[test]
fn issued_total_after_stack_accumulates_exactly_and_refuses_overflow() {
    // The Verus contract (#79) pins the running issued total
    // to exactly the previous total plus this starting stack
    // when that sum fits — the accumulated total holds
    // precisely the chips the deal issued — and to refusal
    // exactly when the sum overflows `u64`, so an over-issued
    // deal can never wrap into a smaller issued total. These
    // cases pin the same accumulation at the API the Hold'em
    // deal calls for each starting stack.
    assert_eq!(issued_total_after_stack(90, 30), Some(120));
    assert_eq!(issued_total_after_stack(90, 0), Some(90));
    assert_eq!(issued_total_after_stack(0, 30), Some(30));
    assert_eq!(issued_total_after_stack(0, 0), Some(0));
    // A sum above `u64::MAX` is refused instead of wrapping.
    assert_eq!(issued_total_after_stack(u64::MAX, 1), None);
    assert_eq!(issued_total_after_stack(1, u64::MAX), None);
    assert_eq!(issued_total_after_stack(u64::MAX, u64::MAX), None);
    // Extremes stay exact when the sum fits.
    assert_eq!(issued_total_after_stack(u64::MAX, 0), Some(u64::MAX));
    assert_eq!(issued_total_after_stack(0, u64::MAX), Some(u64::MAX));
    assert_eq!(issued_total_after_stack(u64::MAX - 1, 1), Some(u64::MAX));
    for (total_so_far, stack) in [(1, 1), (2, 1), (6, 9), (10, 9), (100, 40)] {
        assert_eq!(
            issued_total_after_stack(total_so_far, stack),
            total_so_far.checked_add(stack),
            "{total_so_far} after stack of {stack}"
        );
    }
}

#[test]
fn board_card_count_deals_three_on_the_flop_and_one_elsewhere() {
    // The Verus contract (#79) pins the board card count to
    // exactly three on the flop and exactly one on any other
    // street, so the board totals five cards across the flop,
    // turn, and river. These cases pin the same count at the
    // API the Hold'em module calls in `deal_board`.
    assert_eq!(board_card_count(true), 3);
    assert_eq!(board_card_count(false), 1);
    // The three board streets deal exactly the five-card board
    // showdown evaluation reads.
    assert_eq!(
        board_card_count(true) + board_card_count(false) + board_card_count(false),
        5
    );
}

#[test]
fn hole_card_count_deals_exactly_two_per_active_seat() {
    // The Verus contract (#79) pins the hole card count to
    // exactly two private cards per active seat. These cases
    // pin the same count at the API the Hold'em module calls
    // for the dealing rounds in `deal_with_button`.
    assert_eq!(hole_card_count(), 2);
    // Together with the five board cards, each active seat's
    // two hole cards make the seven cards showdown evaluation
    // picks its best five from.
    assert_eq!(
        hole_card_count()
            + board_card_count(true)
            + board_card_count(false)
            + board_card_count(false),
        7
    );
}

#[test]
fn burn_card_count_burns_exactly_one_per_board_street() {
    // The Verus contract (#79) pins the burn card count to
    // exactly one card before the board cards on each board
    // street. These cases pin the same count at the API the
    // Hold'em module calls for the burn draws in `deal_board`.
    assert_eq!(burn_card_count(), 1);
    // The three board streets burn exactly three cards in
    // total, beside the five board cards they precede.
    assert_eq!(burn_card_count() * 3, 3);
    assert_eq!(
        burn_card_count() * 3
            + board_card_count(true)
            + board_card_count(false)
            + board_card_count(false),
        8
    );
}

#[test]
fn board_is_complete_requires_exactly_five_board_cards() {
    // The Verus contract (#79) pins board completeness to
    // exactly five community cards. These cases pin the same
    // predicate at the API the Hold'em module calls in
    // `showdown` before evaluating.
    assert!(board_is_complete(5));
    // Every short board refuses: preflop through the turn.
    for total in [0, 1, 2, 3, 4] {
        assert!(!board_is_complete(total), "{total} board cards");
    }
    // So does every over-dealt board, extremes included.
    for total in [6, 7, 52, u64::MAX] {
        assert!(!board_is_complete(total), "{total} board cards");
    }
    // The three board streets deal exactly the complete board.
    assert!(board_is_complete(
        board_card_count(true) + board_card_count(false) + board_card_count(false)
    ));
}

#[test]
fn hole_hand_is_complete_requires_exactly_two_hole_cards() {
    // The Verus contract (#79) pins hole-hand completeness to
    // exactly two hole cards. These cases pin the same
    // predicate at the API the Hold'em module calls in
    // `showdown` for each contender before evaluating.
    assert!(hole_hand_is_complete(2));
    // Every short hand refuses.
    for total in [0, 1] {
        assert!(!hole_hand_is_complete(total), "{total} hole cards");
    }
    // So does every over-dealt hand, extremes included.
    for total in [3, 4, 52, u64::MAX] {
        assert!(!hole_hand_is_complete(total), "{total} hole cards");
    }
    // The deal gives each active seat exactly a complete hand.
    assert!(hole_hand_is_complete(hole_card_count()));
}

#[test]
fn show_order_is_complete_requires_every_contender_ordered() {
    // The Verus contract (#79) pins show-order completeness to
    // exactly one ordered seat per contender. These cases pin
    // the same predicate at the API the Hold'em module calls in
    // `show_order` for the clockwise scan.
    for contenders in [0, 1, 2, 6, 9, 10] {
        assert!(
            show_order_is_complete(contenders, contenders),
            "{contenders} contenders ordered"
        );
    }
    // Every short order refuses: a contender is still unasked.
    for (ordered, contenders) in [(0, 1), (0, 2), (1, 2), (2, 6), (9, 10), (10, u64::MAX)] {
        assert!(
            !show_order_is_complete(ordered, contenders),
            "{ordered} of {contenders} ordered"
        );
    }
    // So does every over-long order, extremes included.
    for (ordered, contenders) in [(1, 0), (3, 2), (11, 10), (u64::MAX, 10)] {
        assert!(
            !show_order_is_complete(ordered, contenders),
            "{ordered} of {contenders} ordered"
        );
    }
}

#[test]
fn has_ranked_contender_requires_at_least_one_ranked() {
    // The Verus contract (#79) pins a rankable showdown to
    // exactly at least one ranked contender. These cases pin
    // the same predicate at the API the Hold'em module calls
    // in `evaluate_showdown` for the empty-result return.
    assert!(!has_ranked_contender(0));
    for ranked in [1, 2, 6, 9, 10, u64::MAX] {
        assert!(has_ranked_contender(ranked), "{ranked} ranked");
    }
    // One ranked contender is rankable even though it is not
    // enough players to deal a hand.
    assert!(has_ranked_contender(1) && !has_enough_players(1));
}

#[test]
fn has_eligible_contender_requires_at_least_one_eligible() {
    // The Verus contract (#79) pins a winnable pot layer to
    // exactly at least one eligible contender. These cases pin
    // the same predicate at the API the Hold'em module calls
    // in `finish_layer` for the no-eligible fallback refund.
    assert!(!has_eligible_contender(0));
    for eligible in [1, 2, 6, 9, 10, u64::MAX] {
        assert!(has_eligible_contender(eligible), "{eligible} eligible");
    }
    // One eligible contender can win the layer even though a
    // lone contributor would make it a refund layer instead.
    assert!(has_eligible_contender(1) && is_refund_layer(1));
}

#[test]
fn has_winner_requires_at_least_one_winner() {
    // The Verus contract (#79) pins a payable pot to exactly
    // at least one tied winner. These cases pin the same
    // predicate at the API the Hold'em module calls in
    // `credits` for the refund-with-winners and no-winners
    // refusals.
    assert!(!has_winner(0));
    for winners in [1, 2, 6, 9, 10, u64::MAX] {
        assert!(has_winner(winners), "{winners} winners");
    }
    // One winner takes the whole pot: the split divisor is
    // that single winner, counted by `count_winner`.
    assert!(has_winner(1) && count_winner(0) == Some(1));
}

#[test]
fn has_run_contributor_requires_at_least_one_contributor() {
    // The Verus contract (#79) pins an open merged pot run
    // to exactly at least one recorded contributor. These
    // cases pin the same predicate at the API the Hold'em
    // module calls in `decompose` for the merge guard and
    // both run-flush decisions.
    assert!(!has_run_contributor(0));
    for contributors in [1, 2, 6, 9, 10, u64::MAX] {
        assert!(
            has_run_contributor(contributors),
            "{contributors} contributors"
        );
    }
    // A lone contributor is still an open run; it flushes
    // as a refund layer rather than vanishing.
    assert!(has_run_contributor(1) && is_refund_layer(1));
}

#[test]
fn has_contribution_level_requires_at_least_one_level() {
    // The Verus contract (#79) pins a non-empty pot
    // decomposition to exactly at least one distinct
    // positive contribution level. These cases pin the same
    // predicate at the API the Hold'em module calls in
    // `decompose` for the all-zero early return.
    assert!(!has_contribution_level(0));
    for levels in [1, 2, 6, 9, 10, u64::MAX] {
        assert!(has_contribution_level(levels), "{levels} levels");
    }
    // A single level is a real layer to build: it is kept by
    // `is_new_level` as the first positive level, while a
    // zero contribution never becomes a level at all.
    assert!(has_contribution_level(1) && is_new_level(1, None));
    assert!(!is_new_level(0, None));
}

#[test]
fn blinds_are_valid_requires_positive_ordered_blinds() {
    // The Verus contract (#79) pins dealable blinds to
    // exactly `0 < small_blind <= big_blind`. These cases
    // pin the same predicate at the API the Hold'em module
    // calls in `Config::validate` for the deal-time refusal.
    assert!(!blinds_are_valid(0, 0));
    assert!(!blinds_are_valid(0, 2));
    assert!(!blinds_are_valid(3, 2));
    assert!(!blinds_are_valid(u64::MAX, 1));
    for (small_blind, big_blind) in [
        (1, 1),
        (1, 2),
        (25, 50),
        (1, u64::MAX),
        (u64::MAX, u64::MAX),
    ] {
        assert!(
            blinds_are_valid(small_blind, big_blind),
            "{small_blind}/{big_blind} blinds"
        );
    }
    // Dealable blinds are exactly the ordering the dealt
    // hand's `blind_raise_consistent` assumes: with the
    // last full raise at the big blind, consistency holds
    // exactly for the valid pairs above.
    assert!(blinds_are_valid(1, 2) && blind_raise_consistent(1, 2, 2, 2));
    assert!(!blind_raise_consistent(0, 2, 2, 2));
    assert!(!blind_raise_consistent(3, 2, 2, 3));
}

#[test]
fn starting_stack_is_valid_requires_at_least_one_chip() {
    // The Verus contract (#79) pins a dealable starting
    // stack to exactly at least one chip. These cases pin
    // the same predicate at the API the Hold'em module
    // calls in `Config::validate` for the deal-time refusal.
    assert!(!starting_stack_is_valid(0));
    for stack in [1, 2, 100, u64::MAX] {
        assert!(starting_stack_is_valid(stack), "{stack} chips");
    }
    // A valid starting stack issues real chips: folding it
    // into the issued total moves the total by exactly the
    // stack, while a zero stack would issue nothing.
    assert!(starting_stack_is_valid(100) && issued_total_after_stack(0, 100) == Some(100));
    assert_eq!(issued_total_after_stack(0, 0), Some(0));
}

#[test]
fn seat_is_duplicate_requires_a_prior_occurrence() {
    // The Verus contract (#79) pins a duplicate seat to
    // exactly at least one prior occurrence in the same
    // list. These cases pin the same predicate at the API
    // the Hold'em module calls for its duplicate checks in
    // `credits`, `blind_seats`, and showdown ranking.
    assert!(!seat_is_duplicate(0));
    for prior in [1, 2, 9, u64::MAX] {
        assert!(seat_is_duplicate(prior), "{prior} prior occurrences");
    }
    // A duplicate is a repeat of a real seat, never a
    // distinct one: the first occurrence of seat 3 is no
    // duplicate, its repeat is, and seat 4 beside it stays
    // the distinct seat `seat_is_other` pins.
    assert!(!seat_is_duplicate(0) && seat_is_other(4, 3));
    assert!(seat_is_duplicate(1) && !seat_is_other(3, 3));
}

#[test]
fn seat_is_after_button_requires_a_greater_seat_number() {
    // The Verus contract (#79) pins after-the-button to
    // exactly a seat number greater than the button's.
    // These cases pin the same predicate at the API the
    // Hold'em module calls for its deal-order rotation
    // start.
    for button in [0, 1, 5, 9] {
        assert!(
            !seat_is_after_button(button, button),
            "button {button} is never after itself"
        );
        assert!(
            seat_is_after_button(button + 1, button),
            "seat {} follows button {button}",
            button + 1
        );
        if button > 0 {
            assert!(
                !seat_is_after_button(button - 1, button),
                "seat {} precedes button {button}",
                button - 1
            );
        }
    }
    assert!(seat_is_after_button(u64::MAX, 0));
    assert!(!seat_is_after_button(0, u64::MAX));
    // The first seat clockwise from the button is a
    // distinct seat, never the button: after-the-button
    // implies the distinctness `seat_is_other` pins, while
    // a distinct seat before the button is not after it.
    assert!(seat_is_after_button(4, 3) && seat_is_other(4, 3));
    assert!(!seat_is_after_button(2, 3) && seat_is_other(2, 3));
}

#[test]
fn winner_is_eligible_requires_an_eligible_occurrence() {
    // The Verus contract (#79) pins winner eligibility to
    // exactly at least one occurrence in the pot's
    // eligible set. These cases pin the same predicate at
    // the API the Hold'em module calls for its
    // ineligible-winner refusal in `credits`.
    assert!(!winner_is_eligible(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            winner_is_eligible(occurrences),
            "{occurrences} eligible occurrences"
        );
    }
    // Eligibility is membership, not duplication: a winner
    // listed once in the eligible set is payable and is
    // no duplicate, while a seat absent from it is
    // refused however distinct it is from the winners.
    assert!(winner_is_eligible(1) && !seat_is_duplicate(0));
    assert!(!winner_is_eligible(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_listed_contender_requires_a_contender_occurrence() {
    // The Verus contract (#79) pins listed-contender
    // membership to exactly at least one occurrence in
    // the contender list. These cases pin the same
    // predicate at the API the Hold'em module calls for
    // its contender-membership checks in showdown (the
    // show-order scan, the river-aggressor first-shower,
    // and the first-contender clockwise search).
    assert!(!seat_is_listed_contender(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_listed_contender(occurrences),
            "{occurrences} contender occurrences"
        );
    }
    // Listed membership is not the not-folded half: a
    // seat listed once among the contenders is in the
    // show order and is no duplicate, while a seat
    // absent from the list is skipped however distinct
    // it is from the contenders.
    assert!(seat_is_listed_contender(1) && !seat_is_duplicate(0));
    assert!(!seat_is_listed_contender(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_candidate_requires_a_candidate_occurrence() {
    // The Verus contract (#79) pins candidate membership
    // to exactly at least one occurrence in the
    // candidate list. These cases pin the same predicate
    // at the API the Hold'em module calls for its
    // clockwise next-turn search among the needs-action
    // candidates.
    assert!(!seat_is_candidate(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_candidate(occurrences),
            "{occurrences} candidate occurrences"
        );
    }
    // Candidate membership is not the listed-contender
    // half: a seat listed once among the candidates
    // takes the turn and is no duplicate, while a seat
    // absent from the list is skipped however distinct
    // it is from the candidates.
    assert!(seat_is_candidate(1) && !seat_is_duplicate(0));
    assert!(!seat_is_candidate(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_shown_requires_a_shown_occurrence() {
    // The Verus contract (#79) pins shown membership
    // to exactly at least one occurrence in the
    // shown list. These cases pin the same predicate
    // at the API the Hold'em module calls for its
    // rule-authorized reveal check in card_visible.
    assert!(!seat_is_shown(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_shown(occurrences),
            "{occurrences} shown occurrences"
        );
    }
    // Shown membership is not the listed-contender
    // half: a seat listed once among the shown seats
    // is revealed and is no duplicate, while a seat
    // absent from the list stays hidden however
    // distinct it is from the shown seats.
    assert!(seat_is_shown(1) && !seat_is_duplicate(0));
    assert!(!seat_is_shown(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_mucked_requires_a_mucked_occurrence() {
    // The Verus contract (#79) pins mucked membership
    // to exactly at least one occurrence in the
    // mucked list. These cases pin the same predicate
    // at the API the Hold'em module calls for the
    // negative gate on its rule-authorized reveal
    // check in card_visible.
    assert!(!seat_is_mucked(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_mucked(occurrences),
            "{occurrences} mucked occurrences"
        );
    }
    // Mucked membership is not the shown half: a seat
    // listed once among the mucked seats stays hidden
    // and is no duplicate, while a seat absent from
    // the list is not mucked however distinct it is
    // from the mucked seats.
    assert!(seat_is_mucked(1) && !seat_is_duplicate(0));
    assert!(!seat_is_mucked(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_folded_requires_a_folded_occurrence() {
    // The Verus contract (#79) pins folded membership
    // to exactly at least one occurrence in the
    // folded set. These cases pin the same predicate
    // at the API the Hold'em module calls for the
    // eligibility filter in finish_layer.
    assert!(!seat_is_folded(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_folded(occurrences),
            "{occurrences} folded occurrences"
        );
    }
    // Folded membership is not the contender half: a
    // seat listed once among the folded seats is out
    // of the layer and is no duplicate, while a seat
    // absent from the set stays eligible however
    // distinct it is from the folded seats.
    assert!(seat_is_folded(1) && !seat_is_duplicate(0));
    assert!(!seat_is_folded(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_listed_eligible_requires_an_eligible_occurrence() {
    // The Verus contract (#79) pins listed-eligible
    // membership to exactly at least one occurrence
    // in the eligible list. These cases pin the same
    // predicate at the API the Hold'em module calls
    // for the eligible-seat membership checks in
    // next_in and blind_seats.
    assert!(!seat_is_listed_eligible(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_listed_eligible(occurrences),
            "{occurrences} eligible occurrences"
        );
    }
    // Listed-eligible membership is not the
    // holds-chips half: a seat listed once among the
    // eligible seats may hold the button and is no
    // duplicate, while a seat absent from the list
    // is not eligible however distinct it is from
    // the eligible seats.
    assert!(seat_is_listed_eligible(1) && !seat_is_duplicate(0));
    assert!(!seat_is_listed_eligible(0) && seat_is_other(4, 3));
}

#[test]
fn seat_has_hole_cards_requires_a_hole_card_occurrence() {
    // The Verus contract (#79) pins hole-card
    // presence to exactly at least one occurrence
    // among the hole-card entries. These cases pin
    // the same predicate at the API the Hold'em
    // module calls for the showdown contender drop
    // check in evaluate_showdown.
    assert!(!seat_has_hole_cards(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_has_hole_cards(occurrences),
            "{occurrences} hole-card occurrences"
        );
    }
    // Hole-card presence is not the two-card
    // completeness half: one recorded entry is
    // present however its cards count, while a
    // contender with no entry is absent however
    // distinct it is from the recorded holders.
    assert!(seat_has_hole_cards(1) && !seat_is_duplicate(0));
    assert!(!seat_has_hole_cards(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_ranked_requires_a_ranked_occurrence() {
    // The Verus contract (#79) pins ranked
    // membership to exactly at least one occurrence
    // among the ranked entries. These cases pin the
    // same predicate at the API the Hold'em module
    // calls for the reveal-loop drop check in
    // evaluate_showdown.
    assert!(!seat_is_ranked(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_ranked(occurrences),
            "{occurrences} ranked occurrences"
        );
    }
    // Ranked membership is not the any-ranked half:
    // one ranked entry ranks that seat however many
    // contenders are ranked in total, while a seat
    // with no entry is unranked however distinct it
    // is from the ranked holders.
    assert!(seat_is_ranked(1) && !seat_is_duplicate(0));
    assert!(!seat_is_ranked(0) && seat_is_other(4, 3));
}

#[test]
fn seat_is_contributor_requires_a_contributor_occurrence() {
    // The Verus contract (#79) pins contributor
    // membership to exactly at least one occurrence
    // among the contribution entries. These cases pin
    // the same predicate at the API the Hold'em module
    // calls for the uncalled-excess lookup check in
    // current_pots.
    assert!(!seat_is_contributor(0));
    for occurrences in [1, 2, 9, u64::MAX] {
        assert!(
            seat_is_contributor(occurrences),
            "{occurrences} contributor occurrences"
        );
    }
    // Contributor membership is not the
    // any-contributor half: one contribution entry
    // makes that seat a contributor however many
    // seats contributed in total, while a seat with
    // no entry is not a contributor however distinct
    // it is from the recorded contributors.
    assert!(seat_is_contributor(1) && !seat_is_duplicate(0));
    assert!(!seat_is_contributor(0) && seat_is_other(4, 3));
}

#[test]
fn seat_number_from_index_is_one_based_and_saturating() {
    // The Verus contract (#79) pins the seat number to
    // exactly one past the zero-based index below the
    // ceiling, never seat zero, saturating at the
    // ceiling. These cases pin the same offset at the
    // API the Hold'em module calls for its deal-path
    // seat constructions.
    for (index, seat) in [(0, 1), (1, 2), (8, 9), (9, 10)] {
        assert_eq!(seat_number_from_index(index), seat, "index {index}");
    }
    assert_eq!(seat_number_from_index(u64::MAX - 1), u64::MAX);
    assert_eq!(seat_number_from_index(u64::MAX), u64::MAX);
    // A constructed seat number is a valid seat number
    // exactly within the table: the first index is
    // seat 1, while a saturated index stays past every
    // real seat.
    assert!(seat_number_is_valid(seat_number_from_index(0)));
    assert!(!is_seated(seat_number_from_index(u64::MAX), 10));
}

#[test]
fn seat_index_from_number_is_zero_based_and_never_wraps() {
    // The Verus contract (#79) pins the index to exactly
    // one below the one-based seat number for every real
    // seat, with seat zero mapping to the ceiling instead
    // of wrapping onto a real seat. These cases pin the
    // same offset at the API the Hold'em module calls for
    // its per-seat array indexing.
    for (seat, index) in [(1, 0), (2, 1), (9, 8), (10, 9)] {
        assert_eq!(seat_index_from_number(seat), index, "seat {seat}");
    }
    assert_eq!(seat_index_from_number(u64::MAX), u64::MAX - 1);
    assert_eq!(seat_index_from_number(0), u64::MAX);
    // The two offsets invert each other on every real
    // seat and index within the table, while seat zero
    // stays past every real seat.
    for seat in 1..=10 {
        assert_eq!(seat_number_from_index(seat_index_from_number(seat)), seat);
    }
    for index in 0..10 {
        assert_eq!(seat_index_from_number(seat_number_from_index(index)), index);
    }
    assert!(!is_seated(seat_index_from_number(0), 10));
}

#[test]
fn capped_seat_value_is_exact_within_u8_and_saturates_above() {
    // The Verus contract (#79) pins the cap to exactly the
    // value at or below the u8 ceiling and to the ceiling
    // above it. These cases pin the same cap at the API
    // the Hold'em module calls for its u8 seat conversion.
    for value in [0, 1, 2, 9, 10, 254, 255] {
        assert_eq!(capped_seat_value(value), value, "value {value}");
    }
    for value in [256, 257, 512, u64::MAX] {
        assert_eq!(capped_seat_value(value), 255, "value {value}");
    }
    // A capped oversized value stays past every real seat
    // instead of wrapping onto one, while real seats and
    // counts pass through seated.
    assert!(!is_seated(capped_seat_value(256), 10));
    assert!(is_seated(capped_seat_value(10), 10));
    assert_eq!(
        capped_seat_value(seat_number_from_index(9)),
        seat_number_from_index(9)
    );
}

#[test]
fn drawn_offset_or_first_passes_draw_through_and_falls_back_to_first() {
    // The Verus contract (#79) pins a present draw to
    // exactly that offset and a missing draw to offset
    // zero. These cases pin the same fallback at the API
    // the Hold'em module calls for both entropy-drawn
    // button picks.
    for offset in [0, 1, 2, 8, 9, u64::MAX] {
        assert_eq!(
            drawn_offset_or_first(Some(offset)),
            offset,
            "offset {offset}"
        );
    }
    assert_eq!(drawn_offset_or_first(None), 0);
    // The fallback offset is the first seat once made
    // one-based, while a drawn offset within the table
    // stays seated exactly as drawn.
    assert_eq!(seat_number_from_index(drawn_offset_or_first(None)), 1);
    assert!(is_seated(
        seat_number_from_index(drawn_offset_or_first(Some(9))),
        10
    ));
}

#[test]
fn hand_is_complete_is_exactly_the_complete_phase() {
    // The Verus contract (#79) pins completeness to exactly
    // the complete phase. These cases pin the same answer
    // at the API the Hold'em module calls for its legal-
    // options, apply, is-complete, and reveal-gate phase
    // checks: never complete while betting, always
    // complete once settled.
    assert!(!hand_is_complete(false));
    assert!(hand_is_complete(true));
}

#[test]
fn street_is_river_is_exactly_the_river_street() {
    // The Verus contract (#79) pins river-ness to exactly
    // the river street. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // river-aggressor recording and showdown-vs-advance
    // checks: never the river on an earlier street,
    // always the river once the last board card is out.
    assert!(!street_is_river(false));
    assert!(street_is_river(true));
}

#[test]
fn street_is_preflop_is_exactly_the_preflop_street() {
    // The Verus contract (#79) pins preflop-ness to
    // exactly the preflop street. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its contribution, last-acted marker, and
    // aggressor invariant checks: never preflop once
    // board cards are out, always preflop on the first
    // betting street.
    assert!(!street_is_preflop(false));
    assert!(street_is_preflop(true));
}

#[test]
fn street_is_flop_is_exactly_the_flop_street() {
    // The Verus contract (#79) pins flop-ness to exactly
    // the flop street. These cases pin the same answer at
    // the API the Hold'em module calls for its board-card
    // count check: never the flop on any other street,
    // always the flop when the first three board cards
    // are dealt.
    assert!(!street_is_flop(false));
    assert!(street_is_flop(true));
}

#[test]
fn turn_is_absent_is_exactly_no_recorded_turn() {
    // The Verus contract (#79) pins an absent turn to
    // exactly no recorded turn seat. These cases pin the
    // same answer at the API the Hold'em module calls for
    // its deal runout check: never absent while a seat
    // holds the turn, always absent when none does.
    assert!(turn_is_absent(None));
    assert!(!turn_is_absent(Some(1)));
    assert!(!turn_is_absent(Some(10)));
}

#[test]
fn call_is_offered_is_exactly_a_present_call_amount() {
    // The Verus contract (#79) pins an offered call to
    // exactly a present call amount. These cases pin the
    // same answer at the API the Hold'em module calls for
    // its legal-actions check: never offered when
    // `call_payment` returned no amount, always offered
    // when it did.
    assert!(!call_is_offered(None));
    assert!(call_is_offered(Some(1)));
    assert!(call_is_offered(Some(50)));
}

#[test]
fn all_in_is_offered_is_exactly_a_present_all_in_total() {
    // The Verus contract (#79) pins an offered all-in to
    // exactly a present all-in total. These cases pin the
    // same answer at the API the Hold'em module calls for
    // its legal-actions check: never offered when
    // `offered_all_in_total` returned no total, always
    // offered when it did.
    assert!(!all_in_is_offered(None));
    assert!(all_in_is_offered(Some(1)));
    assert!(all_in_is_offered(Some(100)));
}

#[test]
fn wager_is_offered_is_exactly_a_present_wager_range() {
    // The Verus contract (#79) pins an offered wager to
    // exactly a present wager range. These cases pin the
    // same answer at the API the Hold'em module calls for
    // its legal-actions check: never offered when
    // `wager_range` returned no range, always offered
    // when it did.
    assert!(!wager_is_offered(None));
    assert!(wager_is_offered(Some((1, 1))));
    assert!(wager_is_offered(Some((50, 100))));
}

#[test]
fn check_is_offered_is_exactly_a_free_check() {
    // The Verus contract (#79) pins an offered check to
    // exactly a free check. These cases pin the same
    // answer at the API the Hold'em module calls for its
    // legal-actions check: never offered when the seat
    // still owes chips, always offered when it has
    // matched the current bet.
    assert!(!check_is_offered(false));
    assert!(check_is_offered(true));
}

#[test]
fn fold_is_offered_is_exactly_a_seat_that_owes_chips() {
    // The Verus contract (#79) pins an offered fold to
    // exactly a seat that owes chips. These cases pin
    // the same answer at the API the Hold'em module
    // calls for its legal-actions fold: never offered
    // when the seat has matched the current bet (it
    // checks instead), always offered when it has not.
    assert!(!fold_is_offered(false));
    assert!(fold_is_offered(true));
}

#[test]
fn automatic_fold_is_chosen_exactly_when_no_check_and_fold_offered() {
    // The Verus contract (#79) pins an automatic fold to
    // exactly no offered check with an offered fold.
    // These cases pin the same answer at the API the
    // Hold'em module calls for its automatic-action
    // fallback (check if free, else fold): a free check
    // wins over folding, and with neither option there
    // is no automatic fold.
    assert!(!automatic_fold_is_chosen(true, true));
    assert!(!automatic_fold_is_chosen(true, false));
    assert!(automatic_fold_is_chosen(false, true));
    assert!(!automatic_fold_is_chosen(false, false));
}

#[test]
fn automatic_check_is_chosen_exactly_when_check_offered() {
    // The Verus contract (#79) pins an automatic check to
    // exactly an offered check, regardless of the fold
    // option. These cases pin the same answer at the API
    // the Hold'em module calls for its automatic-action
    // fallback (check if free, else fold): a free check
    // wins over folding, and with no offered check there
    // is no automatic check.
    assert!(automatic_check_is_chosen(true, true));
    assert!(automatic_check_is_chosen(true, false));
    assert!(!automatic_check_is_chosen(false, true));
    assert!(!automatic_check_is_chosen(false, false));
}

#[test]
fn automatic_action_is_available_exactly_when_check_or_fold_offered() {
    // The Verus contract (#79) pins an available
    // automatic action to exactly an offered check or
    // an offered fold. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // automatic-action fallback (check if free, else
    // fold): either option alone suffices, and with
    // neither offered there is no automatic action.
    assert!(automatic_action_is_available(true, true));
    assert!(automatic_action_is_available(true, false));
    assert!(automatic_action_is_available(false, true));
    assert!(!automatic_action_is_available(false, false));
}

#[test]
fn automatic_action_is_unavailable_exactly_when_neither_check_nor_fold_offered() {
    // The Verus contract (#79) pins an unavailable
    // automatic action to exactly neither an offered
    // check nor an offered fold. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its automatic-action fallback (check if free,
    // else fold): either option alone makes an action
    // available, and only with neither offered is the
    // automatic action unavailable.
    assert!(!automatic_action_is_unavailable(true, true));
    assert!(!automatic_action_is_unavailable(true, false));
    assert!(!automatic_action_is_unavailable(false, true));
    assert!(automatic_action_is_unavailable(false, false));
    // Exact complement of the availability predicate.
    for check in [false, true] {
        for fold in [false, true] {
            assert_eq!(
                automatic_action_is_unavailable(check, fold),
                !automatic_action_is_available(check, fold)
            );
        }
    }
}

#[test]
fn aggressors_are_consistent_exactly_when_both_aggressor_checks_pass() {
    // The Verus contract (#79) pins consistent
    // aggressors to exactly both the river-aggressor
    // and last-aggressor checks passing. These cases
    // pin the same answer at the API the Hold'em module
    // calls for its live-turn guard: either check
    // failing alone refuses the state, and only with
    // both passing are the aggressors consistent.
    assert!(aggressors_are_consistent(true, true));
    assert!(!aggressors_are_consistent(true, false));
    assert!(!aggressors_are_consistent(false, true));
    assert!(!aggressors_are_consistent(false, false));
}

#[test]
fn legal_options_are_blocked_exactly_when_complete_or_without_turn() {
    // The Verus contract (#79) pins blocked legal
    // options to exactly a complete hand or a seat
    // without the turn. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its legal-options guard: either guard failing
    // alone blocks the listing, and only an incomplete
    // hand with the seat holding the turn proceeds.
    assert!(legal_options_are_blocked(true, true));
    assert!(legal_options_are_blocked(true, false));
    assert!(legal_options_are_blocked(false, false));
    assert!(!legal_options_are_blocked(false, true));
}

#[test]
fn blind_seats_are_ready_exactly_when_enough_players_and_button_listed() {
    // The Verus contract (#79) pins ready blind seats
    // to exactly enough eligible players with the
    // button listed among them. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its blind-seats assertion: either check
    // failing alone blocks the selection, and only
    // both passing proceeds.
    assert!(blind_seats_are_ready(true, true));
    assert!(!blind_seats_are_ready(true, false));
    assert!(!blind_seats_are_ready(false, true));
    assert!(!blind_seats_are_ready(false, false));
}

#[test]
fn eligible_seats_are_valid_exactly_when_all_seated_and_none_duplicated() {
    // The Verus contract (#79) pins valid eligible
    // seats to exactly every eligible seat seated with
    // none duplicated. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // blind-seats assertion: either check failing alone
    // blocks the selection, and only both passing
    // proceeds.
    assert!(eligible_seats_are_valid(true, false));
    assert!(!eligible_seats_are_valid(true, true));
    assert!(!eligible_seats_are_valid(false, false));
    assert!(!eligible_seats_are_valid(false, true));
}

#[test]
fn blind_seats_are_selectable_exactly_when_ready_and_valid() {
    // The Verus contract (#79) pins selectable blind
    // seats to exactly the ready half (enough eligible
    // players, button listed) and the valid half
    // (every eligible seat seated, none duplicated)
    // both passing. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // blind-seats assertion: either half failing alone
    // blocks the selection, and only both passing
    // proceeds.
    assert!(blind_seats_are_selectable(true, true));
    assert!(!blind_seats_are_selectable(true, false));
    assert!(!blind_seats_are_selectable(false, true));
    assert!(!blind_seats_are_selectable(false, false));
}

#[test]
fn betting_turn_is_live_exactly_when_betting_live_and_seat_can_act() {
    // The Verus contract (#79) pins a live betting turn
    // to exactly betting live (no outcome, at least two
    // contenders) and the turn seat able to act (not
    // folded, holding chips) both passing. These cases
    // pin the same answer at the API the Hold'em module
    // calls for its live-turn guard: either half
    // failing alone refuses the turn, and only both
    // passing proceeds.
    assert!(betting_turn_is_live(true, true));
    assert!(!betting_turn_is_live(true, false));
    assert!(!betting_turn_is_live(false, true));
    assert!(!betting_turn_is_live(false, false));
}

#[test]
fn live_turn_is_admissible_exactly_when_turn_live_and_button_seated() {
    // The Verus contract (#79) pins an admissible live
    // turn to exactly the betting turn live (betting
    // live and the turn seat able to act) and the
    // button seated both passing. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its live-turn guard: either half failing
    // alone refuses the turn, and only both passing
    // proceeds.
    assert!(live_turn_is_admissible(true, true));
    assert!(!live_turn_is_admissible(true, false));
    assert!(!live_turn_is_admissible(false, true));
    assert!(!live_turn_is_admissible(false, false));
}

#[test]
fn live_turn_is_consistent_exactly_when_turn_admissible_and_blind_raise_consistent() {
    // The Verus contract (#79) pins a consistent live
    // turn to exactly the turn admissible (betting turn
    // live and button seated) and the blinds and raise
    // size consistent both passing. These cases pin
    // the same answer at the API the Hold'em module
    // calls for its live-turn guard: either half
    // failing alone refuses the turn, and only both
    // passing proceeds.
    assert!(live_turn_is_consistent(true, true));
    assert!(!live_turn_is_consistent(true, false));
    assert!(!live_turn_is_consistent(false, true));
    assert!(!live_turn_is_consistent(false, false));
}

#[test]
fn live_turn_bet_is_consistent_exactly_when_turn_consistent_and_current_bet_consistent() {
    // The Verus contract (#79) pins a bet-consistent
    // live turn to exactly the turn consistent (turn
    // admissible and blinds and raise size consistent)
    // and the current bet consistent (the highest
    // street bet) both passing. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its live-turn guard: either half failing
    // alone refuses the turn, and only both passing
    // proceeds.
    assert!(live_turn_bet_is_consistent(true, true));
    assert!(!live_turn_bet_is_consistent(true, false));
    assert!(!live_turn_bet_is_consistent(false, true));
    assert!(!live_turn_bet_is_consistent(false, false));
}

#[test]
fn live_turn_contributions_are_consistent_exactly_when_bet_and_contributions_consistent() {
    // The Verus contract (#79) pins a
    // contribution-consistent live turn to exactly the
    // turn's bet consistent (turn consistent and
    // current bet consistent) and every seat's
    // contribution consistent (covering its street
    // bet, equal preflop) both passing. These cases
    // pin the same answer at the API the Hold'em
    // module calls for its live-turn guard: either
    // half failing alone refuses the turn, and only
    // both passing proceeds.
    assert!(live_turn_contributions_are_consistent(true, true));
    assert!(!live_turn_contributions_are_consistent(true, false));
    assert!(!live_turn_contributions_are_consistent(false, true));
    assert!(!live_turn_contributions_are_consistent(false, false));
}

#[test]
fn live_turn_markers_are_consistent_exactly_when_contributions_and_markers_consistent() {
    // The Verus contract (#79) pins a marker-consistent
    // live turn to exactly the turn's contributions
    // consistent (turn's bet consistent and every seat's
    // contribution consistent) and every seat's
    // last-acted marker consistent (present marker equal
    // to its street bet, missing only preflop or with
    // nothing wagered) both passing. These cases pin the
    // same answer at the API the Hold'em module calls for
    // its live-turn guard: either half failing alone
    // refuses the turn, and only both passing proceeds.
    assert!(live_turn_markers_are_consistent(true, true));
    assert!(!live_turn_markers_are_consistent(true, false));
    assert!(!live_turn_markers_are_consistent(false, true));
    assert!(!live_turn_markers_are_consistent(false, false));
}

#[test]
fn live_turn_unseated_are_consistent_exactly_when_markers_and_unseated_consistent() {
    // The Verus contract (#79) pins an
    // unseated-consistent live turn to exactly the
    // turn's markers consistent (turn's contributions
    // consistent and every seat's last-acted marker
    // consistent) and every seat past the seat count
    // empty (no stack, street bet, or contribution)
    // both passing. These cases pin the same answer at
    // the API the Hold'em module calls for its
    // live-turn guard: either half failing alone
    // refuses the turn, and only both passing proceeds.
    assert!(live_turn_unseated_are_consistent(true, true));
    assert!(!live_turn_unseated_are_consistent(true, false));
    assert!(!live_turn_unseated_are_consistent(false, true));
    assert!(!live_turn_unseated_are_consistent(false, false));
}

#[test]
fn live_turn_aggressors_are_consistent_exactly_when_unseated_and_aggressors_consistent() {
    // The Verus contract (#79) pins an
    // aggressor-consistent live turn to exactly the
    // turn's unseated seats consistent (turn's markers
    // consistent and every seat past the seat count
    // empty) and both aggressor invariants holding
    // (river aggressor agreeing with the last aggressor
    // on the river and absent before it, named last
    // aggressor seated, non-folded, and matched at a
    // positive bet) both passing. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its live-turn guard: either half failing
    // alone refuses the turn, and only both passing
    // proceeds.
    assert!(live_turn_aggressors_are_consistent(true, true));
    assert!(!live_turn_aggressors_are_consistent(true, false));
    assert!(!live_turn_aggressors_are_consistent(false, true));
    assert!(!live_turn_aggressors_are_consistent(false, false));
}

#[test]
fn live_turn_chips_are_consistent_exactly_when_aggressors_and_chips_consistent() {
    // The Verus contract (#79) pins a chip-consistent
    // live turn to exactly the turn's aggressors
    // consistent (turn's unseated seats consistent and
    // both aggressor invariants holding) and chip
    // conservation holding (checked sum of stacks and
    // contributions equals the issued total, an
    // overflowing sum never conserved) both passing.
    // These cases pin the same answer at the API the
    // Hold'em module calls for its live-turn guard:
    // either half failing alone refuses the turn, and
    // only both passing proceeds.
    assert!(live_turn_chips_are_consistent(true, true));
    assert!(!live_turn_chips_are_consistent(true, false));
    assert!(!live_turn_chips_are_consistent(false, true));
    assert!(!live_turn_chips_are_consistent(false, false));
}

#[test]
fn live_turn_action_is_consistent_exactly_when_chips_and_needs_action_consistent() {
    // The Verus contract (#79) pins an
    // action-consistent live turn to exactly the
    // turn's chips consistent (turn's aggressors
    // consistent and chip conservation holding) and
    // the turn seat needing action (the model's
    // `NeedsAction` membership) both passing. These
    // cases pin the same answer at the API the
    // Hold'em module calls for its live-turn guard:
    // either half failing alone refuses the turn, and
    // only both passing proceeds.
    assert!(live_turn_action_is_consistent(true, true));
    assert!(!live_turn_action_is_consistent(true, false));
    assert!(!live_turn_action_is_consistent(false, true));
    assert!(!live_turn_action_is_consistent(false, false));
}

#[test]
fn showdown_reveal_is_consistent_exactly_when_shown_and_not_mucked() {
    // The Verus contract (#79) pins a consistent
    // showdown reveal to exactly the seat shown
    // (listed among the shown seats) and not mucked
    // (absent from the mucked list). These cases pin
    // the same answer at the API the Hold'em module
    // calls for its reveal check: an unshown seat is
    // never revealed, a shown-but-mucked seat stays
    // hidden, and only shown and not mucked proceeds.
    assert!(showdown_reveal_is_consistent(true, false));
    assert!(!showdown_reveal_is_consistent(true, true));
    assert!(!showdown_reveal_is_consistent(false, false));
    assert!(!showdown_reveal_is_consistent(false, true));
}

#[test]
fn showdown_contender_reveal_is_consistent_exactly_when_contender_and_reveal_consistent() {
    // The Verus contract (#79) pins a consistent
    // showdown contender reveal to exactly the seat
    // a contender (not folded) and its showdown
    // reveal consistent (shown and not mucked).
    // These cases pin the same answer at the API
    // the Hold'em module calls for its reveal
    // check: a folded seat is never revealed, a
    // contender with no consistent reveal stays
    // hidden, and only both halves passing
    // proceeds.
    assert!(showdown_contender_reveal_is_consistent(true, true));
    assert!(!showdown_contender_reveal_is_consistent(true, false));
    assert!(!showdown_contender_reveal_is_consistent(false, true));
    assert!(!showdown_contender_reveal_is_consistent(false, false));
}

#[test]
fn showdown_complete_contender_reveal_is_consistent_exactly_when_complete_and_contender_reveal() {
    // The Verus contract (#79) pins a consistent
    // showdown complete-contender reveal to exactly
    // the hand complete (never a betting street) and
    // the seat's showdown contender reveal
    // consistent (a non-folded contender shown and
    // not mucked). These cases pin the same answer
    // at the API the Hold'em module calls for its
    // reveal check: a betting state is never
    // revealed, a complete hand with no consistent
    // contender reveal stays hidden, and only both
    // halves passing proceeds.
    assert!(showdown_complete_contender_reveal_is_consistent(true, true));
    assert!(!showdown_complete_contender_reveal_is_consistent(
        true, false
    ));
    assert!(!showdown_complete_contender_reveal_is_consistent(
        false, true
    ));
    assert!(!showdown_complete_contender_reveal_is_consistent(
        false, false
    ));
}

#[test]
fn viewer_is_hand_owner_exactly_when_viewer_seat_names_owner() {
    // The Verus contract (#79) pins hand ownership
    // to exactly the viewer's seat naming the hand
    // owner. These cases pin the same answer at the
    // API the Hold'em module calls for its default
    // hand-zone visibility: the owner sees their own
    // hole cards, another seat does not, and a rail
    // viewer (no seat) owns no hand.
    assert!(viewer_is_hand_owner(Some(1), 1));
    assert!(viewer_is_hand_owner(Some(10), 10));
    assert!(!viewer_is_hand_owner(Some(2), 1));
    assert!(!viewer_is_hand_owner(Some(1), 2));
    assert!(!viewer_is_hand_owner(None, 1));
}

#[test]
fn zone_is_publicly_visible_exactly_for_board_trick_or_public() {
    // The Verus contract (#79) pins public visibility
    // to exactly the board, trick, or public flag
    // passing. These cases pin the same answer at the
    // API the Hold'em module calls for its default
    // non-hand-zone visibility: each public zone is
    // visible to everyone, and a hidden zone (stock,
    // burn, kitty, discard) or no zone passes no flag
    // and stays hidden.
    assert!(zone_is_publicly_visible(true, false, false));
    assert!(zone_is_publicly_visible(false, true, false));
    assert!(zone_is_publicly_visible(false, false, true));
    assert!(!zone_is_publicly_visible(false, false, false));
}

#[test]
fn default_card_is_visible_exactly_by_owner_for_hand_and_public_otherwise() {
    // The Verus contract (#79) pins default visibility
    // to exactly the owner half for a hand zone and
    // exactly the public half for any other zone.
    // These cases pin the same answer at the API the
    // Hold'em module calls for its default visibility:
    // a hand-zone card is visible only to its owner
    // (the public half cannot expose hole cards), and
    // a non-hand card is visible exactly when its
    // zone is publicly visible (the owner half cannot
    // expose a hidden zone).
    assert!(default_card_is_visible(true, true, false));
    assert!(!default_card_is_visible(true, false, true));
    assert!(!default_card_is_visible(true, false, false));
    assert!(default_card_is_visible(false, false, true));
    assert!(!default_card_is_visible(false, true, false));
    assert!(!default_card_is_visible(false, false, false));
}

#[test]
fn card_is_visible_by_reveal_or_default_exactly_when_either_half_holds() {
    // The Verus contract (#79) pins overall visibility
    // to exactly the showdown-reveal half or the
    // default half. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // overall visibility: a rule-authorized showdown
    // reveal exposes a shown contender's hole cards
    // to every viewer even when the default rule
    // hides them, the default rule alone exposes an
    // owner's hole cards and public zones with no
    // reveal, and with neither half a card — a folded
    // or mucked hand, another seat's hole cards, a
    // hidden zone — stays hidden.
    assert!(card_is_visible_by_reveal_or_default(true, true));
    assert!(card_is_visible_by_reveal_or_default(true, false));
    assert!(card_is_visible_by_reveal_or_default(false, true));
    assert!(!card_is_visible_by_reveal_or_default(false, false));
}

#[test]
fn showdown_seated_complete_contender_reveal_is_consistent_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins a consistent
    // showdown seated complete-contender reveal to
    // exactly the seated half and the
    // complete-contender-reveal half passing. These
    // cases pin the same answer at the API the
    // Hold'em module calls for its showdown reveal:
    // a seated owner with a consistent
    // complete-contender reveal is revealed, an
    // unseated owner named in a restored `shown`
    // list stays hidden even with a consistent
    // reveal, and a seated owner without one — a
    // betting state, a folded or mucked seat —
    // stays hidden too.
    assert!(showdown_seated_complete_contender_reveal_is_consistent(
        true, true
    ));
    assert!(!showdown_seated_complete_contender_reveal_is_consistent(
        true, false
    ));
    assert!(!showdown_seated_complete_contender_reveal_is_consistent(
        false, true
    ));
    assert!(!showdown_seated_complete_contender_reveal_is_consistent(
        false, false
    ));
}

#[test]
fn button_is_dealable_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins a dealable button
    // to exactly the seated half and the eligible
    // half passing. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // dead-button refusal: a seated button holding
    // chips deals, an off-table button is refused
    // even if the eligible half would pass, and a
    // seated but chipless button is refused too
    // rather than dealt around.
    assert!(button_is_dealable(true, true));
    assert!(!button_is_dealable(true, false));
    assert!(!button_is_dealable(false, true));
    assert!(!button_is_dealable(false, false));
}

#[test]
fn config_is_valid_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins a valid config
    // to exactly the blinds half and the starting
    // stack half passing. These cases pin the same
    // answer at the API the Hold'em module calls
    // for `Config::validate`: valid blinds with a
    // nonzero starting stack deal, invalid blinds
    // are refused even with a valid stack, and a
    // zero starting stack is refused even with
    // valid blinds.
    assert!(config_is_valid(true, true));
    assert!(!config_is_valid(true, false));
    assert!(!config_is_valid(false, true));
    assert!(!config_is_valid(false, false));
}

#[test]
fn table_shape_is_valid_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins a valid table
    // shape to exactly the seat-count half and the
    // stacks-match half passing. These cases pin
    // the same answer at the API the Hold'em
    // module calls at both deal entries: a valid
    // seat count with one stack per seat deals, a
    // mismatched stack list is refused even with a
    // valid seat count, and a wrong seat count is
    // refused even with matching stacks.
    assert!(table_shape_is_valid(true, true));
    assert!(!table_shape_is_valid(true, false));
    assert!(!table_shape_is_valid(false, true));
    assert!(!table_shape_is_valid(false, false));
}

#[test]
fn deal_is_admissible_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins an admissible
    // deal to exactly the table-shape half and the
    // enough-players half passing. These cases pin
    // the same answer at the API the Hold'em
    // module calls at both deal entries: a valid
    // table with at least two chip-holding seats
    // deals, too few players is refused even on a
    // valid table, and a malformed table is refused
    // even with enough players.
    assert!(deal_is_admissible(true, true));
    assert!(!deal_is_admissible(true, false));
    assert!(!deal_is_admissible(false, true));
    assert!(!deal_is_admissible(false, false));
}

#[test]
fn button_deal_is_admissible_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins an admissible
    // button deal to exactly the deal-admissible
    // half and the button-dealable half passing.
    // These cases pin the same answer at the API
    // the Hold'em module calls at
    // `deal_with_button`: an admissible deal with
    // a dealable button deals, a dead button is
    // refused even on an admissible deal, and an
    // inadmissible deal is refused even with a
    // dealable button.
    assert!(button_deal_is_admissible(true, true));
    assert!(!button_deal_is_admissible(true, false));
    assert!(!button_deal_is_admissible(false, true));
    assert!(!button_deal_is_admissible(false, false));
}

#[test]
fn configured_button_deal_is_admissible_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins an admissible
    // configured button deal to exactly the
    // config-valid half and the
    // button-deal-admissible half passing. These
    // cases pin the same answer at the API the
    // Hold'em module calls at `deal_with_button`:
    // a valid config with an admissible button
    // deal deals, an inadmissible button deal is
    // refused even under a valid config, and an
    // invalid config is refused even with an
    // admissible button deal.
    assert!(configured_button_deal_is_admissible(true, true));
    assert!(!configured_button_deal_is_admissible(true, false));
    assert!(!configured_button_deal_is_admissible(false, true));
    assert!(!configured_button_deal_is_admissible(false, false));
}

#[test]
fn configured_deal_is_admissible_exactly_when_both_halves_pass() {
    // The Verus contract (#79) pins an admissible
    // configured deal to exactly the config-valid
    // half and the deal-admissible half passing.
    // These cases pin the same answer at the API
    // the Hold'em module calls at
    // `deal_with_stacks`: a valid config with an
    // admissible deal deals, an inadmissible deal
    // is refused even under a valid config, and
    // an invalid config is refused even with an
    // admissible deal.
    assert!(configured_deal_is_admissible(true, true));
    assert!(!configured_deal_is_admissible(true, false));
    assert!(!configured_deal_is_admissible(false, true));
    assert!(!configured_deal_is_admissible(false, false));
}

#[test]
fn action_is_admissible_exactly_when_incomplete_seated_and_holding_turn() {
    // The Verus contract (#79) pins an admissible
    // action to exactly an incomplete hand, a
    // seated acting seat, and that seat holding
    // the turn. These cases pin the same answer
    // at the API the Hold'em module calls at
    // `apply`: only that combination proceeds; a
    // complete hand, an unseated seat, or a seat
    // not holding the turn is refused however the
    // other halves fall.
    assert!(action_is_admissible(false, true, true));
    assert!(!action_is_admissible(true, true, true));
    assert!(!action_is_admissible(false, false, true));
    assert!(!action_is_admissible(false, true, false));
    assert!(!action_is_admissible(true, false, false));
    assert!(!action_is_admissible(true, false, true));
    assert!(!action_is_admissible(true, true, false));
    assert!(!action_is_admissible(false, false, false));
}

#[test]
fn legal_options_are_admissible_exactly_when_seated_incomplete_and_holding_turn() {
    // The Verus contract (#79) pins admissible
    // legal options to exactly a seated seat, an
    // incomplete hand, and that seat holding the
    // turn. These cases pin the same answer at
    // the API the Hold'em module calls at
    // `legal_options`: only that combination is
    // listed options; an unseated seat, a
    // complete hand, or a seat not holding the
    // turn is offered none however the other
    // halves fall.
    assert!(legal_options_are_admissible(true, false, true));
    assert!(!legal_options_are_admissible(false, false, true));
    assert!(!legal_options_are_admissible(true, true, true));
    assert!(!legal_options_are_admissible(true, false, false));
    assert!(!legal_options_are_admissible(false, true, false));
    assert!(!legal_options_are_admissible(false, true, true));
    assert!(!legal_options_are_admissible(false, false, false));
    assert!(!legal_options_are_admissible(true, true, false));
}

#[test]
fn may_raise_is_admissible_exactly_when_seated_and_reopened() {
    // The Verus contract (#79) pins an admissible
    // raise to exactly a seated seat and action
    // reopened for it. These cases pin the same
    // answer at the API the Hold'em module calls
    // at `State::may_raise`: only that combination
    // may raise; an unseated seat or a seated
    // seat for whom action has not reopened may
    // not, however the other half falls.
    assert!(may_raise_is_admissible(true, true));
    assert!(!may_raise_is_admissible(true, false));
    assert!(!may_raise_is_admissible(false, true));
    assert!(!may_raise_is_admissible(false, false));
}

#[test]
fn all_in_call_is_admissible_exactly_when_call_shaped_and_owing() {
    // The Verus contract (#79) pins an admissible
    // all-in call to exactly a call-shaped all-in
    // and a seat owing chips. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `Action::AllIn` branch: only
    // that combination calls; an all-in above the
    // current bet wagers instead, and a
    // call-shaped all-in owing nothing is
    // refused, however the other half falls.
    assert!(all_in_call_is_admissible(true, true));
    assert!(!all_in_call_is_admissible(true, false));
    assert!(!all_in_call_is_admissible(false, true));
    assert!(!all_in_call_is_admissible(false, false));
}

#[test]
fn live_legal_options_are_admissible_exactly_when_admissible_and_live() {
    // The Verus contract (#79) pins admissible
    // live legal options to exactly an admissible
    // listing and a live turn. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `legal_options` gate: only that
    // combination lists options; an inadmissible
    // listing or a turn that is not live offers
    // none, however the other half falls.
    assert!(live_legal_options_are_admissible(true, true));
    assert!(!live_legal_options_are_admissible(true, false));
    assert!(!live_legal_options_are_admissible(false, true));
    assert!(!live_legal_options_are_admissible(false, false));
}

#[test]
fn live_action_is_admissible_exactly_when_admissible_and_live() {
    // The Verus contract (#79) pins an admissible
    // live action to exactly an admissible action
    // and a live turn. These cases pin the same
    // answer at the API the Hold'em module calls
    // at its `apply` gate: only that combination
    // is admitted; an inadmissible action or a
    // turn that is not live is refused, however
    // the other half falls.
    assert!(live_action_is_admissible(true, true));
    assert!(!live_action_is_admissible(true, false));
    assert!(!live_action_is_admissible(false, true));
    assert!(!live_action_is_admissible(false, false));
}

#[test]
fn wager_is_admissible_exactly_when_offered_and_target_legal() {
    // The Verus contract (#79) pins an admissible
    // wager to exactly a wager that may be
    // offered to a legal target. These cases pin
    // the same answer at the API the Hold'em
    // module calls at its `check_wager` gate:
    // only that combination is admitted; a wager
    // that may not be offered or a target that is
    // not legal is refused, however the other
    // half falls.
    assert!(wager_is_admissible(true, true));
    assert!(!wager_is_admissible(true, false));
    assert!(!wager_is_admissible(false, true));
    assert!(!wager_is_admissible(false, false));
}

#[test]
fn all_in_is_admissible_exactly_when_call_admissible_or_wager_shaped() {
    // The Verus contract (#79) pins an admissible
    // all-in to exactly a call-admissible all-in
    // or a wager-shaped one. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `apply` AllIn dispatch: both
    // shapes are admitted (the wager shape still
    // faces the wager check downstream); the one
    // refusal is a call-shaped all-in that is
    // not call-admissible.
    assert!(all_in_is_admissible(true, true));
    assert!(all_in_is_admissible(true, false));
    assert!(!all_in_is_admissible(false, true));
    assert!(all_in_is_admissible(false, false));
}

#[test]
fn segment_merges_into_run_exactly_when_run_open_and_contributor_set_same() {
    // The Verus contract (#79) pins a merging
    // segment to exactly an open run with the
    // same contributor set. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `decompose` run-merging
    // decision: only that shape merges; the
    // first segment (no open run) and a segment
    // whose contributor set changed start a
    // new run instead.
    assert!(segment_merges_into_run(true, true));
    assert!(!segment_merges_into_run(true, false));
    assert!(!segment_merges_into_run(false, true));
    assert!(!segment_merges_into_run(false, false));
}

#[test]
fn contender_is_admissible_exactly_when_seated_and_not_duplicate() {
    // The Verus contract (#79) pins an admissible
    // showdown contender to exactly a seated,
    // non-duplicate one. These cases pin the same
    // answer at the API the Hold'em module calls
    // at its `evaluate_showdown` degenerate-
    // contender decision: only that shape is
    // ranked; an unseated seat and a repeat
    // contender are dropped instead.
    assert!(contender_is_admissible(true, false));
    assert!(!contender_is_admissible(true, true));
    assert!(!contender_is_admissible(false, false));
    assert!(!contender_is_admissible(false, true));
}

#[test]
fn contender_is_rankable_exactly_when_admissible_and_has_hole_cards() {
    // The Verus contract (#79) pins a rankable
    // showdown contender to exactly an admissible
    // one with hole cards. These cases pin the same
    // answer at the API the Hold'em module calls
    // at its `evaluate_showdown` degenerate-
    // contender decision: only that shape is
    // ranked; an inadmissible contender and one
    // with no hole-card entry are dropped instead.
    assert!(contender_is_rankable(true, true));
    assert!(!contender_is_rankable(true, false));
    assert!(!contender_is_rankable(false, true));
    assert!(!contender_is_rankable(false, false));
}

#[test]
fn decompose_entry_is_admissible_exactly_when_seated_and_not_duplicate() {
    // The Verus contract (#79) pins an admissible
    // pot-decomposition entry to exactly a seated,
    // non-duplicate one. These cases pin the same
    // answer at the API the Hold'em module calls
    // at its `decompose` contribution, folded, and
    // rank input validations: only that shape is
    // recorded; an unseated seat and a repeat
    // entry are refused instead.
    assert!(decompose_entry_is_admissible(true, false));
    assert!(!decompose_entry_is_admissible(true, true));
    assert!(!decompose_entry_is_admissible(false, false));
    assert!(!decompose_entry_is_admissible(false, true));
}

#[test]
fn refund_pot_is_admissible_exactly_when_payee_valid_and_no_winners() {
    // The Verus contract (#79) pins an admissible
    // refund pot to exactly a valid payee seat
    // with no winners named. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `credits` refund validation:
    // only that shape is paid; a refund to
    // Seat(0) and a refund pot naming winners
    // too are refused instead.
    assert!(refund_pot_is_admissible(true, false));
    assert!(!refund_pot_is_admissible(true, true));
    assert!(!refund_pot_is_admissible(false, false));
    assert!(!refund_pot_is_admissible(false, true));
}

#[test]
fn winner_is_admissible_exactly_when_valid_not_duplicate_and_eligible() {
    // The Verus contract (#79) pins an admissible
    // pot winner to exactly a valid seat that is
    // not a duplicate of an earlier winner and is
    // eligible for the pot. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its `credits` winner validation:
    // only that shape is paid; Seat(0), a repeat,
    // and an ineligible winner are refused.
    assert!(winner_is_admissible(true, false, true));
    assert!(!winner_is_admissible(true, false, false));
    assert!(!winner_is_admissible(true, true, true));
    assert!(!winner_is_admissible(true, true, false));
    assert!(!winner_is_admissible(false, false, true));
    assert!(!winner_is_admissible(false, false, false));
    assert!(!winner_is_admissible(false, true, true));
    assert!(!winner_is_admissible(false, true, false));
}

#[test]
fn winnerless_pot_is_refused_exactly_when_no_winner_and_holds_chips() {
    // The Verus contract (#79) pins a refused
    // winnerless pot to exactly one naming no
    // winner while holding chips. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its `credits`
    // winnerless-pot gate: only that shape is
    // refused; a zero winnerless pot is
    // skipped and a pot naming winners
    // proceeds to winner validation.
    assert!(winnerless_pot_is_refused(false, true));
    assert!(!winnerless_pot_is_refused(false, false));
    assert!(!winnerless_pot_is_refused(true, true));
    assert!(!winnerless_pot_is_refused(true, false));
}

#[test]
fn layer_is_refunded_exactly_when_single_contributor_or_no_eligible_contender() {
    // The Verus contract (#79) pins a refunded
    // layer to exactly one with a single
    // contributor or no eligible contender.
    // These cases pin the same answer at the
    // API the Hold'em module calls at its
    // `finish_layer` refund gate: a lone
    // contributor refunds whether or not it is
    // eligible, a multi-contributor layer with
    // nobody eligible refunds instead of
    // dropping chips, and only a
    // multi-contributor layer with an eligible
    // contender proceeds to winner selection.
    assert!(layer_is_refunded(true, true));
    assert!(layer_is_refunded(true, false));
    assert!(layer_is_refunded(false, false));
    assert!(!layer_is_refunded(false, true));
}

#[test]
fn excess_return_is_admissible_exactly_when_excess_present_and_owner_contributes() {
    // The Verus contract (#79) pins an
    // admissible excess return to exactly one
    // with an uncalled excess present whose
    // owner is a contributor. These cases pin
    // the same answer at the API the Hold'em
    // module calls at its `current_pots`
    // excess-return gate: only that shape
    // debits the contribution entry; with no
    // excess there is nothing to return, and
    // an owner with no contribution entry is
    // skipped.
    assert!(excess_return_is_admissible(true, true));
    assert!(!excess_return_is_admissible(true, false));
    assert!(!excess_return_is_admissible(false, true));
    assert!(!excess_return_is_admissible(false, false));
}

#[test]
fn river_aggressor_shows_first_exactly_when_present_and_listed_contender() {
    // The Verus contract (#79) pins the river
    // aggressor showing first to exactly one
    // that is present and listed among the
    // ranked contenders. These cases pin the
    // same answer at the API the Hold'em
    // module calls at its `evaluate_showdown`
    // first-shower gate: only that shape shows
    // first; with no aggressor, or one absent
    // from the ranked contenders, the clockwise
    // search from the button picks instead.
    assert!(river_aggressor_shows_first(true, true));
    assert!(!river_aggressor_shows_first(true, false));
    assert!(!river_aggressor_shows_first(false, true));
    assert!(!river_aggressor_shows_first(false, false));
}

#[test]
fn open_run_is_flushed_exactly_when_segment_does_not_merge_and_run_open() {
    // The Verus contract (#79) pins an open
    // run flushing to exactly a non-merging
    // segment over an open run. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its `decompose`
    // flush gate: only that shape flushes;
    // a merging segment keeps extending the
    // run, and with no open run the first
    // segment simply starts one.
    assert!(open_run_is_flushed(false, true));
    assert!(!open_run_is_flushed(false, false));
    assert!(!open_run_is_flushed(true, true));
    assert!(!open_run_is_flushed(true, false));
}

#[test]
fn winnerless_pot_is_skipped_exactly_when_no_winner_and_no_chips() {
    // The Verus contract (#79) pins a skipped
    // winnerless pot to exactly one naming no
    // winner while holding no chips. These
    // cases pin the same answer at the API the
    // Hold'em module calls at its `credits`
    // winnerless-pot skip gate: only that shape
    // is skipped; a chip-holding winnerless
    // pot is refused instead, and a pot naming
    // winners proceeds to winner validation.
    assert!(winnerless_pot_is_skipped(false, false));
    assert!(!winnerless_pot_is_skipped(false, true));
    assert!(!winnerless_pot_is_skipped(true, false));
    assert!(!winnerless_pot_is_skipped(true, true));
}

#[test]
fn all_in_call_is_chosen_exactly_when_admissible_and_call_admissible() {
    // The Verus contract (#79) pins an all-in
    // call being chosen to exactly an admissible,
    // call-admissible all-in. These cases pin the
    // same answer at the API the Hold'em module
    // calls at its all-in call-versus-wager gate:
    // only that shape proceeds as a call; an
    // admissible wager-shaped all-in proceeds
    // through wager validation, and an
    // inadmissible all-in is refused first.
    assert!(all_in_call_is_chosen(true, true));
    assert!(!all_in_call_is_chosen(true, false));
    assert!(!all_in_call_is_chosen(false, true));
    assert!(!all_in_call_is_chosen(false, false));
}

#[test]
fn all_in_wager_is_chosen_exactly_when_admissible_and_not_call_admissible() {
    // The Verus contract (#79) pins an all-in
    // wager being chosen to exactly an
    // admissible, not call-admissible all-in.
    // These cases pin the same answer at the
    // API the Hold'em module calls at its
    // all-in wager gate: only that shape
    // proceeds through wager validation; an
    // admissible call-admissible all-in
    // proceeds as a call, and an inadmissible
    // all-in is refused first.
    assert!(all_in_wager_is_chosen(true, false));
    assert!(!all_in_wager_is_chosen(true, true));
    assert!(!all_in_wager_is_chosen(false, false));
    assert!(!all_in_wager_is_chosen(false, true));
}

#[test]
fn illegal_action_refusal_is_chosen_exactly_when_admissible_but_turn_not_live() {
    // The Verus contract (#79) pins the
    // illegal-action refusal being chosen to
    // exactly an incomplete hand, a seated
    // turn holder, and a turn that is not
    // live. These cases pin the same answer
    // at the API the Hold'em module calls at
    // its refusal gate: only that shape takes
    // the illegal-action refusal; a complete
    // hand, an unseated seat, and a seat not
    // holding the turn keep their earlier
    // refusals, and an admissible action on a
    // live turn proceeds.
    assert!(illegal_action_refusal_is_chosen(false, true, true, false));
    assert!(!illegal_action_refusal_is_chosen(false, true, true, true));
    assert!(!illegal_action_refusal_is_chosen(true, true, true, false));
    assert!(!illegal_action_refusal_is_chosen(false, false, true, false));
    assert!(!illegal_action_refusal_is_chosen(false, true, false, false));
    assert!(!illegal_action_refusal_is_chosen(true, false, false, true));
    assert!(!illegal_action_refusal_is_chosen(true, true, false, false));
    assert!(!illegal_action_refusal_is_chosen(
        false, false, false, false
    ));
    assert!(!illegal_action_refusal_is_chosen(true, true, true, true));
    assert!(!illegal_action_refusal_is_chosen(true, true, false, true));
    assert!(!illegal_action_refusal_is_chosen(true, false, true, false));
    assert!(!illegal_action_refusal_is_chosen(true, false, true, true));
    assert!(!illegal_action_refusal_is_chosen(true, false, false, false));
    assert!(!illegal_action_refusal_is_chosen(false, true, false, true));
    assert!(!illegal_action_refusal_is_chosen(false, false, true, true));
    assert!(!illegal_action_refusal_is_chosen(false, false, false, true));
}

#[test]
fn not_seated_refusal_is_chosen_exactly_when_incomplete_and_unseated() {
    // The Verus contract (#79) pins the
    // not-seated refusal being chosen to
    // exactly an incomplete hand and an
    // unseated seat. These cases pin the same
    // answer at the API the Hold'em module
    // calls at its refusal gate: only that
    // shape takes the not-seated refusal; a
    // complete hand keeps the earlier
    // hand-complete refusal, and a seated seat
    // proceeds to the later refusals.
    assert!(not_seated_refusal_is_chosen(false, false));
    assert!(!not_seated_refusal_is_chosen(false, true));
    assert!(!not_seated_refusal_is_chosen(true, false));
    assert!(!not_seated_refusal_is_chosen(true, true));
}

#[test]
fn not_your_turn_refusal_is_chosen_exactly_when_incomplete_seated_and_not_turn_holder() {
    // The Verus contract (#79) pins the
    // not-your-turn refusal being chosen to
    // exactly an incomplete hand, a seated
    // seat, and a seat not holding the turn.
    // These cases pin the same answer at the
    // API the Hold'em module calls at its
    // refusal gate: only that shape takes the
    // not-your-turn refusal; a complete hand
    // and an unseated seat keep their earlier
    // refusals, and a seated turn holder
    // proceeds to the later refusal.
    assert!(not_your_turn_refusal_is_chosen(false, true, false));
    assert!(!not_your_turn_refusal_is_chosen(false, true, true));
    assert!(!not_your_turn_refusal_is_chosen(false, false, false));
    assert!(!not_your_turn_refusal_is_chosen(false, false, true));
    assert!(!not_your_turn_refusal_is_chosen(true, true, false));
    assert!(!not_your_turn_refusal_is_chosen(true, true, true));
    assert!(!not_your_turn_refusal_is_chosen(true, false, false));
    assert!(!not_your_turn_refusal_is_chosen(true, false, true));
}

#[test]
fn invalid_starting_stack_refusal_is_chosen_exactly_when_blinds_valid_and_stack_invalid() {
    // The Verus contract (#79) pins the
    // invalid-starting-stack refusal being
    // chosen to exactly valid blinds and an
    // invalid starting stack. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its refusal
    // gate: only that shape takes the
    // invalid-starting-stack refusal;
    // invalid blinds keep their earlier
    // refusal, and a valid stack validates.
    assert!(invalid_starting_stack_refusal_is_chosen(true, false));
    assert!(!invalid_starting_stack_refusal_is_chosen(true, true));
    assert!(!invalid_starting_stack_refusal_is_chosen(false, false));
    assert!(!invalid_starting_stack_refusal_is_chosen(false, true));
}

#[test]
fn wrong_seat_count_refusal_is_chosen_exactly_when_blinds_and_config_valid_and_seat_count_invalid()
{
    // The Verus contract (#79) pins the
    // wrong-seat-count refusal being chosen
    // to exactly valid blinds, a valid
    // config, and an invalid seat count.
    // These cases pin the same answer at
    // the API the Hold'em module calls at
    // its refusal gate: only that shape
    // takes the wrong-seat-count refusal;
    // invalid blinds and an invalid config
    // keep their earlier refusals, and a
    // valid seat count proceeds to the
    // later refusals.
    assert!(wrong_seat_count_refusal_is_chosen(true, true, false));
    assert!(!wrong_seat_count_refusal_is_chosen(true, true, true));
    assert!(!wrong_seat_count_refusal_is_chosen(true, false, false));
    assert!(!wrong_seat_count_refusal_is_chosen(true, false, true));
    assert!(!wrong_seat_count_refusal_is_chosen(false, true, false));
    assert!(!wrong_seat_count_refusal_is_chosen(false, true, true));
    assert!(!wrong_seat_count_refusal_is_chosen(false, false, false));
    assert!(!wrong_seat_count_refusal_is_chosen(false, false, true));
}

#[test]
fn bad_stacks_refusal_is_chosen_exactly_when_earlier_halves_valid_and_stacks_mismatch() {
    // The Verus contract (#79) pins the
    // bad-stacks refusal being chosen to
    // exactly valid blinds, a valid config,
    // a valid seat count, and stacks that
    // do not match the seats. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its refusal
    // gate: only that shape takes the
    // bad-stacks refusal; invalid blinds,
    // an invalid config, and a wrong seat
    // count keep their earlier refusals,
    // and matching stacks proceed to the
    // later refusals.
    assert!(bad_stacks_refusal_is_chosen(true, true, true, false));
    assert!(!bad_stacks_refusal_is_chosen(true, true, true, true));
    assert!(!bad_stacks_refusal_is_chosen(true, true, false, false));
    assert!(!bad_stacks_refusal_is_chosen(true, true, false, true));
    assert!(!bad_stacks_refusal_is_chosen(true, false, true, false));
    assert!(!bad_stacks_refusal_is_chosen(true, false, true, true));
    assert!(!bad_stacks_refusal_is_chosen(true, false, false, false));
    assert!(!bad_stacks_refusal_is_chosen(true, false, false, true));
    assert!(!bad_stacks_refusal_is_chosen(false, true, true, false));
    assert!(!bad_stacks_refusal_is_chosen(false, true, true, true));
    assert!(!bad_stacks_refusal_is_chosen(false, true, false, false));
    assert!(!bad_stacks_refusal_is_chosen(false, true, false, true));
    assert!(!bad_stacks_refusal_is_chosen(false, false, true, false));
    assert!(!bad_stacks_refusal_is_chosen(false, false, true, true));
    assert!(!bad_stacks_refusal_is_chosen(false, false, false, false));
    assert!(!bad_stacks_refusal_is_chosen(false, false, false, true));
}

#[test]
fn too_few_players_refusal_is_chosen_exactly_when_earlier_halves_valid_and_players_short() {
    // The Verus contract (#79) pins the
    // too-few-players refusal being chosen
    // to exactly valid blinds, a valid
    // config, a valid seat count, stacks
    // that match the seats, and fewer than
    // two seats holding chips. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its refusal
    // gate: only that shape takes the
    // too-few-players refusal; invalid
    // blinds, an invalid config, a wrong
    // seat count, and mismatched stacks
    // keep their earlier refusals, and
    // enough players proceed to the
    // dead-button refusal.
    assert!(too_few_players_refusal_is_chosen(
        true, true, true, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, true, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, true, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, true, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, false, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, false, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, false, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, true, false, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, true, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, true, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, true, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, true, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, false, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, false, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, false, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        true, false, false, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, true, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, true, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, true, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, true, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, false, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, false, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, false, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, true, false, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, true, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, true, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, true, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, true, false, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, false, true, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, false, true, true
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, false, false, false
    ));
    assert!(!too_few_players_refusal_is_chosen(
        false, false, false, false, true
    ));
}

#[test]
fn dead_button_refusal_is_chosen_exactly_when_earlier_halves_valid_and_button_dead() {
    // The Verus contract (#79) pins the
    // dead-button refusal being chosen
    // to exactly valid blinds, a valid
    // config, a valid seat count, stacks
    // that match the seats, at least two
    // seats holding chips, and a button
    // that cannot hold the deal. These
    // cases pin the same answer at the
    // API the Hold'em module calls at its
    // refusal gate: only that shape takes
    // the dead-button refusal; invalid
    // blinds, an invalid config, a wrong
    // seat count, mismatched stacks, and
    // too few players keep their earlier
    // refusals, and a dealable button
    // proceeds to the deal.
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, true, true, true
    ));
    assert!(dead_button_refusal_is_chosen(
        true, true, true, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, true, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, true, false, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, true, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        true, false, false, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, true, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, true, false, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, true, false, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, true, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, true, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, true, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, true, false, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, false, true, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, false, true, false
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, false, false, true
    ));
    assert!(!dead_button_refusal_is_chosen(
        false, false, false, false, false, false
    ));
}

#[test]
fn invalid_blinds_refusal_is_chosen_exactly_when_blinds_invalid() {
    // The Verus contract (#79) pins the
    // invalid-blinds refusal being chosen
    // to exactly invalid blinds. These
    // cases pin the same answer at the
    // API the Hold'em module calls at its
    // refusal gate, where this refusal
    // heads the precedence chain: invalid
    // blinds take it whatever the later
    // halves do, and valid blinds never
    // do, leaving the later refusals and
    // the deal itself to their own gates.
    assert!(!invalid_blinds_refusal_is_chosen(true));
    assert!(invalid_blinds_refusal_is_chosen(false));
}

#[test]
fn deal_invalid_starting_stack_refusal_is_chosen_exactly_when_blinds_valid_and_config_invalid() {
    // The Verus contract (#79) pins the
    // deal invalid-starting-stack refusal
    // being chosen to exactly valid blinds
    // and an invalid config. These cases
    // pin the same answer at the API the
    // Hold'em module calls at its refusal
    // gate, where invalid blinds keep the
    // earlier invalid-blinds refusal and a
    // valid config proceeds to the later
    // refusals and the deal itself.
    assert!(!deal_invalid_starting_stack_refusal_is_chosen(true, true));
    assert!(deal_invalid_starting_stack_refusal_is_chosen(true, false));
    assert!(!deal_invalid_starting_stack_refusal_is_chosen(false, true));
    assert!(!deal_invalid_starting_stack_refusal_is_chosen(false, false));
}

#[test]
fn hand_complete_refusal_is_chosen_exactly_when_hand_complete() {
    // The Verus contract (#79) pins the
    // hand-complete refusal being chosen
    // to exactly a complete hand. These
    // cases pin the same answer at the
    // API the Hold'em module calls at its
    // refusal gate, where this refusal
    // heads the precedence chain: a
    // complete hand takes it whatever the
    // later halves do, and an incomplete
    // hand never does, leaving the later
    // refusals and the action itself to
    // their own gates.
    assert!(hand_complete_refusal_is_chosen(true));
    assert!(!hand_complete_refusal_is_chosen(false));
}

#[test]
fn check_refusal_is_chosen_exactly_when_check_not_free() {
    // The Verus contract (#79) pins the
    // check refusal being chosen to
    // exactly a check that is not free.
    // These cases pin the same answer at
    // the API the Hold'em module calls at
    // its refusal gate inside the `Check`
    // arm, after the admission chain: a
    // check that is not free takes the
    // refusal, and a free check never
    // does, leaving the check itself to
    // proceed.
    assert!(check_refusal_is_chosen(false));
    assert!(!check_refusal_is_chosen(true));
}

#[test]
fn fold_refusal_is_chosen_exactly_when_seat_owes_no_chips() {
    // The Verus contract (#79) pins the
    // fold refusal being chosen to
    // exactly a seat that does not owe
    // chips. These cases pin the same
    // answer at the API the Hold'em
    // module calls at its refusal gate
    // inside the `Fold` arm, after the
    // admission chain: a fold owing
    // nothing takes the refusal, and a
    // fold that owes chips never does,
    // leaving the fold itself to
    // proceed.
    assert!(fold_refusal_is_chosen(false));
    assert!(!fold_refusal_is_chosen(true));
}

#[test]
fn all_in_refusal_is_chosen_exactly_when_all_in_inadmissible() {
    // The Verus contract (#79) pins the
    // all-in refusal being chosen to
    // exactly an inadmissible all-in.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls at its refusal gate inside
    // the `AllIn` arm, after the
    // admission chain and the overflow
    // refusal: an inadmissible all-in
    // takes the refusal, and an
    // admissible all-in never does,
    // leaving the all-in itself to
    // proceed.
    assert!(all_in_refusal_is_chosen(false));
    assert!(!all_in_refusal_is_chosen(true));
}

#[test]
fn wager_refusal_is_chosen_exactly_when_wager_inadmissible() {
    // The Verus contract (#79) pins the
    // wager refusal being chosen to
    // exactly an inadmissible wager.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls at its refusal gate inside
    // `check_wager`, after the
    // max-target overflow refusal: an
    // inadmissible wager takes the
    // refusal, and an admissible wager
    // never does, leaving the wager
    // itself to proceed.
    assert!(wager_refusal_is_chosen(false));
    assert!(!wager_refusal_is_chosen(true));
}

#[test]
fn call_refusal_is_chosen_exactly_when_no_call_payment() {
    // The Verus contract (#79) pins the
    // call refusal being chosen to
    // exactly no call payment being
    // present. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // refusal gate inside the `Call`
    // arm, after the admission chain:
    // a call with no payment takes the
    // refusal, and a call with a
    // payment never does, leaving the
    // call itself to proceed.
    assert!(call_refusal_is_chosen(false));
    assert!(!call_refusal_is_chosen(true));
}

#[test]
fn board_refusal_is_chosen_exactly_when_board_incomplete() {
    // The Verus contract (#79) pins the
    // board refusal being chosen to
    // exactly the board not being
    // complete. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // refusal gate at the head of
    // showdown, before the hole-hand
    // checks: an incomplete board
    // takes the refusal, and a
    // complete board never does,
    // leaving showdown itself to
    // proceed.
    assert!(board_refusal_is_chosen(false));
    assert!(!board_refusal_is_chosen(true));
}

#[test]
fn hole_hand_refusal_is_chosen_exactly_when_hole_hand_incomplete() {
    // The Verus contract (#79) pins the
    // hole-hand refusal being chosen to
    // exactly the hole hand not being
    // complete. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // refusal gate in the per-contender
    // hole-hand loop, after the board
    // check: an incomplete hole hand
    // takes the refusal, and a
    // complete hole hand never does,
    // leaving showdown itself to
    // proceed.
    assert!(hole_hand_refusal_is_chosen(false));
    assert!(!hole_hand_refusal_is_chosen(true));
}

#[test]
fn deal_wrong_seat_count_refusal_is_chosen_exactly_when_seat_count_invalid() {
    // The Verus contract (#79) pins the
    // deal wrong-seat-count refusal
    // being chosen to exactly the seat
    // count not being valid. These
    // cases pin the same answer at the
    // API the Hold'em module calls at
    // its refusal gate in `deal`, after
    // config validation: an invalid
    // seat count takes the refusal,
    // and a valid seat count never
    // does, leaving the deal itself to
    // proceed.
    assert!(deal_wrong_seat_count_refusal_is_chosen(false));
    assert!(!deal_wrong_seat_count_refusal_is_chosen(true));
}

#[test]
fn configured_deal_refusal_is_chosen_exactly_when_configured_deal_inadmissible() {
    // The Verus contract (#79) pins the
    // configured-deal refusal being
    // chosen to exactly the configured
    // deal not being admissible. These
    // cases pin the same answer at the
    // API the Hold'em module calls at
    // its outer refusal gate in
    // `deal_with_stacks`, before the
    // button draw: a configured deal
    // that is not admissible takes the
    // refusal, and an admissible one
    // never does, leaving the deal
    // itself to proceed.
    assert!(configured_deal_refusal_is_chosen(false));
    assert!(!configured_deal_refusal_is_chosen(true));
}

#[test]
fn button_refusal_is_chosen_exactly_when_button_unseated() {
    // The Verus contract (#79) pins the
    // button refusal being chosen to
    // exactly the button seat not
    // being seated. These cases pin
    // the same answer at the API the
    // Hold'em module calls in pot
    // decomposition, after the
    // contribution entries and before
    // the folded entries: an unseated
    // button takes the refusal, and a
    // seated one never does, leaving
    // decomposition itself to
    // proceed.
    assert!(button_refusal_is_chosen(false));
    assert!(!button_refusal_is_chosen(true));
}

#[test]
fn decompose_entry_refusal_is_chosen_exactly_when_entry_inadmissible() {
    // The Verus contract (#79) pins the
    // decompose entry refusal being
    // chosen to exactly the entry not
    // being admissible. These cases pin
    // the same answer at the API the
    // Hold'em module calls in pot
    // decomposition for the
    // contribution, folded, and rank
    // entries: an inadmissible entry
    // (unseated or duplicate) takes
    // the refusal, and an admissible
    // one never does, leaving
    // decomposition itself to record
    // the entry and proceed.
    assert!(decompose_entry_refusal_is_chosen(false));
    assert!(!decompose_entry_refusal_is_chosen(true));
}

#[test]
fn refund_pot_refusal_is_chosen_exactly_when_refund_pot_inadmissible() {
    // The Verus contract (#79) pins the
    // refund-pot refusal being chosen
    // to exactly the refund pot not
    // being admissible. These cases pin
    // the same answer at the API the
    // Hold'em module calls in pot
    // crediting for a refund pot: an
    // inadmissible refund pot (invalid
    // payee, or winners also named)
    // takes the refusal, and an
    // admissible one never does,
    // leaving crediting itself to pay
    // the refund and proceed.
    assert!(refund_pot_refusal_is_chosen(false));
    assert!(!refund_pot_refusal_is_chosen(true));
}

#[test]
fn winner_refusal_is_chosen_exactly_when_winner_inadmissible() {
    // The Verus contract (#79) pins the
    // winner refusal being chosen to
    // exactly the winner not being
    // admissible. These cases pin the
    // same answer at the API the
    // Hold'em module calls in pot
    // crediting for each named winner:
    // an inadmissible winner (invalid
    // seat, duplicate, or ineligible)
    // takes the refusal, and an
    // admissible one never does,
    // leaving crediting itself to
    // count and pay the winner.
    assert!(winner_refusal_is_chosen(false));
    assert!(!winner_refusal_is_chosen(true));
}

#[test]
fn configured_button_deal_refusal_is_chosen_exactly_when_deal_inadmissible() {
    // The Verus contract (#79) pins the
    // configured button deal refusal
    // being chosen to exactly the
    // configured button deal not being
    // admissible. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // `deal_with_button` outer gate: an
    // inadmissible configured button
    // deal (invalid config,
    // inadmissible deal, or undealable
    // button) takes the refusal, and an
    // admissible one never does,
    // leaving dealing itself to
    // proceed.
    assert!(configured_button_deal_refusal_is_chosen(false));
    assert!(!configured_button_deal_refusal_is_chosen(true));
}

#[test]
fn config_refusal_is_chosen_exactly_when_config_invalid() {
    // The Verus contract (#79) pins the
    // config refusal being chosen to
    // exactly the config not being
    // valid. These cases pin the same
    // answer at the API the Hold'em
    // module calls at its
    // `Config::validate` outer gate: an
    // invalid config (undealable blinds
    // or undealable starting stack)
    // takes the refusal, and a valid
    // one never does, leaving
    // validation itself to succeed.
    assert!(config_refusal_is_chosen(false));
    assert!(!config_refusal_is_chosen(true));
}

#[test]
fn live_action_refusal_is_chosen_exactly_when_live_action_inadmissible() {
    // The Verus contract (#79) pins the
    // live action refusal being chosen
    // to exactly the live action not
    // being admissible. These cases pin
    // the same answer at the API the
    // Hold'em module calls at its
    // `apply` outer gate: an
    // inadmissible live action (hand
    // complete, seat not seated, seat
    // not holding the turn, or turn not
    // live) takes the refusal, and an
    // admissible one never does,
    // leaving the action itself to
    // proceed.
    assert!(live_action_refusal_is_chosen(false));
    assert!(!live_action_refusal_is_chosen(true));
}

#[test]
fn live_legal_options_refusal_is_chosen_exactly_when_listing_inadmissible() {
    // The Verus contract (#79) pins the
    // empty-options refusal being chosen
    // to exactly the live legal-options
    // listing not being admissible.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls at its `legal_options`
    // gate: an inadmissible listing
    // (unseated seat, complete hand,
    // seat not holding the turn, or
    // turn not live) takes the
    // refusal and is offered empty
    // options, and an admissible one
    // never does, leaving the exact
    // options to be listed.
    assert!(live_legal_options_refusal_is_chosen(false));
    assert!(!live_legal_options_refusal_is_chosen(true));
}

#[test]
fn winner_bad_seat_refusal_is_chosen_exactly_when_seat_invalid() {
    // The Verus contract (#79) pins the
    // bad-seat winner refusal being
    // chosen to exactly the seat not
    // being valid. These cases pin the
    // same answer at the API the
    // Hold'em module calls at the head
    // of its `credits` winner
    // precedence chain: an invalid
    // seat takes the refusal, and a
    // valid one never does, falling
    // through to the duplicate and
    // eligibility refusals.
    assert!(winner_bad_seat_refusal_is_chosen(false));
    assert!(!winner_bad_seat_refusal_is_chosen(true));
}

#[test]
fn winner_duplicate_refusal_is_chosen_exactly_when_valid_duplicate() {
    // The Verus contract (#79) pins the
    // duplicate-seat winner refusal
    // being chosen to exactly a valid
    // seat that is a duplicate. These
    // cases pin the same answer at the
    // API the Hold'em module calls in
    // its `credits` winner precedence
    // chain: only a valid repeat takes
    // the refusal, while an invalid
    // seat keeps its earlier error and
    // a valid non-duplicate falls
    // through to eligibility.
    assert!(!winner_duplicate_refusal_is_chosen(false, false));
    assert!(!winner_duplicate_refusal_is_chosen(false, true));
    assert!(!winner_duplicate_refusal_is_chosen(true, false));
    assert!(winner_duplicate_refusal_is_chosen(true, true));
}

#[test]
fn winner_ineligible_refusal_is_chosen_exactly_when_valid_nonduplicate_ineligible() {
    // The Verus contract (#79) pins the
    // ineligible winner refusal being
    // chosen to exactly a valid,
    // non-duplicate winner that is not
    // eligible. These cases pin the
    // same answer at the API the
    // Hold'em module calls to close
    // its `credits` winner precedence
    // chain: only that combination
    // takes the refusal, while an
    // invalid seat or a repeat keeps
    // its earlier error and an
    // eligible winner is paid.
    assert!(!winner_ineligible_refusal_is_chosen(false, false, false));
    assert!(!winner_ineligible_refusal_is_chosen(false, false, true));
    assert!(!winner_ineligible_refusal_is_chosen(false, true, false));
    assert!(!winner_ineligible_refusal_is_chosen(false, true, true));
    assert!(winner_ineligible_refusal_is_chosen(true, false, false));
    assert!(!winner_ineligible_refusal_is_chosen(true, false, true));
    assert!(!winner_ineligible_refusal_is_chosen(true, true, false));
    assert!(!winner_ineligible_refusal_is_chosen(true, true, true));
}

#[test]
fn decompose_entry_bad_seat_refusal_is_chosen_exactly_when_unseated() {
    // The Verus contract (#79) pins the
    // bad-seat decompose-entry refusal
    // being chosen to exactly the seat
    // not being seated. These cases
    // pin the same answer at the API
    // the Hold'em module calls at the
    // head of its `decompose` entry
    // precedence chain: an unseated
    // entry takes the refusal, and a
    // seated one never does, falling
    // through to the duplicate
    // refusal.
    assert!(decompose_entry_bad_seat_refusal_is_chosen(false));
    assert!(!decompose_entry_bad_seat_refusal_is_chosen(true));
}

#[test]
fn decompose_entry_duplicate_refusal_is_chosen_exactly_when_seated_duplicate() {
    // The Verus contract (#79) pins the
    // duplicate-seat decompose-entry
    // refusal being chosen to exactly
    // a seated entry that is a
    // duplicate. These cases pin the
    // same answer at the API the
    // Hold'em module calls in its
    // `decompose` entry precedence
    // chain: only a seated repeat
    // takes the refusal, while an
    // unseated entry keeps its earlier
    // error and a seated
    // non-duplicate is recorded.
    assert!(!decompose_entry_duplicate_refusal_is_chosen(false, false));
    assert!(!decompose_entry_duplicate_refusal_is_chosen(false, true));
    assert!(!decompose_entry_duplicate_refusal_is_chosen(true, false));
    assert!(decompose_entry_duplicate_refusal_is_chosen(true, true));
}

#[test]
fn refund_pot_bad_seat_refusal_is_chosen_exactly_when_payee_invalid() {
    // The Verus contract (#79) pins the
    // bad-seat refund-pot refusal being
    // chosen to exactly the payee seat
    // not being valid. These cases pin
    // the same answer at the API the
    // Hold'em module calls at the head
    // of its `credits` refund-pot
    // precedence chain: an invalid
    // payee takes the refusal, and a
    // valid one never does, falling
    // through to the
    // refund-with-winners refusal.
    assert!(refund_pot_bad_seat_refusal_is_chosen(false));
    assert!(!refund_pot_bad_seat_refusal_is_chosen(true));
}

#[test]
fn refund_pot_with_winners_refusal_is_chosen_exactly_when_valid_payee_with_winners() {
    // The Verus contract (#79) pins the
    // refund-with-winners refusal being
    // chosen to exactly a valid payee
    // with winners named. These cases
    // pin the same answer at the API
    // the Hold'em module calls in its
    // `credits` refund-pot precedence
    // chain: only a valid payee with
    // winners named takes the refusal,
    // while an invalid payee keeps its
    // earlier error and a valid payee
    // with no winners is paid.
    assert!(!refund_pot_with_winners_refusal_is_chosen(false, false));
    assert!(!refund_pot_with_winners_refusal_is_chosen(false, true));
    assert!(!refund_pot_with_winners_refusal_is_chosen(true, false));
    assert!(refund_pot_with_winners_refusal_is_chosen(true, true));
}

#[test]
fn config_invalid_blinds_refusal_is_chosen_exactly_when_blinds_invalid() {
    // The Verus contract (#79) pins the
    // invalid-blinds config refusal
    // being chosen to exactly the
    // blinds not being valid. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at the head of its
    // `Config::validate` precedence
    // chain: invalid blinds take the
    // refusal, and valid ones never
    // do, falling through to the
    // invalid-starting-stack refusal.
    assert!(config_invalid_blinds_refusal_is_chosen(false));
    assert!(!config_invalid_blinds_refusal_is_chosen(true));
}

#[test]
fn contender_drop_is_chosen_exactly_when_not_rankable() {
    // The Verus contract (#79) pins the
    // showdown contender drop being
    // chosen to exactly the contender
    // not being rankable. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `evaluate_showdown`: only an
    // admissible contender with hole
    // cards is ranked, and every
    // other shape is dropped.
    assert!(!contender_drop_is_chosen(true, true));
    assert!(contender_drop_is_chosen(true, false));
    assert!(contender_drop_is_chosen(false, true));
    assert!(contender_drop_is_chosen(false, false));
}

#[test]
fn empty_showdown_is_chosen_exactly_when_none_ranked() {
    // The Verus contract (#79) pins the
    // empty showdown result being
    // chosen to exactly no contender
    // being ranked. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: no ranked
    // contender takes the empty
    // result, and any ranked contender
    // never does.
    assert!(empty_showdown_is_chosen(false));
    assert!(!empty_showdown_is_chosen(true));
}

#[test]
fn first_shower_search_is_chosen_exactly_when_unlisted() {
    // The Verus contract (#79) pins the
    // clockwise first-shower search
    // continuing to exactly the scanned
    // seat not being a listed
    // contender. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: an unlisted
    // seat steps the search clockwise,
    // and the first listed contender
    // never does.
    assert!(first_shower_search_is_chosen(false));
    assert!(!first_shower_search_is_chosen(true));
}

#[test]
fn show_seat_drop_is_chosen_exactly_when_unranked() {
    // The Verus contract (#79) pins the
    // show-seat drop to exactly the
    // seat in show order having no
    // ranked entry. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: an unranked
    // seat is dropped from the reveal
    // loop, and a ranked seat never
    // is.
    assert!(show_seat_drop_is_chosen(false));
    assert!(!show_seat_drop_is_chosen(true));
}

#[test]
fn hand_muck_is_chosen_exactly_when_reveal_not_required() {
    // The Verus contract (#79) pins the
    // hand muck to exactly the hand not
    // having to reveal. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: a hand that
    // need not reveal is mucked in the
    // reveal loop, and a hand that must
    // reveal never is.
    assert!(hand_muck_is_chosen(false));
    assert!(!hand_muck_is_chosen(true));
}

#[test]
fn show_order_scan_is_chosen_exactly_when_incomplete() {
    // The Verus contract (#79) pins the
    // clockwise show-order scan
    // continuing to exactly the show
    // order not yet being complete.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `show_order`: an
    // incomplete order steps the scan
    // clockwise, and a complete order
    // never does.
    assert!(show_order_scan_is_chosen(false));
    assert!(!show_order_scan_is_chosen(true));
}

#[test]
fn empty_decompose_is_chosen_exactly_when_no_level() {
    // The Verus contract (#79) pins the
    // empty decomposition result being
    // chosen to exactly no distinct
    // positive contribution level
    // remaining. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `decompose`: no level takes the
    // empty result, and any level
    // never does.
    assert!(empty_decompose_is_chosen(false));
    assert!(!empty_decompose_is_chosen(true));
}

#[test]
fn empty_credit_is_chosen_exactly_when_no_chips() {
    // The Verus contract (#79) pins the
    // empty credit result being
    // chosen to exactly the credit
    // holding no chips. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `add_credit`: a zero credit is
    // omitted from the totals, and a
    // positive credit never is.
    assert!(empty_credit_is_chosen(false));
    assert!(!empty_credit_is_chosen(true));
}

#[test]
fn segment_starts_new_run_is_chosen_exactly_when_not_merging() {
    // The Verus contract (#79) pins the
    // new-run branch being chosen to
    // exactly the segment not merging
    // into the open run. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `decompose`: a non-merging
    // segment flushes/resets the run
    // and starts a new one, and a
    // merging segment never does.
    assert!(segment_starts_new_run_is_chosen(false));
    assert!(!segment_starts_new_run_is_chosen(true));
}

#[test]
fn last_kept_update_is_chosen_exactly_when_level_kept() {
    // The Verus contract (#79) pins the
    // last-kept update being chosen to
    // exactly the level being kept.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `decompose`: a kept
    // level is recorded as the last
    // kept one, and a dropped level
    // never is.
    assert!(last_kept_update_is_chosen(true));
    assert!(!last_kept_update_is_chosen(false));
}

#[test]
fn final_run_flush_is_chosen_exactly_when_run_open() {
    // The Verus contract (#79) pins the
    // final run flush being chosen to
    // exactly the run being open.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `decompose`: an open
    // run is finished into a layer,
    // and a closed run never is.
    assert!(final_run_flush_is_chosen(true));
    assert!(!final_run_flush_is_chosen(false));
}

#[test]
fn hand_reveal_is_chosen_exactly_when_hand_must_reveal() {
    // The Verus contract (#79) pins the
    // hand reveal branch being chosen to
    // exactly the hand having to reveal.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `evaluate_showdown`: a
    // hand that must reveal is shown,
    // and one that need not never is.
    assert!(hand_reveal_is_chosen(true));
    assert!(!hand_reveal_is_chosen(false));
}

#[test]
fn street_close_is_chosen_exactly_when_street_ready() {
    // The Verus contract (#79) pins the
    // street-close branch being chosen to
    // exactly the street being ready to
    // close. These cases pin the same
    // answer at the API the Hold'em module
    // calls in `apply`: a ready street
    // closes, and one that is not ready
    // never does.
    assert!(street_close_is_chosen(true));
    assert!(!street_close_is_chosen(false));
}

#[test]
fn top_seat_update_is_chosen_exactly_when_new_top() {
    // The Verus contract (#79) pins the
    // top-seat update branch being chosen
    // to exactly the bet being a new top.
    // These cases pin the same answer at
    // the API the Hold'em module calls in
    // `uncalled_excess`: a new top seat is
    // recorded, and a bet that is not a
    // new top never replaces it.
    assert!(top_seat_update_is_chosen(true));
    assert!(!top_seat_update_is_chosen(false));
}

#[test]
fn excess_return_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // excess-return branch being chosen
    // to exactly an excess being
    // reported. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `close_streets`: a reported
    // excess is returned to its owner,
    // and no excess never is.
    assert!(excess_return_is_chosen(true));
    assert!(!excess_return_is_chosen(false));
}

#[test]
fn refund_credit_is_chosen_exactly_when_refund_seat_present() {
    // The Verus contract (#79) pins the
    // refund-credit branch being chosen
    // to exactly a refund seat being
    // named. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `credits`: a pot naming a
    // refund seat credits that seat,
    // and a pot naming none never does.
    assert!(refund_credit_is_chosen(true));
    assert!(!refund_credit_is_chosen(false));
}

#[test]
fn hole_card_evaluation_is_chosen_exactly_when_hole_entry_present() {
    // The Verus contract (#79) pins the
    // hole-card evaluation branch being
    // chosen to exactly a hole-card
    // entry being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // showdown ranking: a contender
    // with a hole-card entry is
    // evaluated, and one without
    // never is.
    assert!(hole_card_evaluation_is_chosen(true));
    assert!(!hole_card_evaluation_is_chosen(false));
}

#[test]
fn ranked_seat_reveal_is_chosen_exactly_when_rank_entry_present() {
    // The Verus contract (#79) pins the
    // ranked-entry reveal branch being
    // chosen to exactly a rank entry
    // being present. These cases pin
    // the same answer at the API the
    // Hold'em module calls in the
    // showdown reveal loop: a seat in
    // show order with a rank entry
    // proceeds to the reveal/muck
    // decision, and one without
    // never does.
    assert!(ranked_seat_reveal_is_chosen(true));
    assert!(!ranked_seat_reveal_is_chosen(false));
}

#[test]
fn wager_ceiling_is_chosen_exactly_when_wager_may_be_offered() {
    // The Verus contract (#79) pins the
    // wager-ceiling computation branch
    // being chosen to exactly a wager
    // may be offered. These cases pin
    // the same answer at the API the
    // Hold'em module calls in its wager
    // check: a seat that may be offered
    // a wager gets its ceiling computed,
    // and one that may not never does.
    assert!(wager_ceiling_is_chosen(true));
    assert!(!wager_ceiling_is_chosen(false));
}

#[test]
fn wager_range_is_chosen_exactly_when_wager_may_be_offered() {
    // The Verus contract (#79) pins the
    // wager-range computation branch
    // being chosen to exactly a wager
    // may be offered. These cases pin
    // the same answer at the API the
    // Hold'em module calls in its legal
    // options: a seat that may be offered
    // a wager gets its range computed,
    // and one that may not never does.
    assert!(wager_range_is_chosen(true));
    assert!(!wager_range_is_chosen(false));
}

#[test]
fn fold_win_is_chosen_exactly_when_it_is_a_fold_win() {
    // The Verus contract (#79) pins the
    // fold-win settlement branch being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in its street close: a
    // sole contender is settled the
    // whole pot, and a street with
    // more contenders never is.
    assert!(fold_win_is_chosen(true));
    assert!(!fold_win_is_chosen(false));
}

#[test]
fn river_showdown_is_chosen_exactly_when_the_street_is_the_river() {
    // The Verus contract (#79) pins the
    // river-close showdown branch being
    // chosen to exactly a river close.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in its street close: a
    // river close goes to showdown,
    // and an earlier street never does.
    assert!(river_showdown_is_chosen(true));
    assert!(!river_showdown_is_chosen(false));
}

#[test]
fn betting_resumption_is_chosen_exactly_when_betting_resumes() {
    // The Verus contract (#79) pins the
    // betting-resumption branch being
    // chosen to exactly betting
    // resuming. These cases pin the
    // same answer at the API the
    // Hold'em module calls in its
    // street close: a street where
    // betting resumes seats the turn,
    // and an all-in runout never does.
    assert!(betting_resumption_is_chosen(true));
    assert!(!betting_resumption_is_chosen(false));
}

#[test]
fn river_aggressor_record_is_chosen_exactly_when_the_wager_is_on_the_river() {
    // The Verus contract (#79) pins the
    // river-aggressor recording branch
    // being chosen to exactly the wager
    // being on the river. These cases
    // pin the same answer at the API
    // the Hold'em module calls in its
    // wager application: a river wager
    // records the river aggressor, and
    // an earlier-street wager never
    // does.
    assert!(river_aggressor_record_is_chosen(true));
    assert!(!river_aggressor_record_is_chosen(false));
}

#[test]
fn excess_virtual_return_is_chosen_exactly_when_the_return_is_admissible() {
    // The Verus contract (#79) pins the
    // virtual excess-return branch
    // being chosen to exactly the
    // return being admissible. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in its mid-hand pot view:
    // an admissible return virtually
    // returns the excess before the
    // pots are decomposed, and an
    // inadmissible one never does.
    assert!(excess_virtual_return_is_chosen(true));
    assert!(!excess_virtual_return_is_chosen(false));
}

#[test]
fn current_pots_decomposition_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // decomposition branch being
    // chosen to exactly the
    // decomposition succeeding. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in its mid-hand pot view:
    // a successful decomposition
    // returns the pots with their
    // winners cleared, and a refused
    // one never does.
    assert!(current_pots_decomposition_is_chosen(true));
    assert!(!current_pots_decomposition_is_chosen(false));
}

#[test]
fn heads_up_first_actor_is_chosen_exactly_when_the_hand_is_heads_up() {
    // The Verus contract (#79) pins the
    // heads-up first-actor branch
    // being chosen to exactly the
    // hand being heads-up. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at the deal: a heads-up
    // hand starts preflop action
    // with the button, and a hand
    // that is not heads-up never
    // does.
    assert!(heads_up_first_actor_is_chosen(true));
    assert!(!heads_up_first_actor_is_chosen(false));
}

#[test]
fn heads_up_blind_seats_is_chosen_exactly_when_the_hand_is_heads_up() {
    // The Verus contract (#79) pins the
    // heads-up blind-seats branch
    // being chosen to exactly the
    // hand being heads-up. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at the deal: a heads-up
    // hand seats the button as the
    // small blind; a hand that is
    // not heads-up never does.
    assert!(heads_up_blind_seats_is_chosen(true));
    assert!(!heads_up_blind_seats_is_chosen(false));
}

#[test]
fn absent_turn_runout_is_chosen_exactly_when_the_turn_is_absent() {
    // The Verus contract (#79) pins the
    // absent-turn runout branch
    // being chosen to exactly the
    // turn being absent. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at the deal: an absent
    // turn runs the hand out at
    // once; a present turn never
    // does.
    assert!(absent_turn_runout_is_chosen(true));
    assert!(!absent_turn_runout_is_chosen(false));
}

#[test]
fn candidate_seat_return_is_chosen_exactly_when_the_seat_is_a_candidate() {
    // The Verus contract (#79) pins the
    // candidate-seat return branch
    // being chosen to exactly the
    // seat being a candidate. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in its clockwise turn
    // search: a candidate seat is
    // returned; a non-candidate
    // seat never is.
    assert!(candidate_seat_return_is_chosen(true));
    assert!(!candidate_seat_return_is_chosen(false));
}

#[test]
fn listed_eligible_seat_return_is_chosen_exactly_when_the_seat_is_listed_eligible() {
    // The Verus contract (#79) pins the
    // listed-eligible seat return branch
    // being chosen to exactly the
    // seat being listed eligible. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in its next-eligible
    // clockwise search: a listed
    // eligible seat is returned; a
    // seat not listed eligible
    // never is.
    assert!(listed_eligible_seat_return_is_chosen(true));
    assert!(!listed_eligible_seat_return_is_chosen(false));
}

#[test]
fn multiway_first_actor_is_chosen_exactly_when_the_hand_is_not_heads_up() {
    // The Verus contract (#79) pins the
    // multiway first-actor branch
    // being chosen to exactly the
    // hand not being heads-up. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at the deal: a multiway
    // hand starts preflop action
    // clockwise from the big blind,
    // and a heads-up hand never
    // does.
    assert!(multiway_first_actor_is_chosen(false));
    assert!(!multiway_first_actor_is_chosen(true));
}

#[test]
fn turn_advance_is_chosen_exactly_when_the_street_is_not_ready() {
    // The Verus contract (#79) pins the
    // turn-advance branch being chosen
    // to exactly the street not being
    // ready to close. These cases pin
    // the same answer at the API the
    // Hold'em module calls after an
    // action: a street still owing
    // action advances the turn, and a
    // ready street never does.
    assert!(turn_advance_is_chosen(false));
    assert!(!turn_advance_is_chosen(true));
}

#[test]
fn all_in_runout_is_chosen_exactly_when_betting_does_not_resume() {
    // The Verus contract (#79) pins the
    // all-in runout branch being chosen
    // to exactly betting not resuming
    // on the new street. These cases
    // pin the same answer at the API
    // the Hold'em module calls when a
    // street closes: a street no seat
    // can act on runs out at once, and
    // a street where betting resumes
    // never does.
    assert!(all_in_runout_is_chosen(false));
    assert!(!all_in_runout_is_chosen(true));
}

#[test]
fn multiway_blind_seats_is_chosen_exactly_when_the_hand_is_not_heads_up() {
    // The Verus contract (#79) pins the
    // multiway blind-seats branch being
    // chosen to exactly the hand not
    // being heads-up. These cases pin
    // the same answer at the API the
    // Hold'em module calls when seating
    // the blinds: a multiway hand seats
    // the blinds clockwise from the
    // button, and a heads-up hand never
    // does.
    assert!(multiway_blind_seats_is_chosen(false));
    assert!(!multiway_blind_seats_is_chosen(true));
}

#[test]
fn current_pots_empty_fallback_is_chosen_exactly_when_the_decomposition_fails() {
    // The Verus contract (#79) pins the
    // empty-fallback branch being chosen
    // to exactly the contributions not
    // having decomposed. These cases pin
    // the same answer at the API the
    // Hold'em module calls for the
    // current pots: a failed
    // decomposition returns no pots, and
    // a successful one never does.
    assert!(current_pots_empty_fallback_is_chosen(false));
    assert!(!current_pots_empty_fallback_is_chosen(true));
}

#[test]
fn wager_range_absent_is_chosen_exactly_when_no_wager_may_be_offered() {
    // The Verus contract (#79) pins the
    // absent wager-range branch being
    // chosen to exactly no wager may be
    // offered. These cases pin the same
    // answer at the API the Hold'em
    // module calls for the legal
    // options: no wager may be offered
    // offers no range, and a wager that
    // may be offered never does.
    assert!(wager_range_absent_is_chosen(false));
    assert!(!wager_range_absent_is_chosen(true));
}

#[test]
fn wager_ceiling_absent_is_chosen_exactly_when_no_wager_may_be_offered() {
    // The Verus contract (#79) pins the
    // absent wager-ceiling branch being
    // chosen to exactly no wager may be
    // offered. These cases pin the same
    // answer at the API the Hold'em
    // module calls for wager handling:
    // no wager may be offered computes
    // no ceiling, and a wager that may
    // be offered never does.
    assert!(wager_ceiling_absent_is_chosen(false));
    assert!(!wager_ceiling_absent_is_chosen(true));
}

#[test]
fn river_aggressor_record_absent_is_chosen_exactly_when_the_wager_is_not_on_the_river() {
    // The Verus contract (#79) pins the
    // absent river-aggressor record
    // branch being chosen to exactly
    // the wager not being on the
    // river. These cases pin the same
    // answer at the API the Hold'em
    // module calls for wager handling:
    // a non-river wager records no
    // river aggressor, and a river
    // wager never does.
    assert!(river_aggressor_record_absent_is_chosen(false));
    assert!(!river_aggressor_record_absent_is_chosen(true));
}

#[test]
fn excess_return_absent_is_chosen_exactly_when_no_excess_is_present() {
    // The Verus contract (#79) pins the
    // absent excess-return branch
    // being chosen to exactly no
    // uncalled excess being present.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls when closing a street: a
    // street with no excess returns
    // nothing, and a street with an
    // excess never does.
    assert!(excess_return_absent_is_chosen(false));
    assert!(!excess_return_absent_is_chosen(true));
}

#[test]
fn hole_card_evaluation_absent_is_chosen_exactly_when_no_hole_entry_is_present() {
    // The Verus contract (#79) pins the
    // absent hole-card evaluation branch
    // being chosen to exactly no
    // hole-card entry being present.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls when ranking showdown
    // contenders: a contender with no
    // entry is passed over unranked,
    // and a contender with an entry
    // never is.
    assert!(hole_card_evaluation_absent_is_chosen(false));
    assert!(!hole_card_evaluation_absent_is_chosen(true));
}

#[test]
fn ranked_seat_reveal_absent_is_chosen_exactly_when_no_rank_entry_is_present() {
    // The Verus contract (#79) pins the
    // absent ranked-seat reveal branch
    // being chosen to exactly no rank
    // entry being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls in show
    // order: a seat with no entry is
    // passed over without a
    // reveal/muck decision, and a seat
    // with an entry never is.
    assert!(ranked_seat_reveal_absent_is_chosen(false));
    assert!(!ranked_seat_reveal_absent_is_chosen(true));
}

#[test]
fn top_seat_update_absent_is_chosen_exactly_when_not_a_new_top() {
    // The Verus contract (#79) pins the
    // absent top-seat update branch
    // being chosen to exactly the bet
    // not being a new top. These cases
    // pin the same answer at the API
    // the Hold'em module calls in the
    // uncalled-excess scan: a bet that
    // is not a new top leaves the
    // recorded top seat unchanged, and
    // a new top never does.
    assert!(top_seat_update_absent_is_chosen(false));
    assert!(!top_seat_update_absent_is_chosen(true));
}

#[test]
fn last_kept_update_absent_is_chosen_exactly_when_level_dropped() {
    // The Verus contract (#79) pins the
    // absent last-kept update branch
    // being chosen to exactly the level
    // being dropped. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `decompose`: a dropped level
    // leaves the last kept level
    // unchanged, and a kept level
    // never does.
    assert!(last_kept_update_absent_is_chosen(false));
    assert!(!last_kept_update_absent_is_chosen(true));
}

#[test]
fn final_run_flush_absent_is_chosen_exactly_when_no_run_open() {
    // The Verus contract (#79) pins the
    // absent final-run flush branch
    // being chosen to exactly no run
    // being open. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `decompose`: no open run builds
    // no final layer, and an open run
    // never does.
    assert!(final_run_flush_absent_is_chosen(false));
    assert!(!final_run_flush_absent_is_chosen(true));
}

#[test]
fn segment_starts_new_run_absent_is_chosen_exactly_when_merging() {
    // The Verus contract (#79) pins the
    // absent new-run branch being
    // chosen to exactly the segment
    // merging into the open run.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `decompose`: a merging
    // segment leaves the run open with
    // no flush or reset, and a
    // non-merging segment never does.
    assert!(segment_starts_new_run_absent_is_chosen(true));
    assert!(!segment_starts_new_run_absent_is_chosen(false));
}

#[test]
fn open_run_flush_absent_is_chosen_exactly_when_merging_or_no_run_open() {
    // The Verus contract (#79) pins the
    // absent open-run flush branch
    // being chosen to exactly a
    // merging segment or no open
    // run. These cases pin the same
    // answer at the API the Hold'em
    // module calls in `decompose`:
    // a merging segment and a first
    // segment with no open run flush
    // no layer, and a non-merging
    // segment over an open run
    // never does.
    assert!(open_run_flush_absent_is_chosen(true, true));
    assert!(open_run_flush_absent_is_chosen(true, false));
    assert!(open_run_flush_absent_is_chosen(false, false));
    assert!(!open_run_flush_absent_is_chosen(false, true));
}

#[test]
fn button_refusal_absent_is_chosen_exactly_when_button_seated() {
    // The Verus contract (#79) pins the
    // absent button-refusal branch
    // being chosen to exactly a
    // seated button. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `decompose`: a seated button
    // raises no refusal and proceeds
    // to the folded entries, and an
    // unseated button never does.
    assert!(button_refusal_absent_is_chosen(true));
    assert!(!button_refusal_absent_is_chosen(false));
}

#[test]
fn decompose_entry_refusal_absent_is_chosen_exactly_when_entry_admissible() {
    // The Verus contract (#79) pins the
    // absent decompose-entry refusal
    // branch being chosen to exactly
    // an admissible entry. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `decompose` at all three entry
    // gates: an admissible entry
    // raises no refusal and is
    // recorded, and an inadmissible
    // entry never does.
    assert!(decompose_entry_refusal_absent_is_chosen(true));
    assert!(!decompose_entry_refusal_absent_is_chosen(false));
}

#[test]
fn empty_decompose_absent_is_chosen_exactly_when_level_remains() {
    // The Verus contract (#79) pins the
    // absent empty-decompose branch
    // being chosen to exactly a
    // remaining level. These cases pin
    // the same answer at the API the
    // Hold'em module calls in
    // `decompose`: a remaining level
    // proceeds to slicing, and no
    // level never does.
    assert!(empty_decompose_absent_is_chosen(true));
    assert!(!empty_decompose_absent_is_chosen(false));
}

#[test]
fn empty_credit_absent_is_chosen_exactly_when_credit_holds_chips() {
    // The Verus contract (#79) pins the
    // absent empty-credit branch
    // being chosen to exactly a
    // credit holding chips. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in `add_credit`: a
    // positive credit proceeds to
    // accumulation, and a zero
    // credit never does.
    assert!(empty_credit_absent_is_chosen(true));
    assert!(!empty_credit_absent_is_chosen(false));
}

#[test]
fn refund_credit_absent_is_chosen_exactly_when_no_refund_seat_present() {
    // The Verus contract (#79) pins the
    // absent refund-credit branch
    // being chosen to exactly no
    // refund seat being named. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in `credits`: a pot
    // naming no refund seat proceeds
    // to winner validation and
    // splitting, and a pot naming
    // one never does.
    assert!(refund_credit_absent_is_chosen(false));
    assert!(!refund_credit_absent_is_chosen(true));
}

#[test]
fn layer_refund_absent_is_chosen_exactly_when_multi_contributor_with_eligible_contender() {
    // The Verus contract (#79) pins the
    // absent layer-refund branch
    // being chosen to exactly a
    // multi-contributor layer with
    // an eligible contender. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in `finish_layer`: such
    // a layer proceeds to winner
    // selection, and every refund
    // shape never does.
    assert!(layer_refund_absent_is_chosen(false, true));
    assert!(!layer_refund_absent_is_chosen(true, true));
    assert!(!layer_refund_absent_is_chosen(true, false));
    assert!(!layer_refund_absent_is_chosen(false, false));
}

#[test]
fn winnerless_pot_absent_is_chosen_exactly_when_pot_names_a_winner() {
    // The Verus contract (#79) pins the
    // absent winnerless-pot branch
    // being chosen to exactly a pot
    // naming at least one winner.
    // These cases pin the same
    // answer at the API the Hold'em
    // module calls in `credits`:
    // such a pot proceeds to winner
    // validation and splitting, and
    // a winnerless pot never does.
    assert!(winnerless_pot_absent_is_chosen(true));
    assert!(!winnerless_pot_absent_is_chosen(false));
}

#[test]
fn winner_refusal_absent_is_chosen_exactly_when_winner_is_admissible() {
    // The Verus contract (#79) pins the
    // absent winner-refusal branch
    // being chosen to exactly an
    // admissible winner. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `credits`: such a winner
    // proceeds to be counted toward
    // the split, and an inadmissible
    // winner never does.
    assert!(winner_refusal_absent_is_chosen(true));
    assert!(!winner_refusal_absent_is_chosen(false));
}

#[test]
fn refund_pot_refusal_absent_is_chosen_exactly_when_refund_pot_is_admissible() {
    // The Verus contract (#79) pins the
    // absent refund-pot-refusal branch
    // being chosen to exactly an
    // admissible refund pot. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in `credits`: such a pot
    // proceeds to be credited to the
    // refund seat, and an
    // inadmissible refund pot never
    // does.
    assert!(refund_pot_refusal_absent_is_chosen(true));
    assert!(!refund_pot_refusal_absent_is_chosen(false));
}

#[test]
fn check_refusal_absent_is_chosen_exactly_when_check_is_free() {
    // The Verus contract (#79) pins the
    // absent check-refusal branch being
    // chosen to exactly a free check.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls in `act`: such a check
    // proceeds to be recorded, and a
    // check that is not free never
    // does.
    assert!(check_refusal_absent_is_chosen(true));
    assert!(!check_refusal_absent_is_chosen(false));
}

#[test]
fn call_refusal_absent_is_chosen_exactly_when_call_payment_present() {
    // The Verus contract (#79) pins the
    // absent call-refusal branch being
    // chosen to exactly a present call
    // payment. These cases pin the same
    // answer at the API the Hold'em
    // module calls in `act`: such a call
    // proceeds to be paid into the pot,
    // and a call with no payment present
    // never does.
    assert!(call_refusal_absent_is_chosen(true));
    assert!(!call_refusal_absent_is_chosen(false));
}

#[test]
fn fold_refusal_absent_is_chosen_exactly_when_seat_owes_chips() {
    // The Verus contract (#79) pins the
    // absent fold-refusal branch being
    // chosen to exactly a seat owing
    // chips. These cases pin the same
    // answer at the API the Hold'em
    // module calls in `act`: such a fold
    // proceeds to be recorded, and a
    // fold owing no chips never does.
    assert!(fold_refusal_absent_is_chosen(true));
    assert!(!fold_refusal_absent_is_chosen(false));
}

#[test]
fn wager_refusal_absent_is_chosen_exactly_when_wager_admissible() {
    // The Verus contract (#79) pins the
    // absent wager-refusal branch being
    // chosen to exactly an admissible
    // wager. These cases pin the same
    // answer at the API the Hold'em
    // module calls in `check_wager`:
    // such a wager proceeds to its
    // additional-chips computation, and
    // an inadmissible wager never does.
    assert!(wager_refusal_absent_is_chosen(true));
    assert!(!wager_refusal_absent_is_chosen(false));
}

#[test]
fn board_refusal_absent_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the
    // absent board-refusal branch being
    // chosen to exactly a complete
    // board. These cases pin the same
    // answer at the API the Hold'em
    // module calls in `showdown`: such
    // a board proceeds to conversion
    // and the hole-hand checks, and an
    // incomplete board never does.
    assert!(board_refusal_absent_is_chosen(true));
    assert!(!board_refusal_absent_is_chosen(false));
}

#[test]
fn hole_hand_refusal_absent_is_chosen_exactly_when_hole_hand_complete() {
    // The Verus contract (#79) pins the
    // absent hole-hand-refusal branch
    // being chosen to exactly a complete
    // hole hand. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `showdown`: such a hand proceeds
    // to conversion and collection for
    // evaluation, and an incomplete
    // hole hand never does.
    assert!(hole_hand_refusal_absent_is_chosen(true));
    assert!(!hole_hand_refusal_absent_is_chosen(false));
}

#[test]
fn all_in_refusal_absent_is_chosen_exactly_when_all_in_admissible() {
    // The Verus contract (#79) pins the
    // absent all-in-refusal branch
    // being chosen to exactly an
    // admissible all-in. These cases
    // pin the same answer at the API
    // the Hold'em module calls in its
    // all-in arm: such an all-in
    // proceeds to the call/wager
    // branch choice, and an
    // inadmissible all-in never does.
    assert!(all_in_refusal_absent_is_chosen(true));
    assert!(!all_in_refusal_absent_is_chosen(false));
}

#[test]
fn config_refusal_absent_is_chosen_exactly_when_config_valid() {
    // The Verus contract (#79) pins the
    // absent config-refusal branch
    // being chosen to exactly a
    // valid config. These cases
    // pin the same answer at the API
    // the Hold'em module calls at its
    // `Config::validate` outer gate:
    // such a config validates, and an
    // invalid config never does.
    assert!(config_refusal_absent_is_chosen(true));
    assert!(!config_refusal_absent_is_chosen(false));
}

#[test]
fn configured_button_deal_refusal_absent_is_chosen_exactly_when_deal_admissible() {
    // The Verus contract (#79) pins the
    // absent configured-button-deal-
    // refusal branch being chosen to
    // exactly an admissible configured
    // button deal. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // `deal_with_button` outer gate:
    // such a deal proceeds, and an
    // inadmissible deal never does.
    assert!(configured_button_deal_refusal_absent_is_chosen(true));
    assert!(!configured_button_deal_refusal_absent_is_chosen(false));
}

#[test]
fn configured_deal_refusal_absent_is_chosen_exactly_when_deal_admissible() {
    // The Verus contract (#79) pins the
    // absent configured-deal-refusal
    // branch being chosen to
    // exactly an admissible configured
    // deal. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // `deal` outer gate: such a
    // deal proceeds to the button
    // draw, and an inadmissible
    // deal never does.
    assert!(configured_deal_refusal_absent_is_chosen(true));
    assert!(!configured_deal_refusal_absent_is_chosen(false));
}

#[test]
fn live_action_refusal_absent_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // absent live-action-refusal
    // branch being chosen to
    // exactly an admissible live
    // action. These cases pin the
    // same answer at the API the
    // Hold'em module calls at its
    // `apply` outer gate: such an
    // action proceeds, and an
    // inadmissible live action
    // never does.
    assert!(live_action_refusal_absent_is_chosen(true));
    assert!(!live_action_refusal_absent_is_chosen(false));
}

#[test]
fn live_legal_options_refusal_absent_is_chosen_exactly_when_listing_admissible() {
    // The Verus contract (#79) pins the
    // absent live-legal-options-refusal
    // branch being chosen to
    // exactly an admissible live
    // legal-options listing. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls at its `legal_options`
    // gate: such a listing proceeds
    // to list the seat's exact
    // options, and an inadmissible
    // live listing never does.
    assert!(live_legal_options_refusal_absent_is_chosen(true));
    assert!(!live_legal_options_refusal_absent_is_chosen(false));
}

#[test]
fn deal_wrong_seat_count_refusal_absent_is_chosen_exactly_when_seat_count_valid() {
    // The Verus contract (#79) pins the
    // absent deal wrong-seat-count-refusal
    // branch being chosen to
    // exactly a valid seat count.
    // These cases pin the same
    // answer at the API the
    // Hold'em module calls at its
    // `deal` gate: a valid seat
    // count proceeds to draw the
    // button, and an invalid seat
    // count never does.
    assert!(deal_wrong_seat_count_refusal_absent_is_chosen(true));
    assert!(!deal_wrong_seat_count_refusal_absent_is_chosen(false));
}

#[test]
fn candidate_seat_return_absent_is_chosen_exactly_when_the_seat_is_not_a_candidate() {
    // The Verus contract (#79) pins the
    // absent candidate-seat-return
    // branch being chosen to
    // exactly a non-candidate seat.
    // These cases pin the same
    // answer at the API the
    // Hold'em module calls in its
    // clockwise next-turn search: a
    // non-candidate seat advances
    // the search, and a candidate
    // seat never does.
    assert!(candidate_seat_return_absent_is_chosen(false));
    assert!(!candidate_seat_return_absent_is_chosen(true));
}

#[test]
fn listed_eligible_seat_return_absent_is_chosen_exactly_when_the_seat_is_not_listed_eligible() {
    // The Verus contract (#79) pins the
    // absent listed-eligible-seat-return
    // branch being chosen to
    // exactly a seat that is not
    // listed eligible. These
    // cases pin the same answer
    // at the API the Hold'em
    // module calls in its
    // clockwise next-eligible
    // search: a seat that is not
    // listed eligible advances
    // the search, and a
    // listed-eligible seat never
    // does.
    assert!(listed_eligible_seat_return_absent_is_chosen(false));
    assert!(!listed_eligible_seat_return_absent_is_chosen(true));
}

#[test]
fn absent_turn_runout_absent_is_chosen_exactly_when_the_turn_is_not_absent() {
    // The Verus contract (#79) pins the
    // absent absent-turn-runout
    // branch being chosen to
    // exactly a turn that is not
    // absent. These cases pin
    // the same answer at the
    // API the Hold'em module
    // calls at the deal: a seat
    // holding the turn proceeds
    // to betting, and an absent
    // turn never does.
    assert!(absent_turn_runout_absent_is_chosen(false));
    assert!(!absent_turn_runout_absent_is_chosen(true));
}

#[test]
fn fold_win_absent_is_chosen_exactly_when_it_is_not_a_fold_win() {
    // The Verus contract (#79) pins the
    // absent fold-win branch
    // being chosen to exactly
    // not a fold win. These
    // cases pin the same answer
    // at the API the Hold'em
    // module calls at the
    // street close: multiple
    // contenders proceed to the
    // street reset, and a fold
    // win never does.
    assert!(fold_win_absent_is_chosen(false));
    assert!(!fold_win_absent_is_chosen(true));
}

#[test]
fn river_showdown_absent_is_chosen_exactly_when_the_close_is_not_the_river() {
    // The Verus contract (#79) pins the
    // absent river-showdown
    // branch being chosen to
    // exactly not a river
    // close. These cases pin
    // the same answer at the
    // API the Hold'em module
    // calls at the street
    // close: a non-river close
    // advances to the next
    // street, and a river close
    // never does.
    assert!(river_showdown_absent_is_chosen(false));
    assert!(!river_showdown_absent_is_chosen(true));
}

#[test]
fn excess_virtual_return_absent_is_chosen_exactly_when_the_return_is_not_admissible() {
    // The Verus contract (#79) pins the
    // absent virtual
    // excess-return branch
    // being chosen to exactly
    // the return not being
    // admissible. These cases
    // pin the same answer at
    // the API the Hold'em
    // module calls in
    // `current_pots`: a return
    // that is not admissible
    // leaves every
    // contribution unchanged,
    // and an admissible
    // return never does.
    assert!(excess_virtual_return_absent_is_chosen(false));
    assert!(!excess_virtual_return_absent_is_chosen(true));
}

#[test]
fn check_offer_absent_is_chosen_exactly_when_the_check_is_not_free() {
    // The Verus contract (#79) pins the
    // absent check-offer branch
    // being chosen to exactly
    // the check not being free.
    // These cases pin the same
    // answer at the API the
    // Hold'em module calls in
    // `legal_actions`: a check
    // that is not free lists no
    // Check action, and a free
    // check never does.
    assert!(check_offer_absent_is_chosen(false));
    assert!(!check_offer_absent_is_chosen(true));
}

#[test]
fn call_offer_absent_is_chosen_exactly_when_there_is_no_call_amount() {
    // The Verus contract (#79) pins the
    // absent call-offer branch
    // being chosen to exactly
    // no call amount. These
    // cases pin the same answer
    // at the API the Hold'em
    // module calls in
    // `legal_actions`: no call
    // amount lists no Call
    // action, and a present
    // call amount never does.
    assert!(call_offer_absent_is_chosen(None));
    assert!(!call_offer_absent_is_chosen(Some(1)));
    assert!(!call_offer_absent_is_chosen(Some(50)));
}

#[test]
fn fold_offer_absent_is_chosen_exactly_when_no_fold_is_offered() {
    // The Verus contract (#79) pins the
    // absent fold-offer branch
    // being chosen to exactly
    // no fold being offered.
    // These cases pin the same
    // answer at the API the
    // Hold'em module calls in
    // `legal_actions`: no fold
    // offered lists no Fold
    // action, and an offered
    // fold never does.
    assert!(fold_offer_absent_is_chosen(false));
    assert!(!fold_offer_absent_is_chosen(true));
}

#[test]
fn wager_offer_absent_is_chosen_exactly_when_there_is_no_wager_range() {
    // The Verus contract (#79) pins the
    // absent wager-offer branch
    // being chosen to exactly
    // no wager range. These
    // cases pin the same answer
    // at the API the Hold'em
    // module calls in
    // `legal_actions`: no wager
    // range lists no WagerTo
    // action, and a present
    // wager range never does.
    assert!(wager_offer_absent_is_chosen(None));
    assert!(!wager_offer_absent_is_chosen(Some((1, 1))));
    assert!(!wager_offer_absent_is_chosen(Some((50, 100))));
}

#[test]
fn all_in_offer_absent_is_chosen_exactly_when_there_is_no_all_in_total() {
    // The Verus contract (#79) pins the
    // absent all-in-offer branch
    // being chosen to exactly
    // no all-in total. These
    // cases pin the same answer
    // at the API the Hold'em
    // module calls in
    // `legal_actions`: no all-in
    // total lists no AllIn
    // action, and a present
    // all-in total never does.
    assert!(all_in_offer_absent_is_chosen(None));
    assert!(!all_in_offer_absent_is_chosen(Some(1)));
    assert!(!all_in_offer_absent_is_chosen(Some(100)));
}

#[test]
fn river_aggressor_shows_first_absent_is_chosen_exactly_when_not_present_and_listed() {
    // The Verus contract (#79) pins the
    // absent river-aggressor-shows-first
    // branch being chosen to exactly
    // no present, listed river
    // aggressor. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: no
    // aggressor, or an unlisted one,
    // falls back to the clockwise
    // search, and a present, listed
    // aggressor never does.
    assert!(!river_aggressor_shows_first_absent_is_chosen(true, true));
    assert!(river_aggressor_shows_first_absent_is_chosen(true, false));
    assert!(river_aggressor_shows_first_absent_is_chosen(false, true));
    assert!(river_aggressor_shows_first_absent_is_chosen(false, false));
}

#[test]
fn contender_drop_absent_is_chosen_exactly_when_rankable() {
    // The Verus contract (#79) pins the
    // absent contender-drop branch
    // being chosen to exactly a
    // rankable contender. These cases
    // pin the same answer at the API
    // the Hold'em module calls in
    // `evaluate_showdown`: an
    // admissible contender with hole
    // cards proceeds to evaluation,
    // and a contender failing either
    // half never does.
    assert!(contender_drop_absent_is_chosen(true, true));
    assert!(!contender_drop_absent_is_chosen(true, false));
    assert!(!contender_drop_absent_is_chosen(false, true));
    assert!(!contender_drop_absent_is_chosen(false, false));
}

#[test]
fn show_seat_drop_absent_is_chosen_exactly_when_ranked() {
    // The Verus contract (#79) pins the
    // absent show-seat-drop branch
    // being chosen to exactly a
    // ranked seat in show order.
    // These cases pin the same
    // answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: a
    // ranked seat proceeds to the
    // reveal/muck decision, and
    // an unranked seat never does.
    assert!(show_seat_drop_absent_is_chosen(true));
    assert!(!show_seat_drop_absent_is_chosen(false));
}

#[test]
fn empty_showdown_absent_is_chosen_exactly_when_some_ranked() {
    // The Verus contract (#79) pins the
    // absent empty-showdown branch
    // being chosen to exactly at
    // least one contender being
    // ranked. These cases pin the
    // same answer at the API the
    // Hold'em module calls in
    // `evaluate_showdown`: a ranked
    // contender proceeds to show
    // order and reveal, and no
    // ranked contender never does.
    assert!(empty_showdown_absent_is_chosen(true));
    assert!(!empty_showdown_absent_is_chosen(false));
}

#[test]
fn show_order_entry_absent_is_chosen_exactly_when_unlisted() {
    // The Verus contract (#79) pins the
    // absent show-order-entry branch
    // being chosen to exactly the
    // scanned seat occurring nowhere
    // among the contenders. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls in `show_order`: an
    // unlisted seat is skipped while
    // the scan advances, and a listed
    // contender never is.
    assert!(show_order_entry_absent_is_chosen(0));
    assert!(!show_order_entry_absent_is_chosen(1));
    assert!(!show_order_entry_absent_is_chosen(2));
}

#[test]
fn contender_listing_absent_is_chosen_exactly_when_folded() {
    // The Verus contract (#79) pins the
    // absent contender-listing branch
    // being chosen to exactly the seat
    // having folded. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // folded-seat lists in
    // `current_pots` and at showdown
    // settlement: a folded seat is
    // listed among the folded seats,
    // and a contender never is.
    assert!(contender_listing_absent_is_chosen(true));
    assert!(!contender_listing_absent_is_chosen(false));
}

#[test]
fn eligible_seat_absent_is_chosen_exactly_when_chipless() {
    // The Verus contract (#79) pins the
    // absent eligible-seat branch being
    // chosen to exactly the seat
    // holding no chips. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // sit-out marking at the deal: a
    // chipless seat is marked folded,
    // and a seat holding chips never
    // is.
    assert!(eligible_seat_absent_is_chosen(0));
    assert!(!eligible_seat_absent_is_chosen(1));
    assert!(!eligible_seat_absent_is_chosen(2));
    assert!(!eligible_seat_absent_is_chosen(u64::MAX));
}

#[test]
fn winner_absent_is_chosen_exactly_when_no_winner() {
    // The Verus contract (#79) pins the
    // absent winner branch being
    // chosen to exactly the pot
    // naming no winner. These cases
    // pin the same answer at the API
    // the Hold'em module calls for
    // its holds-chips gating in
    // `credits`: a winnerless pot
    // computes the holds-chips half,
    // and a pot naming a winner
    // never does.
    assert!(winner_absent_is_chosen(false));
    assert!(!winner_absent_is_chosen(true));
}

#[test]
fn winner_duplicate_absent_is_chosen_exactly_when_not_duplicate() {
    // The Verus contract (#79) pins the
    // absent duplicate-winner branch
    // being chosen to exactly the
    // winner not being a duplicate.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its eligibility gating
    // in `credits`: a non-duplicate
    // winner computes the eligibility
    // half, and a repeated winner
    // never does.
    assert!(winner_duplicate_absent_is_chosen(false));
    assert!(!winner_duplicate_absent_is_chosen(true));
}

#[test]
fn eligible_contender_scan_absent_is_chosen_exactly_when_single_contributor() {
    // The Verus contract (#79) pins the
    // absent eligible-contender scan
    // branch being chosen to exactly
    // the layer having a single
    // contributor. These cases pin the
    // same answer at the API the
    // Hold'em module calls for its
    // eligible-contender gating in
    // `finish_layer`: a
    // single-contributor layer never
    // computes the eligible-contender
    // half, and a multi-contributor
    // layer always does.
    assert!(eligible_contender_scan_absent_is_chosen(true));
    assert!(!eligible_contender_scan_absent_is_chosen(false));
}

#[test]
fn may_raise_reopening_scan_is_chosen_exactly_when_seated() {
    // The Verus contract (#79) pins the
    // reopening scan branch being
    // chosen to exactly the seat being
    // seated. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its reopening
    // gating in `State::may_raise`: a
    // seated seat always computes the
    // reopening half, and an unseated
    // seat never does, so it never
    // indexes per-seat state.
    assert!(may_raise_reopening_scan_is_chosen(true));
    assert!(!may_raise_reopening_scan_is_chosen(false));
}

#[test]
fn live_legal_options_live_turn_scan_is_chosen_exactly_when_listing_admissible() {
    // The Verus contract (#79) pins the
    // live-turn scan branch being
    // chosen to exactly the listing
    // being admissible. These cases
    // pin the same answer at the API
    // the Hold'em module calls for
    // its live-turn gating in
    // `Holdem::legal_options`: an
    // admissible listing always
    // computes the live-turn half,
    // and an inadmissible listing
    // never does.
    assert!(live_legal_options_live_turn_scan_is_chosen(true));
    assert!(!live_legal_options_live_turn_scan_is_chosen(false));
}

#[test]
fn live_action_live_turn_scan_is_chosen_exactly_when_action_admissible() {
    // The Verus contract (#79) pins the
    // live-turn scan branch being
    // chosen to exactly the action
    // being admissible. These cases
    // pin the same answer at the API
    // the Hold'em module calls for
    // its live-turn gating in
    // `Holdem::apply`: an admissible
    // action always computes the
    // live-turn half, and an
    // inadmissible action never does.
    assert!(live_action_live_turn_scan_is_chosen(true));
    assert!(!live_action_live_turn_scan_is_chosen(false));
}

#[test]
fn showdown_reveal_scan_is_chosen_exactly_when_owner_seated() {
    // The Verus contract (#79) pins the
    // reveal scan branch being chosen
    // to exactly the owner being
    // seated. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its reveal
    // gating in `Holdem::card_visible`:
    // a seated owner always computes
    // the reveal half, and an unseated
    // owner never does.
    assert!(showdown_reveal_scan_is_chosen(true));
    assert!(!showdown_reveal_scan_is_chosen(false));
}

#[test]
fn excess_contributor_scan_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // contributor scan branch being
    // chosen to exactly an uncalled
    // excess being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // contributor gating in
    // `Holdem::current_pots`: a present
    // excess always computes the
    // contributor half, and no excess
    // never does.
    assert!(excess_contributor_scan_is_chosen(true));
    assert!(!excess_contributor_scan_is_chosen(false));
}

#[test]
fn excess_entry_lookup_scan_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // entry lookup scan branch being
    // chosen to exactly an uncalled
    // excess being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // entry lookup gating in
    // `Holdem::current_pots`: a present
    // excess always computes the
    // entry lookup scan, and no excess
    // never does.
    assert!(excess_entry_lookup_scan_is_chosen(true));
    assert!(!excess_entry_lookup_scan_is_chosen(false));
}

#[test]
fn wager_min_target_listing_is_chosen_exactly_when_wager_present() {
    // The Verus contract (#79) pins the
    // minimum-target listing branch
    // being chosen to exactly a wager
    // range being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // minimum-target listing gating in
    // `legal_actions`: a present wager
    // range always computes the
    // minimum-target listing, and no
    // wager range never does.
    assert!(wager_min_target_listing_is_chosen(true));
    assert!(!wager_min_target_listing_is_chosen(false));
}

#[test]
fn excess_destructuring_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // destructuring branch being
    // chosen to exactly an uncalled
    // excess being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // destructuring gating in
    // `Holdem::current_pots`: a present
    // excess always computes the
    // destructuring, and no excess
    // never does.
    assert!(excess_destructuring_is_chosen(true));
    assert!(!excess_destructuring_is_chosen(false));
}

#[test]
fn excess_entry_binding_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // entry-binding branch being chosen
    // to exactly an uncalled excess
    // being present. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // entry-binding gating in
    // `Holdem::current_pots`: a present
    // excess always computes the entry
    // binding, and no excess never
    // does.
    assert!(excess_entry_binding_is_chosen(true));
    assert!(!excess_entry_binding_is_chosen(false));
}

#[test]
fn excess_contribution_update_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // contribution-update branch being
    // chosen to exactly an uncalled
    // excess being present. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // contribution-update gating in
    // `Holdem::current_pots`: a present
    // excess always computes the
    // contribution update, and no
    // excess never does.
    assert!(excess_contribution_update_is_chosen(true));
    assert!(!excess_contribution_update_is_chosen(false));
}

#[test]
fn excess_return_computation_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // excess-return computation branch
    // being chosen to exactly an
    // uncalled excess being present.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its excess-return
    // computation gating in
    // `Holdem::current_pots`: a present
    // excess always computes the
    // excess return, and no excess
    // never does.
    assert!(excess_return_computation_is_chosen(true));
    assert!(!excess_return_computation_is_chosen(false));
}

#[test]
fn excess_entry_assignment_is_chosen_exactly_when_excess_present() {
    // The Verus contract (#79) pins the
    // excess entry assignment branch
    // being chosen to exactly an
    // uncalled excess being present.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its excess entry
    // assignment gating in
    // `Holdem::current_pots`: a present
    // excess always assigns the
    // virtual return into the entry,
    // and no excess never does.
    assert!(excess_entry_assignment_is_chosen(true));
    assert!(!excess_entry_assignment_is_chosen(false));
}

#[test]
fn current_pots_winners_clearing_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // winners-clearing step being chosen
    // to exactly the contributions
    // having decomposed. These cases
    // pin the same answer at the API
    // the Hold'em module calls for its
    // winners-clearing gating in
    // `Holdem::current_pots`: a
    // successful decomposition always
    // clears the decomposed pots'
    // winners, and a failed one never
    // does.
    assert!(current_pots_winners_clearing_is_chosen(true));
    assert!(!current_pots_winners_clearing_is_chosen(false));
}

#[test]
fn current_pots_decomposed_return_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // decomposed-pots return step being
    // chosen to exactly the
    // contributions having decomposed.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its decomposed-pots
    // return gating in
    // `Holdem::current_pots`: a
    // successful decomposition always
    // returns the decomposed pots, and
    // a failed one never does.
    assert!(current_pots_decomposed_return_is_chosen(true));
    assert!(!current_pots_decomposed_return_is_chosen(false));
}

#[test]
fn current_pots_decomposed_extraction_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // decomposed-pots extraction step
    // being chosen to exactly the
    // contributions having decomposed.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its decomposed-pots
    // extraction gating in
    // `Holdem::current_pots`: a
    // successful decomposition always
    // extracts the decomposed pots,
    // and a failed one never does.
    assert!(current_pots_decomposed_extraction_is_chosen(true));
    assert!(!current_pots_decomposed_extraction_is_chosen(false));
}

#[test]
fn current_pots_winners_clear_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // per-pot winners-clear step being
    // chosen to exactly the
    // contributions having decomposed.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its per-pot
    // winners-clear gating in
    // `Holdem::current_pots`: a
    // successful decomposition always
    // clears each decomposed pot's
    // winners, and a failed one never
    // does.
    assert!(current_pots_winners_clear_is_chosen(true));
    assert!(!current_pots_winners_clear_is_chosen(false));
}

#[test]
fn current_pots_winners_clearing_iteration_is_chosen_exactly_when_the_decomposition_succeeds() {
    // The Verus contract (#79) pins the
    // winners-clearing iteration step
    // being chosen to exactly the
    // contributions having decomposed.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its winners-clearing
    // iteration gating in
    // `Holdem::current_pots`: a
    // successful decomposition always
    // enters the per-pot loop, and a
    // failed one never does.
    assert!(current_pots_winners_clearing_iteration_is_chosen(true));
    assert!(!current_pots_winners_clearing_iteration_is_chosen(false));
}

#[test]
fn move_to_pot_street_bet_credit_is_chosen_exactly_when_the_stack_debit_succeeds() {
    // The Verus contract (#79) pins the
    // street-bet credit step being
    // chosen to exactly the stack debit
    // having succeeded. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // street-bet credit gating in
    // `Holdem::move_to_pot`: a
    // successful stack debit always
    // credits the street bet, and a
    // refused one never does.
    assert!(move_to_pot_street_bet_credit_is_chosen(true));
    assert!(!move_to_pot_street_bet_credit_is_chosen(false));
}

#[test]
fn move_to_pot_contribution_credit_is_chosen_exactly_when_the_stack_debit_succeeds() {
    // The Verus contract (#79) pins the
    // contribution credit step being
    // chosen to exactly the stack debit
    // having succeeded. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // contribution credit gating in
    // `Holdem::move_to_pot`: a
    // successful stack debit always
    // credits the contribution, and a
    // refused one never does.
    assert!(move_to_pot_contribution_credit_is_chosen(true));
    assert!(!move_to_pot_contribution_credit_is_chosen(false));
}

#[test]
fn move_to_pot_stack_debit_is_chosen_exactly_when_the_stack_debit_succeeds() {
    // The Verus contract (#79) pins the
    // stack debit step being chosen to
    // exactly the stack debit having
    // succeeded. These cases pin the
    // same answer at the API the
    // Hold'em module calls for its
    // stack debit gating in
    // `Holdem::move_to_pot`: a
    // successful stack debit always
    // debits the stack, and a refused
    // one never does.
    assert!(move_to_pot_stack_debit_is_chosen(true));
    assert!(!move_to_pot_stack_debit_is_chosen(false));
}

#[test]
fn move_to_pot_success_return_is_chosen_exactly_when_the_stack_debit_succeeds() {
    // The Verus contract (#79) pins the
    // success return step being chosen
    // to exactly the stack debit having
    // succeeded. These cases pin the
    // same answer at the API the
    // Hold'em module calls for its
    // success return gating in
    // `Holdem::move_to_pot`: a
    // successful stack debit always
    // returns success, and a refused
    // one never does.
    assert!(move_to_pot_success_return_is_chosen(true));
    assert!(!move_to_pot_success_return_is_chosen(false));
}

#[test]
fn check_wager_additional_chips_is_chosen_exactly_when_the_wager_is_admissible() {
    // The Verus contract (#79) pins the
    // additional-chips computation step
    // being chosen to exactly the wager
    // being admissible. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // additional-chips gating in
    // `Holdem::check_wager`: an
    // admissible wager always computes
    // the additional chips, and a
    // refused one never does.
    assert!(check_wager_additional_chips_is_chosen(true));
    assert!(!check_wager_additional_chips_is_chosen(false));
}

#[test]
fn check_wager_success_return_is_chosen_exactly_when_the_wager_is_admissible() {
    // The Verus contract (#79) pins the
    // success return step being chosen
    // to exactly the wager being
    // admissible. These cases pin the
    // same answer at the API the
    // Hold'em module calls for its
    // success return gating in
    // `Holdem::check_wager`: an
    // admissible wager always returns
    // success, and a refused one never
    // does.
    assert!(check_wager_success_return_is_chosen(true));
    assert!(!check_wager_success_return_is_chosen(false));
}

#[test]
fn check_wager_full_raise_classification_is_chosen_exactly_when_the_wager_is_admissible() {
    // The Verus contract (#79) pins the
    // full-raise classification step
    // being chosen to exactly the wager
    // being admissible. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // full-raise classification gating
    // in `Holdem::check_wager`: an
    // admissible wager always gets
    // classified, and a refused one
    // never does.
    assert!(check_wager_full_raise_classification_is_chosen(true));
    assert!(!check_wager_full_raise_classification_is_chosen(false));
}

#[test]
fn apply_wager_last_full_raise_resize_is_chosen_exactly_when_the_wager_is_full() {
    // The Verus contract (#79) pins the
    // last-full-raise resize step being
    // chosen to exactly the wager being
    // a full raise. These cases pin the
    // same answer at the API the
    // Hold'em module calls for its
    // last-full-raise resize gating in
    // `Holdem::apply_wager`: a full
    // raise always resizes
    // `last_full_raise`, and a short
    // all-in never does.
    assert!(apply_wager_last_full_raise_resize_is_chosen(true));
    assert!(!apply_wager_last_full_raise_resize_is_chosen(false));
}

#[test]
fn apply_wager_last_full_raise_resize_absent_is_chosen_exactly_when_the_wager_is_short() {
    // The Verus contract (#79) pins the
    // absent last-full-raise resize
    // branch being chosen to exactly
    // the wager not being a full
    // raise. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its absent
    // last-full-raise resize gating in
    // `Holdem::apply_wager`: a short
    // all-in always leaves
    // `last_full_raise` unchanged, and
    // a full raise never does.
    assert!(apply_wager_last_full_raise_resize_absent_is_chosen(false));
    assert!(!apply_wager_last_full_raise_resize_absent_is_chosen(true));
}

#[test]
fn apply_wager_current_bet_update_is_chosen_exactly_when_the_target_is_above() {
    // The Verus contract (#79) pins the
    // current-bet update step being
    // chosen to exactly the wager
    // target sitting above the current
    // bet. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its current-bet
    // update gating in
    // `Holdem::apply_wager`: a target
    // above the current bet always
    // moves `current_bet` up to it,
    // and a target not above it never
    // does.
    assert!(apply_wager_current_bet_update_is_chosen(true));
    assert!(!apply_wager_current_bet_update_is_chosen(false));
}

#[test]
fn apply_wager_street_bet_update_is_chosen_exactly_when_the_target_equals_the_street_bet() {
    // The Verus contract (#79) pins the
    // street-bet update step being
    // chosen to exactly the wager
    // target equaling the street bet.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its street-bet update
    // gating in `Holdem::apply_wager`,
    // where `move_to_pot` has already
    // credited `street_bet` up to the
    // target: a target equal to the
    // street bet always records
    // `street_bet` at it, and a target
    // not equal to it never does.
    assert!(apply_wager_street_bet_update_is_chosen(true));
    assert!(!apply_wager_street_bet_update_is_chosen(false));
}

#[test]
fn apply_wager_last_acted_bet_update_is_chosen_exactly_when_the_target_equals_the_street_bet() {
    // The Verus contract (#79) pins the
    // last-acted-bet update step being
    // chosen to exactly the wager
    // target equaling the street bet.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its last-acted-bet
    // update gating in
    // `Holdem::apply_wager`, where the
    // street-bet update step just
    // before it has recorded
    // `street_bet` at the target: a
    // target equal to the street bet
    // always records `last_acted_bet`
    // at it, and a target not equal
    // to it never does.
    assert!(apply_wager_last_acted_bet_update_is_chosen(true));
    assert!(!apply_wager_last_acted_bet_update_is_chosen(false));
}

#[test]
fn apply_wager_last_aggressor_update_is_chosen_exactly_when_the_target_equals_the_current_bet() {
    // The Verus contract (#79) pins the
    // last-aggressor update step being
    // chosen to exactly the wager
    // target equaling the current bet.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its last-aggressor
    // update gating in
    // `Holdem::apply_wager`, where the
    // current-bet update step earlier
    // has recorded `current_bet` at
    // the target: a target equal to
    // the current bet always records
    // the wagering seat as
    // `last_aggressor`, and a target
    // not equal to it never does.
    assert!(apply_wager_last_aggressor_update_is_chosen(true));
    assert!(!apply_wager_last_aggressor_update_is_chosen(false));
}

#[test]
fn close_streets_street_bet_reset_is_chosen_exactly_when_multiple_contenders_remain() {
    // The Verus contract (#79) pins the
    // street-bet reset step being
    // chosen to exactly multiple
    // contenders remaining. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls for its street-bet reset
    // gating in
    // `Holdem::close_streets`, where
    // the fold-win branch earlier
    // has returned for a sole
    // contender: multiple
    // contenders remaining always
    // clears every seat's
    // `street_bet`, and a sole
    // contender never does.
    assert!(close_streets_street_bet_reset_is_chosen(true));
    assert!(!close_streets_street_bet_reset_is_chosen(false));
}

#[test]
fn close_streets_current_bet_reset_is_chosen_exactly_when_multiple_contenders_remain() {
    // The Verus contract (#79) pins the
    // current-bet reset step being
    // chosen to exactly multiple
    // contenders remaining. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls for its current-bet
    // reset gating in
    // `Holdem::close_streets`, where
    // the fold-win branch earlier
    // has returned for a sole
    // contender: multiple
    // contenders remaining always
    // clears `current_bet`, and a
    // sole contender never does.
    assert!(close_streets_current_bet_reset_is_chosen(true));
    assert!(!close_streets_current_bet_reset_is_chosen(false));
}

#[test]
fn close_streets_last_full_raise_reset_is_chosen_exactly_when_multiple_contenders_remain() {
    // The Verus contract (#79) pins the
    // last-full-raise reset step being
    // chosen to exactly multiple
    // contenders remaining. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls for its last-full-raise
    // reset gating in
    // `Holdem::close_streets`, where
    // the fold-win branch earlier
    // has returned for a sole
    // contender: multiple
    // contenders remaining always
    // restores `last_full_raise` to
    // the big blind, and a sole
    // contender never does.
    assert!(close_streets_last_full_raise_reset_is_chosen(true));
    assert!(!close_streets_last_full_raise_reset_is_chosen(false));
}

#[test]
fn close_streets_last_acted_bet_reset_is_chosen_exactly_when_multiple_contenders_remain() {
    // The Verus contract (#79) pins the
    // last-acted-bet reset step being
    // chosen to exactly multiple
    // contenders remaining. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls for its last-acted-bet
    // reset gating in
    // `Holdem::close_streets`, where
    // the fold-win branch earlier
    // has returned for a sole
    // contender: multiple
    // contenders remaining always
    // clears every seat's
    // `last_acted_bet`, and a sole
    // contender never does.
    assert!(close_streets_last_acted_bet_reset_is_chosen(true));
    assert!(!close_streets_last_acted_bet_reset_is_chosen(false));
}

#[test]
fn close_streets_last_aggressor_reset_is_chosen_exactly_when_multiple_contenders_remain() {
    // The Verus contract (#79) pins the
    // last-aggressor reset step being
    // chosen to exactly multiple
    // contenders remaining. These
    // cases pin the same answer at
    // the API the Hold'em module
    // calls for its last-aggressor
    // reset gating in
    // `Holdem::close_streets`, where
    // the fold-win branch earlier
    // has returned for a sole
    // contender: multiple
    // contenders remaining always
    // clears `last_aggressor`, and a
    // sole contender never does.
    assert!(close_streets_last_aggressor_reset_is_chosen(true));
    assert!(!close_streets_last_aggressor_reset_is_chosen(false));
}

#[test]
fn close_streets_river_aggressor_reset_is_chosen_exactly_when_street_is_not_river() {
    // The Verus contract (#79) pins the
    // river-aggressor reset step being
    // chosen to exactly the closing
    // street not being the river.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its river-aggressor
    // reset gating in
    // `Holdem::close_streets`, where
    // the river-showdown branch
    // earlier has returned to
    // showdown for a river close: a
    // non-river close always clears
    // `river_aggressor`, and a river
    // close never does.
    assert!(close_streets_river_aggressor_reset_is_chosen(true));
    assert!(!close_streets_river_aggressor_reset_is_chosen(false));
}

#[test]
fn close_streets_street_advance_is_chosen_exactly_when_street_is_not_river() {
    // The Verus contract (#79) pins the
    // street-advance step being
    // chosen to exactly the closing
    // street not being the river.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its street-advance
    // gating in
    // `Holdem::close_streets`, where
    // the river-showdown branch
    // earlier has returned to
    // showdown for a river close: a
    // non-river close always advances
    // `street` to the next street,
    // and a river close never does.
    assert!(close_streets_street_advance_is_chosen(true));
    assert!(!close_streets_street_advance_is_chosen(false));
}

#[test]
fn close_streets_board_deal_is_chosen_exactly_when_street_is_not_river() {
    // The Verus contract (#79) pins the
    // board-deal step being chosen to
    // exactly the closing street not
    // being the river. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // board-deal gating in
    // `Holdem::close_streets`, where
    // the river-showdown branch
    // earlier has returned to
    // showdown for a river close: a
    // non-river close always deals
    // the board for the newly
    // advanced street, and a river
    // close never does.
    assert!(close_streets_board_deal_is_chosen(true));
    assert!(!close_streets_board_deal_is_chosen(false));
}

#[test]
fn close_streets_board_dealt_event_is_chosen_exactly_when_street_is_not_river() {
    // The Verus contract (#79) pins the
    // BoardDealt event step being chosen
    // to exactly the closing street not
    // being the river. These cases pin
    // the same answer at the API the
    // Hold'em module calls for its
    // BoardDealt-event gating in
    // `Holdem::close_streets`, where
    // the river-showdown branch
    // earlier has returned to
    // showdown for a river close: a
    // non-river close always records
    // the BoardDealt event for the
    // newly advanced street, and a
    // river close never does.
    assert!(close_streets_board_dealt_event_is_chosen(true));
    assert!(!close_streets_board_dealt_event_is_chosen(false));
}

#[test]
fn close_streets_turn_seating_is_chosen_exactly_when_betting_resumes() {
    // The Verus contract (#79) pins the
    // turn-seating step being chosen to
    // exactly betting resuming on the
    // newly advanced street. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its turn-seating gating in
    // `Holdem::close_streets`, where
    // the betting-resumption branch
    // around the step is only entered
    // when betting resumes: resumed
    // betting always seats the turn at
    // the first seat needing action
    // clockwise from the button, and
    // an all-in runout never does.
    assert!(close_streets_turn_seating_is_chosen(true));
    assert!(!close_streets_turn_seating_is_chosen(false));
}

#[test]
fn close_streets_resumption_return_is_chosen_exactly_when_betting_resumes() {
    // The Verus contract (#79) pins the
    // resumption-return step being chosen
    // to exactly betting resuming on the
    // newly advanced street. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its resumption-return gating in
    // `Holdem::close_streets`, where
    // the betting-resumption branch
    // around the step is only entered
    // when betting resumes: resumed
    // betting always returns success
    // after seating the turn, and an
    // all-in runout never does.
    assert!(close_streets_resumption_return_is_chosen(true));
    assert!(!close_streets_resumption_return_is_chosen(false));
}

#[test]
fn close_streets_runout_continuation_is_chosen_exactly_when_betting_does_not_resume() {
    // The Verus contract (#79) pins the
    // runout-continuation step being
    // chosen to exactly betting not
    // resuming on the newly advanced
    // street. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its
    // runout-continuation gating in
    // `Holdem::close_streets`, where
    // the all-in runout branch around
    // the step is only entered when
    // betting does not resume: an
    // all-in runout always loops to
    // close the next street, and
    // resumed betting never does.
    assert!(close_streets_runout_continuation_is_chosen(true));
    assert!(!close_streets_runout_continuation_is_chosen(false));
}

#[test]
fn fold_win_contribution_clear_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // contribution-clearing step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // contribution-clearing gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always clears every
    // seat's contribution after the
    // whole-pot credit, and multiple
    // contenders never do.
    assert!(fold_win_contribution_clear_is_chosen(true));
    assert!(!fold_win_contribution_clear_is_chosen(false));
}

#[test]
fn fold_win_street_bet_clear_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // street-bet-clearing step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // street-bet-clearing gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always clears every
    // seat's street bet after the
    // contribution clearing, and
    // multiple contenders never do.
    assert!(fold_win_street_bet_clear_is_chosen(true));
    assert!(!fold_win_street_bet_clear_is_chosen(false));
}

#[test]
fn fold_win_current_bet_clear_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // current-bet-clearing step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // current-bet-clearing gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always clears the
    // current bet after the
    // street-bet clearing, and
    // multiple contenders never do.
    assert!(fold_win_current_bet_clear_is_chosen(true));
    assert!(!fold_win_current_bet_clear_is_chosen(false));
}

#[test]
fn fold_win_turn_clear_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // turn-clearing step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // turn-clearing gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always clears the
    // turn after the
    // current-bet clearing, and
    // multiple contenders never do.
    assert!(fold_win_turn_clear_is_chosen(true));
    assert!(!fold_win_turn_clear_is_chosen(false));
}

#[test]
fn fold_win_phase_complete_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // phase-completing step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // phase-completing gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always completes the
    // phase after the
    // turn clearing, and
    // multiple contenders never do.
    assert!(fold_win_phase_complete_is_chosen(true));
    assert!(!fold_win_phase_complete_is_chosen(false));
}

#[test]
fn fold_win_outcome_record_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // outcome-recording step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // outcome-recording gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always records the
    // outcome after the
    // phase completing, and
    // multiple contenders never do.
    assert!(fold_win_outcome_record_is_chosen(true));
    assert!(!fold_win_outcome_record_is_chosen(false));
}

#[test]
fn fold_win_event_record_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // event-recording step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // event-recording gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always records the
    // event after the
    // outcome recording, and
    // multiple contenders never do.
    assert!(fold_win_event_record_is_chosen(true));
    assert!(!fold_win_event_record_is_chosen(false));
}

#[test]
fn fold_win_success_return_is_chosen_exactly_when_fold_win() {
    // The Verus contract (#79) pins the
    // success-return step being
    // chosen to exactly a fold win.
    // These cases pin the same answer
    // at the API the Hold'em module
    // calls for its
    // success-return gating in
    // `Holdem::fold_win`, where the
    // settlement is only called when
    // a sole contender remains: a
    // fold win always returns
    // success after the
    // event recording, and
    // multiple contenders never do.
    assert!(fold_win_success_return_is_chosen(true));
    assert!(!fold_win_success_return_is_chosen(false));
}

#[test]
fn showdown_board_conversion_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the board-conversion
    // step being chosen to exactly a complete board.
    // These cases pin the same answer at the API the
    // Hold'em module calls for its board-conversion
    // gating in `Holdem::showdown`, where the
    // board-refusal branch returns for an incomplete
    // board: a complete board always converts to the
    // fixed board array, and an incomplete board never
    // does.
    assert!(showdown_board_conversion_is_chosen(true));
    assert!(!showdown_board_conversion_is_chosen(false));
}

#[test]
fn showdown_hole_hand_conversion_is_chosen_exactly_when_hole_hand_complete() {
    // The Verus contract (#79) pins the hole-hand
    // conversion step being chosen to exactly a complete
    // hole hand. These cases pin the same answer at the
    // API the Hold'em module calls for its
    // hole-hand-conversion gating in `Holdem::showdown`,
    // where the hole-hand-refusal branch returns for an
    // incomplete hand: a complete hand always converts
    // to the fixed pair array, and an incomplete hand
    // never does.
    assert!(showdown_hole_hand_conversion_is_chosen(true));
    assert!(!showdown_hole_hand_conversion_is_chosen(false));
}

#[test]
fn showdown_hole_hand_record_is_chosen_exactly_when_hole_hand_complete() {
    // The Verus contract (#79) pins the hole-hand record
    // step being chosen to exactly a complete hole hand.
    // These cases pin the same answer at the API the
    // Hold'em module calls for its hole-hand-record
    // gating in `Holdem::showdown`, where the
    // hole-hand-refusal branch returns for an incomplete
    // hand: a complete hand's converted pair is always
    // recorded for evaluation, and an incomplete hand's
    // never is.
    assert!(showdown_hole_hand_record_is_chosen(true));
    assert!(!showdown_hole_hand_record_is_chosen(false));
}

#[test]
fn showdown_evaluation_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // evaluation step being chosen to exactly a
    // complete board. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // showdown-evaluation gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's contenders are always
    // evaluated, and an incomplete board's never are.
    assert!(showdown_evaluation_is_chosen(true));
    assert!(!showdown_evaluation_is_chosen(false));
}

#[test]
fn showdown_contributions_listing_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // contributions-listing step being chosen to
    // exactly a complete board. These cases pin the
    // same answer at the API the Hold'em module calls
    // for its contributions-listing gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's contributions are always listed
    // for pot decomposition, and an incomplete
    // board's never are.
    assert!(showdown_contributions_listing_is_chosen(true));
    assert!(!showdown_contributions_listing_is_chosen(false));
}

#[test]
fn showdown_pot_decomposition_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // pot-decomposition step being chosen to exactly a
    // complete board. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // pot-decomposition gating in `Holdem::showdown`,
    // where the board-refusal branch returns for an
    // incomplete board: a complete board's
    // contributions are always decomposed into main
    // and side pots, and an incomplete board's never
    // are.
    assert!(showdown_pot_decomposition_is_chosen(true));
    assert!(!showdown_pot_decomposition_is_chosen(false));
}

#[test]
fn showdown_awards_credits_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // awards-credits step being chosen to exactly a
    // complete board. These cases pin the same answer
    // at the API the Hold'em module calls for its
    // awards-credits gating in `Holdem::showdown`,
    // where the board-refusal branch returns for an
    // incomplete board: a complete board's decomposed
    // pots are always credited as awards, and an
    // incomplete board's never are.
    assert!(showdown_awards_credits_is_chosen(true));
    assert!(!showdown_awards_credits_is_chosen(false));
}

#[test]
fn showdown_awards_application_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // awards-application step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its awards-application gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's credited awards are always
    // applied to their seats' stacks, and an
    // incomplete board's never are.
    assert!(showdown_awards_application_is_chosen(true));
    assert!(!showdown_awards_application_is_chosen(false));
}

#[test]
fn showdown_contribution_clear_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // contribution-clear step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its contribution-clear gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's contributions are always
    // cleared after the awards are applied, and an
    // incomplete board's never are.
    assert!(showdown_contribution_clear_is_chosen(true));
    assert!(!showdown_contribution_clear_is_chosen(false));
}

#[test]
fn showdown_street_bet_clear_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // street-bet-clear step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its street-bet-clear gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's street bets are always
    // cleared after the contributions are cleared,
    // and an incomplete board's never are.
    assert!(showdown_street_bet_clear_is_chosen(true));
    assert!(!showdown_street_bet_clear_is_chosen(false));
}

#[test]
fn showdown_current_bet_clear_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // current-bet-clear step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its current-bet-clear gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's current bet is always
    // cleared after the street bets are cleared,
    // and an incomplete board's never is.
    assert!(showdown_current_bet_clear_is_chosen(true));
    assert!(!showdown_current_bet_clear_is_chosen(false));
}

#[test]
fn showdown_turn_clear_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // turn-clear step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its turn-clear gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's turn is always
    // cleared after the current bet is cleared,
    // and an incomplete board's never is.
    assert!(showdown_turn_clear_is_chosen(true));
    assert!(!showdown_turn_clear_is_chosen(false));
}

#[test]
fn showdown_phase_complete_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // phase-complete step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its phase-complete gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's phase is always
    // completed after the turn is cleared,
    // and an incomplete board's never is.
    assert!(showdown_phase_complete_is_chosen(true));
    assert!(!showdown_phase_complete_is_chosen(false));
}

#[test]
fn showdown_outcome_record_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // outcome-record step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its outcome-record gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's outcome is always
    // recorded after the phase is completed,
    // and an incomplete board's never is.
    assert!(showdown_outcome_record_is_chosen(true));
    assert!(!showdown_outcome_record_is_chosen(false));
}

#[test]
fn showdown_event_push_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // event-push step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its event-push gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board's event is always
    // pushed after the outcome is recorded,
    // and an incomplete board's never is.
    assert!(showdown_event_push_is_chosen(true));
    assert!(!showdown_event_push_is_chosen(false));
}

#[test]
fn showdown_success_return_is_chosen_exactly_when_board_complete() {
    // The Verus contract (#79) pins the showdown
    // success-return step being chosen to exactly
    // a complete board. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its success-return gating in
    // `Holdem::showdown`, where the board-refusal
    // branch returns for an incomplete board: a
    // complete board always returns success
    // after the showdown event is pushed,
    // and an incomplete board never does.
    assert!(showdown_success_return_is_chosen(true));
    assert!(!showdown_success_return_is_chosen(false));
}

#[test]
fn composition_standard_deck_is_chosen_exactly_when_deck_count_is_52() {
    // The Verus contract (#79) pins the composition
    // standard-deck step being chosen to exactly
    // a 52-card deck. These cases pin the same
    // answer at the API the Hold'em module calls for
    // its standard-deck gating in
    // `GameModule::composition`, where
    // `Card::standard_deck` builds the 52-card
    // deck: a 52-card deck is always returned
    // as the composition, and a deck of any
    // other size never is.
    assert!(composition_standard_deck_is_chosen(52));
    assert!(!composition_standard_deck_is_chosen(51));
    assert!(!composition_standard_deck_is_chosen(53));
    assert!(!composition_standard_deck_is_chosen(0));
}

#[test]
fn deal_equal_stacks_is_chosen_exactly_when_seat_count_valid() {
    // The Verus contract (#79) pins the deal
    // equal-stacks step being chosen to exactly
    // a valid seat count. These cases pin the
    // same answer at the API the Hold'em module
    // calls for its equal-stacks gating in
    // `GameModule::deal`, where the
    // wrong-seat-count refusal branch returns
    // for an invalid seat count: a valid seat
    // count always builds one starting stack
    // per seat, and an invalid seat count
    // never does.
    assert!(deal_equal_stacks_is_chosen(true));
    assert!(!deal_equal_stacks_is_chosen(false));
}

#[test]
fn deal_button_draw_is_chosen_exactly_when_seat_count_valid() {
    // The Verus contract (#79) pins the deal
    // button-draw step being chosen to exactly
    // a valid seat count. These cases pin the
    // same answer at the API the Hold'em module
    // calls for its button-draw gating in
    // `GameModule::deal`, where the
    // wrong-seat-count refusal branch returns
    // for an invalid seat count: a valid seat
    // count always draws the button seat, and
    // an invalid seat count never does.
    assert!(deal_button_draw_is_chosen(true));
    assert!(!deal_button_draw_is_chosen(false));
}

#[test]
fn deal_with_button_handoff_is_chosen_exactly_when_seat_count_valid() {
    // The Verus contract (#79) pins the deal
    // deal-with-button handoff step being
    // chosen to exactly a valid seat count.
    // These cases pin the same answer at the
    // API the Hold'em module calls for its
    // handoff gating in `GameModule::deal`,
    // where the wrong-seat-count refusal
    // branch returns for an invalid seat
    // count: a valid seat count always hands
    // off to `deal_with_button`, and an
    // invalid seat count never does.
    assert!(deal_with_button_handoff_is_chosen(true));
    assert!(!deal_with_button_handoff_is_chosen(false));
}

#[test]
fn deal_with_stacks_button_draw_is_chosen_exactly_when_configured_deal_admissible() {
    // The Verus contract (#79) pins the
    // deal-with-stacks button-draw step
    // being chosen to exactly an admissible
    // configured deal. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its button-draw
    // gating in `GameModule::deal_with_stacks`,
    // where the configured-deal refusal
    // branch returns for an inadmissible
    // configured deal: an admissible
    // configured deal always draws the
    // button among the eligible seats, and
    // an inadmissible configured deal never
    // does.
    assert!(deal_with_stacks_button_draw_is_chosen(true));
    assert!(!deal_with_stacks_button_draw_is_chosen(false));
}

#[test]
fn deal_with_stacks_handoff_is_chosen_exactly_when_configured_deal_admissible() {
    // The Verus contract (#79) pins the
    // deal-with-stacks handoff step being
    // chosen to exactly an admissible
    // configured deal. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its handoff gating
    // in `GameModule::deal_with_stacks`,
    // where the configured-deal refusal
    // branch returns for an inadmissible
    // configured deal: an admissible
    // configured deal always hands off to
    // `deal_with_button`, and an
    // inadmissible configured deal never
    // does.
    assert!(deal_with_stacks_handoff_is_chosen(true));
    assert!(!deal_with_stacks_handoff_is_chosen(false));
}

#[test]
fn deal_with_dealer_handoff_is_chosen_exactly_when_seat_count_valid() {
    // The Verus contract (#79) pins the
    // deal-with-dealer handoff step being
    // chosen to exactly a valid seat count.
    // These cases pin the same answer at the
    // API the Hold'em module calls for its
    // handoff gating in
    // `GameModule::deal_with_dealer`, where
    // no refusal branch sits above the
    // handoff: a valid seat count always
    // hands off to `deal_with_button`, and
    // an invalid seat count is never chosen
    // (the call site then hands off
    // defensively so `deal_with_button`
    // keeps its existing error precedence).
    assert!(deal_with_dealer_handoff_is_chosen(true));
    assert!(!deal_with_dealer_handoff_is_chosen(false));
}

#[test]
fn legal_actions_options_lookup_is_chosen_exactly_when_seated() {
    // The Verus contract (#79) pins the
    // legal-actions options-lookup step
    // being chosen to exactly a seated
    // seat. These cases pin the same
    // answer at the API the Hold'em module
    // calls for its options-lookup gating
    // in `GameModule::legal_actions`,
    // where no refusal branch sits above
    // the lookup: a seated seat always
    // looks up its exact options through
    // `legal_options`, and an unseated
    // seat is never chosen (the call site
    // then looks up defensively so
    // `legal_options` keeps its existing
    // empty-options refusal).
    assert!(legal_actions_options_lookup_is_chosen(true));
    assert!(!legal_actions_options_lookup_is_chosen(false));
}

#[test]
fn legal_actions_list_creation_is_chosen_exactly_when_seated() {
    // The Verus contract (#79) pins the
    // legal-actions list-creation step
    // being chosen to exactly a seated
    // seat. These cases pin the same
    // answer at the API the Hold'em module
    // calls for its list-creation gating
    // in `GameModule::legal_actions`,
    // where no refusal branch sits above
    // the step: a seated seat always
    // creates the actions list, and an
    // unseated seat is never chosen (the
    // call site then creates it
    // defensively so the empty options
    // yield the same empty action list).
    assert!(legal_actions_list_creation_is_chosen(true));
    assert!(!legal_actions_list_creation_is_chosen(false));
}

#[test]
fn legal_actions_return_is_chosen_exactly_when_seated() {
    // The Verus contract (#79) pins the
    // legal-actions return step being
    // chosen to exactly a seated seat.
    // These cases pin the same answer at
    // the API the Hold'em module calls for
    // its return gating in
    // `GameModule::legal_actions`, where
    // no refusal branch sits above the
    // step: a seated seat always returns
    // the filled actions list, and an
    // unseated seat is never chosen (the
    // call site then returns it
    // defensively so the empty options
    // yield the same empty action list).
    assert!(legal_actions_return_is_chosen(true));
    assert!(!legal_actions_return_is_chosen(false));
}

#[test]
fn automatic_action_options_lookup_is_chosen_exactly_when_seated() {
    // The Verus contract (#79) pins the
    // automatic-action options-lookup step
    // being chosen to exactly a seated
    // seat. These cases pin the same
    // answer at the API the Hold'em module
    // calls for its lookup gating in
    // `GameModule::automatic_action`,
    // where no refusal branch sits above
    // the step: a seated seat always looks
    // up its exact options, and an
    // unseated seat is never chosen (the
    // call site then looks up defensively
    // so `legal_options` keeps its
    // existing empty-options refusal).
    assert!(automatic_action_options_lookup_is_chosen(true));
    assert!(!automatic_action_options_lookup_is_chosen(false));
}

#[test]
fn apply_next_state_clone_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply next-state clone step being
    // chosen to exactly an admissible
    // live action. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its clone gating
    // in `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always clones the next state, and
    // an inadmissible one is never chosen
    // (the call site then clones
    // defensively so the same next state
    // is produced either way).
    assert!(apply_next_state_clone_is_chosen(true));
    assert!(!apply_next_state_clone_is_chosen(false));
}

#[test]
fn apply_next_cards_clone_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply next-cards clone step being
    // chosen to exactly an admissible
    // live action. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its clone gating
    // in `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always clones the next cards, and
    // an inadmissible one is never chosen
    // (the call site then clones
    // defensively so the same next cards
    // are produced either way).
    assert!(apply_next_cards_clone_is_chosen(true));
    assert!(!apply_next_cards_clone_is_chosen(false));
}

#[test]
fn apply_events_vector_creation_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply events-vector creation step
    // being chosen to exactly an
    // admissible live action. These cases
    // pin the same answer at the API the
    // Hold'em module calls for its
    // creation gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always creates the events vector,
    // and an inadmissible one is never
    // chosen (the call site then creates
    // the vector defensively so the same
    // empty events vector is produced
    // either way).
    assert!(apply_events_vector_creation_is_chosen(true));
    assert!(!apply_events_vector_creation_is_chosen(false));
}

#[test]
fn apply_seat_index_lookup_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply seat-index lookup step being
    // chosen to exactly an admissible
    // live action. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its lookup gating
    // in `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always looks up the seat index,
    // and an inadmissible one is never
    // chosen (the call site then looks
    // up the seat index defensively so
    // the same seat index is produced
    // either way).
    assert!(apply_seat_index_lookup_is_chosen(true));
    assert!(!apply_seat_index_lookup_is_chosen(false));
}

#[test]
fn apply_action_dispatch_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply action dispatch step being
    // chosen to exactly an admissible
    // live action. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its dispatch gating
    // in `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always dispatches, and an
    // inadmissible one is never chosen
    // (the call site then selects the
    // same action reference defensively
    // so the same action is dispatched
    // either way).
    assert!(apply_action_dispatch_is_chosen(true));
    assert!(!apply_action_dispatch_is_chosen(false));
}

#[test]
fn apply_street_ready_computation_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply street-ready computation step
    // being chosen to exactly an
    // admissible live action. These cases
    // pin the same answer at the API the
    // Hold'em module calls for its
    // computation gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always computes `street_ready`, and
    // an inadmissible one is never chosen
    // (the call site then computes the
    // same value defensively so the same
    // value feeds the street-close
    // decision either way).
    assert!(apply_street_ready_computation_is_chosen(true));
    assert!(!apply_street_ready_computation_is_chosen(false));
}

#[test]
fn apply_close_streets_call_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply close-streets call step being
    // chosen to exactly an admissible
    // live action. These cases pin the
    // same answer at the API the Hold'em
    // module calls for its call gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible half
    // true: an admissible live action
    // always calls `close_streets` inside
    // the street-close branch, and an
    // inadmissible one is never chosen
    // (the call site then calls
    // `close_streets` defensively so the
    // street closes the same way either
    // way).
    assert!(apply_close_streets_call_is_chosen(true));
    assert!(!apply_close_streets_call_is_chosen(false));
}

#[test]
fn apply_turn_advance_assignment_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply turn-advance assignment step
    // being chosen to exactly an
    // admissible live action. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its assignment gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible
    // half true: an admissible live
    // action always assigns the next
    // turn inside the turn-advance
    // branch, and an inadmissible one is
    // never chosen (the assignment site
    // then performs the same assignment
    // defensively so the turn advances
    // the same way either way).
    assert!(apply_turn_advance_assignment_is_chosen(true));
    assert!(!apply_turn_advance_assignment_is_chosen(false));
}

#[test]
fn apply_trailing_unreachable_else_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply trailing unreachable-else
    // step being chosen to exactly an
    // admissible live action. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its trailing-else gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible
    // half true: an admissible live
    // action always performs the
    // trailing else's `debug_assert` and
    // turn assignment, and an
    // inadmissible one is never chosen
    // (the trailing-else site then
    // performs the same `debug_assert`
    // and assignment defensively so the
    // turn advances the same way either
    // way).
    assert!(apply_trailing_unreachable_else_is_chosen(true));
    assert!(!apply_trailing_unreachable_else_is_chosen(false));
}

#[test]
fn apply_ok_transition_construction_is_chosen_exactly_when_live_action_admissible() {
    // The Verus contract (#79) pins the
    // apply `Ok(Transition { ... })`
    // construction step being chosen to
    // exactly an admissible live
    // action. These cases pin the same
    // answer at the API the Hold'em
    // module calls for its
    // transition-construction gating in
    // `GameModule::apply`, where the
    // gated admission chain above the
    // step determines the admissible
    // half true: an admissible live
    // action always constructs and
    // returns the transition, and an
    // inadmissible one is never chosen
    // (the construction site then
    // returns the same `Transition`
    // defensively so `apply` returns
    // the same way either way).
    assert!(apply_ok_transition_construction_is_chosen(true));
    assert!(!apply_ok_transition_construction_is_chosen(false));
}

#[test]
fn is_complete_phase_complete_check_is_chosen_exactly_when_phase_complete() {
    // The Verus contract (#79) pins the
    // `is_complete` phase-complete
    // check step being chosen to
    // exactly a complete phase. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its phase-check gating in
    // `GameModule::is_complete`: a
    // complete phase always computes
    // the check, and an incomplete one
    // is never chosen (the check site
    // then computes the same check
    // defensively so `is_complete`
    // answers the same way either
    // way).
    assert!(is_complete_phase_complete_check_is_chosen(true));
    assert!(!is_complete_phase_complete_check_is_chosen(false));
}

#[test]
fn card_visible_showdown_hand_match_is_chosen_exactly_when_showdown_hand() {
    // The Verus contract (#79) pins the
    // `card_visible` showdown-hand
    // match step being chosen to
    // exactly a showdown outcome with
    // the card in a hand zone. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its match gating in
    // `GameModule::card_visible`: a
    // showdown hand always enters the
    // reveal match, and anything else
    // is never chosen (the match site
    // then evaluates the same match
    // defensively so `card_visible`
    // answers the same way either
    // way).
    assert!(card_visible_showdown_hand_match_is_chosen(true));
    assert!(!card_visible_showdown_hand_match_is_chosen(false));
}

#[test]
fn card_visible_owner_seated_check_is_chosen_exactly_when_showdown_hand() {
    // The Verus contract (#79) pins the
    // `card_visible` owner-seated
    // check step being chosen to
    // exactly a showdown outcome with
    // the card in a hand zone. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its check gating in
    // `GameModule::card_visible`: a
    // showdown hand always computes
    // the owner-seated check, and
    // anything else is never chosen
    // (the check site then computes
    // the same check defensively so
    // `card_visible` answers the same
    // way either way).
    assert!(card_visible_owner_seated_check_is_chosen(true));
    assert!(!card_visible_owner_seated_check_is_chosen(false));
}

#[test]
fn card_visible_reveal_consistency_check_is_chosen_exactly_when_showdown_hand() {
    // The Verus contract (#79) pins the
    // `card_visible` reveal-consistency
    // check step being chosen to
    // exactly a showdown outcome with
    // the card in a hand zone. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its check gating in
    // `GameModule::card_visible`: a
    // showdown hand always computes
    // the reveal-consistency value,
    // and anything else is never
    // chosen (the check site then
    // computes the same value
    // defensively so `card_visible`
    // answers the same way either
    // way).
    assert!(card_visible_reveal_consistency_check_is_chosen(true));
    assert!(!card_visible_reveal_consistency_check_is_chosen(false));
}

#[test]
fn card_visible_default_visibility_check_is_chosen_exactly_when_showdown_hand() {
    // The Verus contract (#79) pins the
    // `card_visible` default-visibility
    // check step being chosen to
    // exactly a showdown outcome with
    // the card in a hand zone. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its check gating in
    // `GameModule::card_visible`: a
    // showdown hand always computes
    // the default-visibility value,
    // and anything else is never
    // chosen (the check site then
    // computes the same value
    // defensively so `card_visible`
    // answers the same way either
    // way).
    assert!(card_visible_default_visibility_check_is_chosen(true));
    assert!(!card_visible_default_visibility_check_is_chosen(false));
}

#[test]
fn card_visible_reveal_or_default_join_is_chosen_exactly_when_showdown_hand() {
    // The Verus contract (#79) pins the
    // `card_visible` reveal-or-default
    // join step being chosen to
    // exactly a showdown outcome with
    // the card in a hand zone. These
    // cases pin the same answer at the
    // API the Hold'em module calls for
    // its join gating in
    // `GameModule::card_visible`: a
    // showdown hand always joins the
    // reveal authorization with the
    // default-visibility value, and
    // anything else is never chosen
    // (the join site then computes the
    // same join defensively so
    // `card_visible` answers the same
    // way either way).
    assert!(card_visible_reveal_or_default_join_is_chosen(true));
    assert!(!card_visible_reveal_or_default_join_is_chosen(false));
}
