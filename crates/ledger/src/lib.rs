//! Table-scoped play-chip ledger, ported from `spec/ChipLedger.tla` and
//! `spec/LedgerCore.tla`.
//!
//! Chips are integers scoped to one table (`docs/architecture.md`). The
//! ledger keeps each member's stack, the chips each member has committed to
//! the current hand (escrow), the total ever issued, and the receipts for
//! the current hand's requests. Every operation either applies in full and
//! returns its new entries, or refuses and changes nothing.
//!
//! The head holds no history (#294): the entries an operation returns are
//! appended to the event log (`TableEvent::ChipAdjusted`) by the caller,
//! and that log is the archive — the ledger itself keeps no entry list, so
//! the head stays flat across hands. A retry still returns the original
//! entry: each receipt is self-contained (sequence, amount, balance), so
//! the entry is rebuilt from the receipt without any head history.
//! Sequence numbers stay continuous across hands through the monotonic
//! `next_seq` counter.
//!
//! Retention: ledger receipts live for the current hand only (cleared by
//! `begin_hand`); command receipts live 24h under the store's Firestore
//! TTL; ledger history lives in the event log, retained indefinitely.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `s.stack`, `s.inPot`, `s.issued` | [`Ledger::stack`], [`Ledger::escrow`], [`Ledger::issued`] |
//! | `s.phase`, `s.hand` | [`Ledger::hand`] (`Some` while a hand is in play) |
//! | `s.receipts` | per-hand request receipts, see [`Ledger::commit`] |
//! | `log` | the event log, not the head: the caller appends each returned entry as `TableEvent::ChipAdjusted` |
//! | `CommitHost` `adjust` | [`Ledger::adjust`] |
//! | `CommitHost` `start` | [`Ledger::begin_hand`] |
//! | `Bet`, `Retry` | [`Ledger::commit`] |
//! | `Settle(awards)` | [`Ledger::settle`] |
//! | `LC!Conserved`, `LC!SettleGuard` | [`Ledger::is_conserved`], the check in [`Ledger::settle`] |
//!
//! **Authority is the caller's job.** `ChipLedger` lets only the current
//! leader adjust chips or start a hand, re-checked at commit. That check
//! lives in `dekki_table::lifecycle::authorize`, in the same transaction
//! that calls into this ledger (#63). This crate checks phase, bounds and
//! conservation.
//!
//! The ledger also returns uncalled excess ([`Ledger::refund`]), which the
//! architecture requires and the model abstracts away; it moves chips from
//! escrow back to the same stack and so conserves them.
//!
//! Stack arithmetic uses the checked addition proved by Verus, and
//! [`layer_amount`] and [`split_pot`] are the pot layer amount and
//! payout split proved the same way, as are the contributor,
//! eligibility, and refund selection predicates
//! [`contributes_to_layer`], [`eligible_for_layer`], and
//! [`is_refund_layer`], winner tie-selection [`is_tied_best`] and
//! best-rank selection [`best_rank`],
//! odd-chip order [`odd_chip_distance`], the run-merging step
//! [`extend_layer_amount`], contributor-set equality
//! [`same_contributor_membership`], the per-winner share
//! [`winner_share`], distinct-level compression
//! [`is_new_level`], credit accumulation
//! [`add_credit_amount`], contributor counting
//! [`count_contributor`], winner counting [`count_winner`], and
//! seat membership [`is_seated`], the clockwise seat successor
//! [`next_clockwise_seat`], the exact call amount
//! [`call_payment`], the minimum full wager target
//! [`min_full_wager_target`], the action-reopening predicate
//! [`may_raise_after`], the uncalled-excess amount
//! [`uncalled_excess_amount`], the legal wager range
//! [`wager_range`], the posted blind [`blind_payment`], the
//! opening current bet [`opening_current_bet`], the per-seat
//! needs-action predicate [`seat_needs_action`], the
//! street-close predicate [`street_ready_to_close`], the
//! per-seat can-act predicate [`seat_can_act`], and the per-seat
//! contender predicate [`seat_is_contender`], the free-check
//! predicate [`check_is_free`], the owes-chips predicate
//! [`seat_owes_chips`], the wager-target legality predicate
//! [`wager_target_is_legal`], and the full-raise classification
//! predicate [`wager_is_full`], the last-full-raise update
//! [`next_last_full_raise`], the wager additional-chips
//! amount [`wager_additional_chips`], the all-in total
//! [`max_wager_target`], the offered all-in total
//! [`offered_all_in_total`], the wager-offer guard
//! [`wager_may_be_offered`], the last-acted marker
//! consistency predicate [`last_acted_marker_consistent`], the
//! contribution consistency predicate
//! [`contribution_consistent`], the blind/last-full-raise
//! consistency predicate [`blind_raise_consistent`], the
//! river-aggressor consistency predicate
//! [`river_aggressor_consistent`], the unseated-seat
//! emptiness predicate [`unseated_seat_is_empty`], and the
//! last-aggressor consistency predicate
//! [`aggressor_consistent`], the current-bet consistency
//! predicate [`current_bet_consistent`], the chip-conservation
//! predicate [`chips_conserved`], the live-betting
//! predicate [`betting_is_live`], and the showdown reveal
//! predicate [`hand_must_reveal`], the fold-win
//! predicate [`is_fold_win`], the betting-resumes
//! predicate [`betting_resumes`], and the all-in-showdown
//! predicate [`showdown_is_all_in`], the seat-count
//! validity predicate [`seat_count_is_valid`], the
//! enough-players predicate [`has_enough_players`], the
//! heads-up predicate [`is_heads_up`], the stacks/seats
//! match predicate [`stacks_match_seats`], the all-in
//! predicate [`seat_is_all_in`], the eligible-seat
//! predicate [`seat_is_eligible`], the turn-ownership
//! predicate [`seat_holds_turn`], the pot-holds-chips
//! predicate [`pot_holds_chips`], the all-in-is-call
//! predicate [`all_in_is_call`], the other-seat
//! predicate [`seat_is_other`], the payee-seat validity
//! predicate [`seat_number_is_valid`], the uncalled-excess
//! scan step [`uncalled_scan_step`], the capped seat
//! count [`capped_seat_count`], the contribution after
//! the uncalled-excess return
//! [`contribution_after_excess_return`], the stack after
//! moving chips into the pot [`stack_after_moving_to_pot`],
//! the street bet after moving chips into the pot
//! [`street_bet_after_moving_to_pot`], the contribution
//! after moving chips into the pot
//! [`contribution_after_moving_to_pot`], and the stack after
//! the uncalled-excess return [`stack_after_excess_return`],
//! the contribution after the uncalled-excess debit
//! [`contribution_after_excess_debit`], and the stack after
//! a fold win [`stack_after_fold_win`], the stack after
//! a showdown award [`stack_after_showdown_award`], the
//! fold-win pot total after each contribution
//! [`fold_win_pot_after_contribution`], the conserved
//! chip total after each stack or contribution
//! [`conserved_total_after_chips`], the issued chip
//! total after each starting stack
//! [`issued_total_after_stack`], the board card count
//! per street [`board_card_count`], the hole card count
//! per active seat [`hole_card_count`], the burn card
//! count per board street [`burn_card_count`], the
//! showdown board-completeness predicate
//! [`board_is_complete`], the showdown hole-hand
//! completeness predicate [`hole_hand_is_complete`], the
//! showdown show-order completeness predicate
//! [`show_order_is_complete`], the ranked-contender
//! predicate [`has_ranked_contender`], the
//! eligible-contender predicate [`has_eligible_contender`],
//! the winner predicate [`has_winner`], the open-run
//! predicate [`has_run_contributor`], and the
//! contribution-level predicate [`has_contribution_level`],
//! the dealable-blinds predicate [`blinds_are_valid`], the
//! dealable starting-stack predicate
//! [`starting_stack_is_valid`], the duplicate-seat
//! predicate [`seat_is_duplicate`], the
//! after-the-button predicate [`seat_is_after_button`],
//! the winner-eligibility predicate
//! [`winner_is_eligible`], the listed-contender
//! predicate [`seat_is_listed_contender`], and the
//! candidate-seat predicate [`seat_is_candidate`], and the
//! shown-seat predicate [`seat_is_shown`], and the
//! mucked-seat predicate [`seat_is_mucked`], and the
//! folded-seat predicate [`seat_is_folded`], the
//! listed-eligible-seat predicate
//! [`seat_is_listed_eligible`], and the
//! hole-card-presence predicate
//! [`seat_has_hole_cards`], the ranked-seat
//! predicate [`seat_is_ranked`], and the
//! contributor-seat predicate
//! [`seat_is_contributor`], and the
//! seat-number-from-index offset
//! [`seat_number_from_index`], and the
//! seat-index-from-number offset
//! [`seat_index_from_number`], and the
//! capped seat value for `u8` storage
//! [`capped_seat_value`], and the drawn-offset
//! fallback [`drawn_offset_or_first`], and the
//! hand-complete phase predicate
//! [`hand_is_complete`], and the river-street predicate
//! [`street_is_river`], the preflop-street predicate
//! [`street_is_preflop`], the flop-street predicate
//! [`street_is_flop`], the absent-turn predicate
//! [`turn_is_absent`], the offered-call predicate
//! [`call_is_offered`], the offered-all-in predicate
//! [`all_in_is_offered`], the offered-wager predicate
//! [`wager_is_offered`], the offered-check predicate
//! [`check_is_offered`], the offered-fold predicate
//! [`fold_is_offered`], the automatic-fold predicate
//! [`automatic_fold_is_chosen`], the automatic-check
//! predicate [`automatic_check_is_chosen`], and the
//! automatic-action-availability predicate
//! [`automatic_action_is_available`], and the
//! automatic-action-unavailability predicate
//! [`automatic_action_is_unavailable`], and the
//! aggressors-consistency predicate
//! [`aggressors_are_consistent`], and the
//! legal-options-blocked predicate
//! [`legal_options_are_blocked`], the
//! blind-seats-ready predicate
//! [`blind_seats_are_ready`], the
//! eligible-seats-valid predicate
//! [`eligible_seats_are_valid`], and the
//! blind-seats-selectable predicate
//! [`blind_seats_are_selectable`], and the
//! betting-turn-live predicate
//! [`betting_turn_is_live`], and the
//! live-turn-admissible predicate
//! [`live_turn_is_admissible`], and the
//! live-turn-consistent predicate
//! [`live_turn_is_consistent`], and the
//! live-turn-bet-consistent predicate
//! [`live_turn_bet_is_consistent`], and the
//! live-turn-contributions-consistent predicate
//! [`live_turn_contributions_are_consistent`], and the
//! live-turn-markers-consistent predicate
//! [`live_turn_markers_are_consistent`], and the
//! live-turn-unseated-consistent predicate
//! [`live_turn_unseated_are_consistent`], and the
//! live-turn-aggressors-consistent predicate
//! [`live_turn_aggressors_are_consistent`], and the
//! live-turn-chips-consistent predicate
//! [`live_turn_chips_are_consistent`], and the
//! live-turn-action-consistent predicate
//! [`live_turn_action_is_consistent`], and the
//! showdown-reveal-consistent predicate
//! [`showdown_reveal_is_consistent`], and the
//! showdown-contender-reveal-consistent predicate
//! [`showdown_contender_reveal_is_consistent`], and the
//! showdown-complete-contender-reveal-consistent predicate
//! [`showdown_complete_contender_reveal_is_consistent`], and the
//! viewer-is-hand-owner predicate
//! [`viewer_is_hand_owner`], and the
//! zone-is-publicly-visible predicate
//! [`zone_is_publicly_visible`], and the
//! default-card-is-visible predicate
//! [`default_card_is_visible`], and the
//! card-is-visible-by-reveal-or-default predicate
//! [`card_is_visible_by_reveal_or_default`], and the
//! showdown-seated-complete-contender-reveal-consistent
//! predicate
//! [`showdown_seated_complete_contender_reveal_is_consistent`],
//! and the button-is-dealable predicate
//! [`button_is_dealable`], the config-is-valid
//! predicate [`config_is_valid`], and the
//! table-shape-is-valid predicate
//! [`table_shape_is_valid`], the
//! deal-is-admissible predicate
//! [`deal_is_admissible`], and the
//! button-deal-is-admissible predicate
//! [`button_deal_is_admissible`], and the
//! configured-button-deal-is-admissible predicate
//! [`configured_button_deal_is_admissible`], and the
//! configured-deal-is-admissible predicate
//! [`configured_deal_is_admissible`], and the
//! action-is-admissible predicate
//! [`action_is_admissible`], and the
//! legal-options-are-admissible predicate
//! [`legal_options_are_admissible`], and the
//! may-raise-is-admissible predicate
//! [`may_raise_is_admissible`], and the
//! all-in-call-is-admissible predicate
//! [`all_in_call_is_admissible`], and the
//! live-legal-options-are-admissible predicate
//! [`live_legal_options_are_admissible`], and the
//! live-action-is-admissible predicate
//! [`live_action_is_admissible`], and the
//! wager-is-admissible predicate
//! [`wager_is_admissible`], and the
//! all-in-is-admissible predicate
//! [`all_in_is_admissible`], and the
//! segment-merges-into-run predicate
//! [`segment_merges_into_run`], and the
//! contender-is-admissible predicate
//! [`contender_is_admissible`], and the
//! contender-is-rankable predicate
//! [`contender_is_rankable`], and the
//! decompose-entry-is-admissible predicate
//! [`decompose_entry_is_admissible`], and the
//! refund-pot-is-admissible predicate
//! [`refund_pot_is_admissible`], and the
//! winner-is-admissible predicate
//! [`winner_is_admissible`], and the
//! winnerless-pot-is-refused predicate
//! [`winnerless_pot_is_refused`], and the
//! layer-is-refunded predicate
//! [`layer_is_refunded`], and the
//! excess-return-is-admissible predicate
//! [`excess_return_is_admissible`], and the
//! river-aggressor-shows-first predicate
//! [`river_aggressor_shows_first`], and the
//! open-run-is-flushed predicate
//! [`open_run_is_flushed`], and the
//! winnerless-pot-is-skipped predicate
//! [`winnerless_pot_is_skipped`], and the
//! all-in-call-is-chosen predicate
//! [`all_in_call_is_chosen`], and the
//! all-in-wager-is-chosen predicate
//! [`all_in_wager_is_chosen`], and the
//! illegal-action-refusal-is-chosen predicate
//! [`illegal_action_refusal_is_chosen`], and the
//! not-seated-refusal-is-chosen predicate
//! [`not_seated_refusal_is_chosen`], and the
//! not-your-turn-refusal-is-chosen predicate
//! [`not_your_turn_refusal_is_chosen`], and the
//! invalid-starting-stack-refusal-is-chosen predicate
//! [`invalid_starting_stack_refusal_is_chosen`], and the
//! wrong-seat-count-refusal-is-chosen predicate
//! [`wrong_seat_count_refusal_is_chosen`], and the
//! bad-stacks-refusal-is-chosen predicate
//! [`bad_stacks_refusal_is_chosen`], and the
//! too-few-players-refusal-is-chosen predicate
//! [`too_few_players_refusal_is_chosen`], and the
//! dead-button-refusal-is-chosen predicate
//! [`dead_button_refusal_is_chosen`], and the
//! invalid-blinds-refusal-is-chosen predicate
//! [`invalid_blinds_refusal_is_chosen`], and the
//! deal-invalid-starting-stack-refusal-is-chosen predicate
//! [`deal_invalid_starting_stack_refusal_is_chosen`], and the
//! hand-complete-refusal-is-chosen predicate
//! [`hand_complete_refusal_is_chosen`], and the
//! check-refusal-is-chosen predicate
//! [`check_refusal_is_chosen`], and the
//! fold-refusal-is-chosen predicate
//! [`fold_refusal_is_chosen`], and the
//! all-in-refusal-is-chosen predicate
//! [`all_in_refusal_is_chosen`], and the
//! wager-refusal-is-chosen predicate
//! [`wager_refusal_is_chosen`], and the
//! call-refusal-is-chosen predicate
//! [`call_refusal_is_chosen`], and the
//! board-refusal-is-chosen predicate
//! [`board_refusal_is_chosen`], and the
//! hole-hand-refusal-is-chosen predicate
//! [`hole_hand_refusal_is_chosen`], and the
//! deal-wrong-seat-count-refusal-is-chosen predicate
//! [`deal_wrong_seat_count_refusal_is_chosen`], and the
//! configured-deal-refusal-is-chosen predicate
//! [`configured_deal_refusal_is_chosen`], and the
//! button-refusal-is-chosen predicate
//! [`button_refusal_is_chosen`], and the
//! decompose-entry-refusal-is-chosen predicate
//! [`decompose_entry_refusal_is_chosen`], and the
//! refund-pot-refusal-is-chosen predicate
//! [`refund_pot_refusal_is_chosen`], and the
//! winner-refusal-is-chosen predicate
//! [`winner_refusal_is_chosen`], and the
//! configured-button-deal-refusal-is-chosen predicate
//! [`configured_button_deal_refusal_is_chosen`], and the
//! config-refusal-is-chosen predicate
//! [`config_refusal_is_chosen`], and the
//! live-action-refusal-is-chosen predicate
//! [`live_action_refusal_is_chosen`], and the
//! live-legal-options-refusal-is-chosen predicate
//! [`live_legal_options_refusal_is_chosen`], and the
//! winner-bad-seat-refusal-is-chosen predicate
//! [`winner_bad_seat_refusal_is_chosen`], and the
//! winner-duplicate-refusal-is-chosen predicate
//! [`winner_duplicate_refusal_is_chosen`], and the
//! winner-ineligible-refusal-is-chosen predicate
//! [`winner_ineligible_refusal_is_chosen`], and the
//! decompose-entry-bad-seat-refusal-is-chosen predicate
//! [`decompose_entry_bad_seat_refusal_is_chosen`], and the
//! decompose-entry-duplicate-refusal-is-chosen predicate
//! [`decompose_entry_duplicate_refusal_is_chosen`], and the
//! refund-pot-bad-seat-refusal-is-chosen predicate
//! [`refund_pot_bad_seat_refusal_is_chosen`], and the
//! refund-pot-with-winners-refusal-is-chosen predicate
//! [`refund_pot_with_winners_refusal_is_chosen`], and the
//! config-invalid-blinds-refusal-is-chosen predicate
//! [`config_invalid_blinds_refusal_is_chosen`], and the
//! contender-drop-is-chosen predicate
//! [`contender_drop_is_chosen`], and the
//! empty-showdown-is-chosen predicate
//! [`empty_showdown_is_chosen`], and the
//! first-shower-search-is-chosen predicate
//! [`first_shower_search_is_chosen`], and the
//! show-seat-drop-is-chosen predicate
//! [`show_seat_drop_is_chosen`], and the
//! hand-muck-is-chosen predicate
//! [`hand_muck_is_chosen`], and the
//! show-order-scan-is-chosen predicate
//! [`show_order_scan_is_chosen`], and the
//! empty-decompose-is-chosen predicate
//! [`empty_decompose_is_chosen`], and the
//! empty-credit-is-chosen predicate
//! [`empty_credit_is_chosen`], and the
//! segment-starts-new-run-is-chosen predicate
//! [`segment_starts_new_run_is_chosen`], and the
//! last-kept-update-is-chosen predicate
//! [`last_kept_update_is_chosen`], and the
//! final-run-flush-is-chosen predicate
//! [`final_run_flush_is_chosen`], and the
//! hand-reveal-is-chosen predicate
//! [`hand_reveal_is_chosen`], and the
//! street-close-is-chosen predicate
//! [`street_close_is_chosen`], and the
//! top-seat-update-is-chosen predicate
//! [`top_seat_update_is_chosen`], and the
//! excess-return-is-chosen predicate
//! [`excess_return_is_chosen`], and the
//! refund-credit-is-chosen predicate
//! [`refund_credit_is_chosen`], and the
//! hole-card-evaluation-is-chosen predicate
//! [`hole_card_evaluation_is_chosen`], and the
//! ranked-seat-reveal-is-chosen predicate
//! [`ranked_seat_reveal_is_chosen`], and the
//! wager-ceiling-is-chosen predicate
//! [`wager_ceiling_is_chosen`], and the
//! wager-range-is-chosen predicate
//! [`wager_range_is_chosen`], and the
//! fold-win-is-chosen predicate
//! [`fold_win_is_chosen`], and the
//! river-showdown-is-chosen predicate
//! [`river_showdown_is_chosen`], and the
//! betting-resumption-is-chosen predicate
//! [`betting_resumption_is_chosen`], and the
//! river-aggressor-record-is-chosen predicate
//! [`river_aggressor_record_is_chosen`], and the
//! excess-virtual-return-is-chosen predicate
//! [`excess_virtual_return_is_chosen`], and the
//! current-pots-decomposition-is-chosen predicate
//! [`current_pots_decomposition_is_chosen`], and the
//! heads-up-first-actor-is-chosen predicate
//! [`heads_up_first_actor_is_chosen`] (#79).

mod verified;

pub use verified::pots::{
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

use std::collections::BTreeMap;

use serde::Serialize;

/// The published amount ceiling: 2^53 − 1, so every amount is exact in a
/// JavaScript number even though ProtoJSON sends 64-bit integers as strings.
pub const AMOUNT_CEILING: u64 = (1 << 53) - 1;

/// A client request identifier, scoped by the caller to the principal and table.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize,
)]
pub struct RequestId(pub u64);

/// Why a stack changed. Matches the ledger reasons in `docs/user-flows.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Reason {
    /// Host grant between hands, with the host's note.
    Grant(String),
    /// Host correction between hands, with the host's note.
    Correction(String),
    /// Host removal between hands, with the host's note.
    Removal(String),
    /// Chips moved from the stack into the hand's escrow (a blind or wager).
    Commit(RequestId),
    /// Uncalled excess returned from escrow.
    Refund,
    /// A settlement award from the hand's pots.
    Award,
}

/// The kind of manual adjustment, chosen by the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdjustKind {
    /// Add chips.
    Grant,
    /// Fix a mistake, up or down.
    Correction,
    /// Take chips away.
    Removal,
}

/// One append-only ledger record: session, member, optional hand, reason,
/// signed change to the member's stack, and the resulting balance. The
/// `actor` is who acted, as the model's `log` event `who`: the acting
/// leader for a host adjustment, the member for their own commit or refund,
/// and `None` for a system settlement award.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Entry<S, M> {
    /// Monotonic sequence number.
    pub seq: u64,
    /// The table session this ledger belongs to, stamped on every entry so a
    /// record attributes itself without its enclosing storage key.
    pub session: S,
    /// Whose stack changed.
    pub member: M,
    /// Who acted: the acting leader for a host adjustment, the member for
    /// their own commit or refund, `None` for a system settlement award.
    pub actor: Option<M>,
    /// The hand, for commits, refunds and awards.
    pub hand: Option<u32>,
    /// Why.
    pub reason: Reason,
    /// Signed change to the stack.
    pub amount: i64,
    /// The stack after the change.
    pub balance: u64,
}

/// Bounds for one table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Limits {
    /// The largest stack a **host adjustment** may create. Winnings, refunds
    /// and settlement are not capped by it: a legal pot must always settle
    /// (#149), and conservation already bounds every stack by `ceiling`.
    pub table_maximum: u64,
    /// The most chips that may be issued on this table in total. Every
    /// stack stays within it, because stacks plus escrow equal `issued`.
    pub ceiling: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            table_maximum: AMOUNT_CEILING,
            ceiling: AMOUNT_CEILING,
        }
    }
}

/// Why a ledger operation was refused. A refusal changes nothing.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LedgerError {
    /// Host adjustments and hand starts are only allowed between hands.
    #[error("only allowed between hands")]
    HandInProgress,
    /// Commits, refunds and settlement need a hand in play.
    #[error("no hand is in progress")]
    NoHandInProgress,
    /// Amounts and adjustments must be non-zero.
    #[error("the amount must be non-zero")]
    ZeroAmount,
    /// A manual adjustment needs a reason note.
    #[error("a reason is required")]
    MissingReason,
    /// The adjustment's sign does not match its kind (a grant that removes chips…).
    #[error("the amount's sign does not match the adjustment kind")]
    WrongSign,
    /// The member is not on this ledger.
    #[error("unknown member")]
    UnknownMember,
    /// The stack (or escrow, for a refund) does not hold enough chips.
    #[error("not enough chips")]
    InsufficientChips,
    /// A host adjustment would leave the stack above the table maximum.
    #[error("the stack would exceed the table maximum")]
    ExceedsTableMaximum,
    /// Total issued chips would exceed the ceiling.
    #[error("total chips would exceed the table ceiling")]
    ExceedsCeiling,
    /// The limits are inconsistent (table maximum above ceiling, or ceiling above [`AMOUNT_CEILING`]).
    #[error("invalid table limits")]
    InvalidLimits,
    /// The awards do not pay out exactly the chips in the pot (`SettleGuard`).
    #[error("awards total {awards} but the pot holds {pot}")]
    SettleMismatch {
        /// Sum of the awards.
        awards: u64,
        /// Chips in escrow.
        pot: u64,
    },
    /// The request ID was already used in this hand with a different payload.
    #[error("request ID reused with a different payload")]
    RequestReused,
    /// Checked arithmetic refused an overflow.
    #[error("amount overflow")]
    Overflow,
}

/// `stack + delta`, refusing overflow, a negative result, or a result above `max`.
///
/// Verus proves the arithmetic in the underlying function:
/// `Ok(r)` implies `r == stack + delta` and `r <= max`.
///
/// # Errors
///
/// [`LedgerError::InsufficientChips`], [`LedgerError::ExceedsTableMaximum`] or
/// [`LedgerError::Overflow`].
pub fn checked_apply(stack: u64, delta: i64, max: u64) -> Result<u64, LedgerError> {
    verified::apply(stack, delta, max).map_err(|error| match error {
        verified::StackError::BelowZero => LedgerError::InsufficientChips,
        verified::StackError::Overflow => LedgerError::Overflow,
        verified::StackError::AboveLimit => LedgerError::ExceedsTableMaximum,
    })
}

/// One table session's chip ledger, generic over the session and member keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "S: serde::Deserialize<'de>, M: serde::Deserialize<'de> + Ord"))]
pub struct Ledger<S, M> {
    session: S,
    limits: Limits,
    stacks: BTreeMap<M, u64>,
    escrow: BTreeMap<M, u64>,
    issued: u64,
    hand: Option<u32>,
    hands: u32,
    /// Per-hand request receipts, nested by member: (sequence, amount,
    /// balance) — self-contained, so a retry rebuilds the original entry
    /// without any stored history. Nested (rather than keyed by a tuple)
    /// so the ledger stays JSON-serializable: JSON object keys must be
    /// strings, and a tuple key has no string form.
    receipts: BTreeMap<M, BTreeMap<RequestId, (u64, u64, u64)>>,
    /// The next sequence number to assign. Monotonic across hands, so
    /// `seq` stays continuous even though the head keeps no entry list.
    next_seq: u64,
}

impl<S: Clone, M: Ord + Copy> Ledger<S, M> {
    /// An empty ledger for `session` with these limits.
    ///
    /// # Errors
    ///
    /// [`LedgerError::InvalidLimits`] when the table maximum exceeds the
    /// ceiling or the ceiling exceeds [`AMOUNT_CEILING`].
    pub fn new(session: S, limits: Limits) -> Result<Self, LedgerError> {
        if limits.table_maximum > limits.ceiling || limits.ceiling > AMOUNT_CEILING {
            return Err(LedgerError::InvalidLimits);
        }
        Ok(Self {
            session,
            limits,
            stacks: BTreeMap::new(),
            escrow: BTreeMap::new(),
            issued: 0,
            hand: None,
            hands: 0,
            receipts: BTreeMap::new(),
            next_seq: 0,
        })
    }

    /// `CommitHost` `adjust`: a host grant, correction or removal between hands.
    /// The caller has already checked the actor's authority. The actor is
    /// recorded on the entry, as the model's `log` event `who`: after a
    /// leadership transfer the stored row still says which leader acted
    /// (`OnlyLeaderHostActions` in `spec/ChipLedger.tla`).
    ///
    /// # Errors
    ///
    /// A hand is in play, the note is empty, the amount is zero or has the
    /// wrong sign, or the result breaks a bound.
    pub fn adjust(
        &mut self,
        actor: M,
        member: M,
        kind: AdjustKind,
        amount: i64,
        note: &str,
    ) -> Result<Entry<S, M>, LedgerError> {
        if self.hand.is_some() {
            return Err(LedgerError::HandInProgress);
        }
        if note.trim().is_empty() {
            return Err(LedgerError::MissingReason);
        }
        if amount == 0 {
            return Err(LedgerError::ZeroAmount);
        }
        if (kind == AdjustKind::Grant && amount < 0) || (kind == AdjustKind::Removal && amount > 0)
        {
            return Err(LedgerError::WrongSign);
        }
        let stack = self.stack(member);
        // The table maximum caps what an adjustment may add; a stack already
        // above it from winnings can still be reduced.
        let cap = if amount > 0 {
            self.limits.table_maximum
        } else {
            self.limits.ceiling
        };
        let balance = checked_apply(stack, amount, cap)?;
        let issued =
            checked_apply(self.issued, amount, self.limits.ceiling).map_err(|e| match e {
                LedgerError::ExceedsTableMaximum => LedgerError::ExceedsCeiling,
                other => other,
            })?;
        let note = note.to_owned();
        let reason = match kind {
            AdjustKind::Grant => Reason::Grant(note),
            AdjustKind::Correction => Reason::Correction(note),
            AdjustKind::Removal => Reason::Removal(note),
        };
        self.issued = issued;
        self.stacks.insert(member, balance);
        Ok(self.push(member, Some(actor), None, reason, amount, balance))
    }

    /// `CommitHost` `start`: open the next hand. Clears the per-hand receipts.
    ///
    /// # Errors
    ///
    /// [`LedgerError::HandInProgress`] or [`LedgerError::Overflow`].
    pub fn begin_hand(&mut self) -> Result<u32, LedgerError> {
        if self.hand.is_some() {
            return Err(LedgerError::HandInProgress);
        }
        let hand = self.hands.checked_add(1).ok_or(LedgerError::Overflow)?;
        self.hands = hand;
        self.hand = Some(hand);
        self.receipts.clear();
        Ok(hand)
    }

    /// `Bet` and `Retry`: move `amount` from `member`'s stack into escrow under
    /// `request`. A retry with the same request and amount returns the
    /// original entry and changes nothing. The entry is rebuilt from the
    /// self-contained receipt (sequence, amount, balance) — the head keeps
    /// no entry list (#294).
    ///
    /// # Errors
    ///
    /// No hand is in play, the amount is zero or exceeds the stack, the
    /// member is unknown, or the request ID was used with another amount.
    pub fn commit(
        &mut self,
        member: M,
        amount: u64,
        request: RequestId,
    ) -> Result<Entry<S, M>, LedgerError> {
        let hand = self.hand.ok_or(LedgerError::NoHandInProgress)?;
        if let Some(&(seq, original, balance)) = self
            .receipts
            .get(&member)
            .and_then(|by_request| by_request.get(&request))
        {
            return if original == amount {
                // The receipt carries everything the entry held: the
                // actor is the committing member, the reason is this
                // request's commit, and the amount is the negated commit.
                let delta = i64::try_from(amount).map_err(|_| LedgerError::Overflow)?;
                Ok(Entry {
                    seq,
                    session: self.session.clone(),
                    member,
                    actor: Some(member),
                    hand: Some(hand),
                    reason: Reason::Commit(request),
                    amount: -delta,
                    balance,
                })
            } else {
                Err(LedgerError::RequestReused)
            };
        }
        if amount == 0 {
            return Err(LedgerError::ZeroAmount);
        }
        let stack = *self.stacks.get(&member).ok_or(LedgerError::UnknownMember)?;
        let delta = i64::try_from(amount).map_err(|_| LedgerError::Overflow)?;
        let balance = checked_apply(stack, -delta, self.limits.ceiling)?;
        let held = self
            .escrow(member)
            .checked_add(amount)
            .ok_or(LedgerError::Overflow)?;
        self.stacks.insert(member, balance);
        self.escrow.insert(member, held);
        let entry = self.push(
            member,
            Some(member),
            Some(hand),
            Reason::Commit(request),
            -delta,
            balance,
        );
        self.receipts
            .entry(member)
            .or_default()
            .insert(request, (entry.seq, amount, entry.balance));
        Ok(entry)
    }

    /// Return `amount` of `member`'s escrow to their stack (uncalled excess).
    ///
    /// # Errors
    ///
    /// No hand is in play, the amount is zero, or more than the member has
    /// in escrow. The table maximum does not apply: the chips were the
    /// member's own.
    pub fn refund(&mut self, member: M, amount: u64) -> Result<Entry<S, M>, LedgerError> {
        let hand = self.hand.ok_or(LedgerError::NoHandInProgress)?;
        if amount == 0 {
            return Err(LedgerError::ZeroAmount);
        }
        let held = self
            .escrow(member)
            .checked_sub(amount)
            .ok_or(LedgerError::InsufficientChips)?;
        let delta = i64::try_from(amount).map_err(|_| LedgerError::Overflow)?;
        let balance = checked_apply(self.stack(member), delta, self.limits.ceiling)?;
        self.escrow.insert(member, held);
        self.stacks.insert(member, balance);
        Ok(self.push(
            member,
            Some(member),
            Some(hand),
            Reason::Refund,
            delta,
            balance,
        ))
    }

    /// `Settle(awards)`: pay each member's award from escrow, guarded by
    /// `SettleGuard` (the awards total exactly the chips in the pot), then
    /// close the hand. Returns one entry per non-zero award, in member order.
    ///
    /// The guard is checked first, so a wrong total always reports
    /// [`LedgerError::SettleMismatch`]. Awards are not capped by the table
    /// maximum: any award that passes the guard keeps every stack within the
    /// ceiling by conservation, so a legal hand can always settle (#149).
    ///
    /// # Errors
    ///
    /// No hand is in play, the totals differ, or an award goes to an
    /// unknown member.
    pub fn settle(&mut self, awards: &BTreeMap<M, u64>) -> Result<Vec<Entry<S, M>>, LedgerError> {
        let hand = self.hand.ok_or(LedgerError::NoHandInProgress)?;
        let pot = self.pot()?;
        let total = awards
            .values()
            .try_fold(0u64, |sum, a| sum.checked_add(*a))
            .ok_or(LedgerError::Overflow)?;
        if total != pot {
            return Err(LedgerError::SettleMismatch { awards: total, pot });
        }
        let mut next = Vec::new();
        for (member, award) in awards.iter().filter(|(_, a)| **a > 0) {
            let stack = *self.stacks.get(member).ok_or(LedgerError::UnknownMember)?;
            let delta = i64::try_from(*award).map_err(|_| LedgerError::Overflow)?;
            next.push((
                *member,
                delta,
                checked_apply(stack, delta, self.limits.ceiling)?,
            ));
        }
        self.escrow.clear();
        self.hand = None;
        Ok(next
            .into_iter()
            .map(|(member, delta, balance)| {
                self.stacks.insert(member, balance);
                // A settlement award is a system action: no member acted.
                self.push(member, None, Some(hand), Reason::Award, delta, balance)
            })
            .collect())
    }

    fn push(
        &mut self,
        member: M,
        actor: Option<M>,
        hand: Option<u32>,
        reason: Reason,
        amount: i64,
        balance: u64,
    ) -> Entry<S, M> {
        // The sequence is monotonic across hands: it comes from the
        // counter, not from a stored entry list, so it stays continuous
        // after compaction (#294). It saturates at `u64::MAX` rather than
        // wrapping — unreachable in practice, and a wrap would alias
        // receipts.
        let seq = self.next_seq.saturating_add(1);
        self.next_seq = seq;
        Entry {
            seq,
            session: self.session.clone(),
            member,
            actor,
            hand,
            reason,
            amount,
            balance,
        }
    }

    /// A member's stack (0 for members with no entries).
    #[must_use]
    pub fn stack(&self, member: M) -> u64 {
        self.stack_entry(member).unwrap_or(0)
    }

    /// The stored balance, including zero, for a member with a stack entry.
    #[must_use]
    pub fn stack_entry(&self, member: M) -> Option<u64> {
        self.stacks.get(&member).copied()
    }

    /// A member's chips committed to the current hand.
    #[must_use]
    pub fn escrow(&self, member: M) -> u64 {
        self.escrow.get(&member).copied().unwrap_or(0)
    }

    /// Chips in the current hand's pot (all escrow).
    ///
    /// # Errors
    ///
    /// [`LedgerError::Overflow`], which conservation rules out.
    pub fn pot(&self) -> Result<u64, LedgerError> {
        self.escrow
            .values()
            .try_fold(0u64, |sum, v| sum.checked_add(*v))
            .ok_or(LedgerError::Overflow)
    }

    /// Total chips issued on this table, net of removals.
    #[must_use]
    pub const fn issued(&self) -> u64 {
        self.issued
    }

    /// The hand in play, if any.
    #[must_use]
    pub const fn hand(&self) -> Option<u32> {
        self.hand
    }

    /// The table session this ledger belongs to.
    #[must_use]
    pub fn session(&self) -> S {
        self.session.clone()
    }

    /// The table's limits.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Members with a stack entry, in order.
    pub fn members(&self) -> impl Iterator<Item = M> + '_ {
        self.stacks.keys().copied()
    }

    /// `ChipConservation`: stacks plus escrow equal chips issued, and escrow
    /// is empty between hands.
    #[must_use]
    pub fn is_conserved(&self) -> bool {
        let stacks: u128 = self.stacks.values().map(|v| u128::from(*v)).sum();
        let escrow: u128 = self.escrow.values().map(|v| u128::from(*v)).sum();
        stacks + escrow == u128::from(self.issued) && (self.hand.is_some() || escrow == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_apply_contract() {
        assert_eq!(checked_apply(5, 3, 10), Ok(8));
        assert_eq!(checked_apply(5, -5, 10), Ok(0));
        assert_eq!(
            checked_apply(5, -6, 10),
            Err(LedgerError::InsufficientChips)
        );
        assert_eq!(
            checked_apply(5, 6, 10),
            Err(LedgerError::ExceedsTableMaximum)
        );
        assert_eq!(
            checked_apply(u64::MAX, 1, u64::MAX),
            Err(LedgerError::Overflow)
        );
        assert_eq!(
            checked_apply(0, i64::MIN, 10),
            Err(LedgerError::InsufficientChips)
        );
    }

    #[test]
    fn limits_are_validated() {
        let bad = Limits {
            table_maximum: 11,
            ceiling: 10,
        };
        assert_eq!(
            Ledger::<u8, u8>::new(0, bad),
            Err(LedgerError::InvalidLimits)
        );
        let too_big = Limits {
            table_maximum: 1,
            ceiling: AMOUNT_CEILING + 1,
        };
        assert_eq!(
            Ledger::<u8, u8>::new(0, too_big),
            Err(LedgerError::InvalidLimits)
        );
        assert!(Ledger::<u8, u8>::new(0, Limits::default()).is_ok());
    }
}
