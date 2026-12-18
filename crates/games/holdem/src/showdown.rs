//! Showdown: best-hand evaluation, show order, and reveal / muck rules
//! (`docs/rules/holdem.md` §5).
//!
//! Each contender's best five-card hand comes from their two hole cards
//! plus the five board cards, evaluated with `dekki-holdem-eval` (#50).
//! Show order is the last river aggressor first when the river was bet,
//! otherwise the first contender clockwise from the button. In an all-in
//! showdown every contender's hole cards are revealed automatically; in a
//! non-all-in showdown the first player to show reveals, and each later
//! contender reveals only if their hand beats or ties the best hand shown
//! so far — a strictly worse hand is mucked and stays hidden from other
//! players (live views and replays; #55 consumes the module's
//! `card_visible` for the projections).

use dekki_holdem_eval::{Card as EvalCard, HandRank, evaluate_7};
use dekki_rules_core::{Card, Seat};

/// The outcome of evaluating one showdown, before pots are decomposed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowdownResult {
    /// Best hand per contender, in show order.
    pub ranks: Vec<(Seat, HandRank)>,
    /// Contenders in the order they show.
    pub order: Vec<Seat>,
    /// Contenders whose hole cards are revealed.
    pub shown: Vec<Seat>,
    /// Contenders whose hole cards stay hidden (non-all-in showdown, hand
    /// strictly worse than the best shown so far).
    pub mucked: Vec<Seat>,
    /// Every contender was all-in, so all hands reveal automatically.
    pub all_in: bool,
}

/// Next seat clockwise from `seat` among `1..=seat_count`.
fn next_clockwise(seat: Seat, seat_count: u8) -> Seat {
    // The successor is the Verus-proved `next_clockwise_seat` (#79):
    // the model's `NextCW`, wrapping from the last seat to seat 1
    // and staying seated, so show order cycles the table exactly.
    Seat(crate::seat_u8(dekki_ledger::next_clockwise_seat(
        u64::from(seat.0),
        u64::from(seat_count),
    )))
}

/// Contenders in show order: starting at `first`, then clockwise.
fn show_order(first: Seat, contenders: &[Seat], seat_count: u8) -> Vec<Seat> {
    let mut order = Vec::with_capacity(contenders.len());
    let mut seat = first;
    // Show-order completeness is the Verus-proved
    // `show_order_is_complete` (#79): the clockwise scan
    // stops exactly when the order holds every contender,
    // so nobody is left unasked to reveal or muck and nobody
    // shows twice. The order starts empty and grows by at
    // most one push per pass, entered only while incomplete,
    // so its length never passes the contender count and
    // this is the previous short-order scan exactly. The
    // scan continuation itself is likewise the
    // Verus-proved `show_order_scan_is_chosen` (#79):
    // continued exactly while the show order is not yet
    // complete, and never otherwise, so the loop keys on
    // the proved predicate rather than the bare negation
    // of `show_order_is_complete`.
    while dekki_ledger::show_order_scan_is_chosen(dekki_ledger::show_order_is_complete(
        crate::count_u64(order.len()),
        crate::count_u64(contenders.len()),
    )) {
        // Listed-contender membership is the Verus-proved
        // `seat_is_listed_contender` (#79): only a seat
        // listed among the contenders enters the show
        // order, so a folded or unranked seat is never
        // asked to reveal. The absent show-order-entry
        // branch is likewise the Verus-proved
        // `show_order_entry_absent_is_chosen` (#79):
        // chosen exactly when the scanned seat occurs
        // nowhere among the contenders, and never
        // otherwise, so skipping the seat while the
        // scan advances keys on the proved predicate
        // rather than the bare fallthrough after the
        // listed-contender branch. The trailing `else`
        // is reached only if the seat both is and is
        // not listed, which `seat_is_listed_contender`
        // excludes, so it is unreachable and likewise
        // skips the seat defensively.
        let contender_occurrences = crate::count_u64(
            contenders
                .iter()
                .filter(|&contender| contender == &seat)
                .count(),
        );
        if dekki_ledger::seat_is_listed_contender(contender_occurrences) {
            order.push(seat);
        } else if dekki_ledger::show_order_entry_absent_is_chosen(contender_occurrences) {
            // Not a listed contender: seat skipped, scan advances below.
        } else {
            // Unreachable: the listed-contender branch above
            // determines the occurrences half zero here.
            debug_assert!(
                false,
                "show-order entry branch choice fell through: \
                 contender_occurrences={contender_occurrences}"
            );
        }
        seat = next_clockwise(seat, seat_count);
    }
    order
}

/// Convert a rules-core card to the evaluator's card. Both types use the
/// same identifier: `suit * 13 + rank`, 0 is 2♣ and 51 is A♠.
fn to_eval_card(card: Card) -> EvalCard {
    EvalCard::from_index(card.id()).expect("rules-core card id is 0..52")
}

/// Evaluate the showdown.
///
/// `contenders` are the non-folded seats; `hole` holds each contender's
/// two hole cards; `board` is the five community cards; `river_aggressor`
/// is the seat that made the last bet or raise on the river, if any;
/// `all_in` is true when every contender is all-in. Degenerate input
/// terminates: contenders outside `1..=seat_count`, duplicates, and
/// contenders with no hole cards are dropped, and no ranked contenders
/// means an empty result.
///
/// # Errors
///
/// The evaluator refuses a hand whose seven cards are not distinct; the
/// engine only passes distinct cards, so this is unreachable in practice.
pub fn evaluate_showdown(
    contenders: &[Seat],
    hole: &[(Seat, [Card; 2])],
    board: &[Card; 5],
    button: Seat,
    river_aggressor: Option<Seat>,
    all_in: bool,
    seat_count: u8,
) -> Result<ShowdownResult, dekki_holdem_eval::EvalError> {
    let board_eval: [EvalCard; 5] = board.map(to_eval_card);
    let mut ranked: Vec<(Seat, HandRank)> = Vec::with_capacity(contenders.len());
    for &seat in contenders {
        // Degenerate input terminates: a seat outside the hand, a
        // duplicate contender, or a contender with no hole cards is
        // dropped (the engine passes none of these), so the clockwise
        // searches below only ever look for seats they can reach.
        // Seat membership is the Verus-proved `is_seated` (#79):
        // the model's `Seats` (`spec/HoldemPots.tla`).
        // Duplicate-seat is the Verus-proved
        // `seat_is_duplicate` (#79): a contender already
        // ranked would be ranked and asked to reveal twice,
        // so the repeat is dropped. Both halves together
        // are the Verus-proved `contender_is_admissible`
        // (#79): only a seated, non-duplicate contender
        // is admissible, and the duplicate scan still
        // short-circuits on the seated half, so it runs
        // only for a seated contender. Hole-card presence is
        // the Verus-proved `seat_has_hole_cards` (#79): a
        // contender with no hole-card entry has no hand
        // to evaluate, so it is dropped exactly as the
        // inline lookup miss dropped it. Admissibility and
        // hole-card presence together are the Verus-proved
        // `contender_is_rankable` (#79): only an admissible
        // contender with hole cards is ranked, and the
        // hole-card scan still short-circuits on the
        // admissible half, so it runs only for an
        // admissible contender. The drop decision
        // itself is likewise the Verus-proved
        // `contender_drop_is_chosen` (#79): chosen
        // exactly when the contender is not
        // rankable, and never otherwise, so the
        // drop keys on the proved predicate rather
        // than the bare negation of
        // `contender_is_rankable`.
        // The absent contender-drop branch is likewise
        // the Verus-proved
        // `contender_drop_absent_is_chosen` (#79): chosen
        // exactly when the contender is admissible and
        // has hole cards, and never otherwise, so
        // proceeding to hole-card evaluation keys on
        // the proved predicate rather than the bare
        // fallthrough after the contender-drop branch.
        // The trailing `else` is reached only if the
        // contender both is and is not rankable, which
        // `contender_drop_is_chosen` excludes, so it is
        // unreachable and likewise passes the contender
        // over defensively.
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(seat_count));
        let admissible = dekki_ledger::contender_is_admissible(
            seated,
            seated
                && dekki_ledger::seat_is_duplicate(crate::count_u64(
                    ranked.iter().filter(|(holder, _)| *holder == seat).count(),
                )),
        );
        let has_hole_cards = admissible
            && dekki_ledger::seat_has_hole_cards(crate::count_u64(
                hole.iter().filter(|(holder, _)| *holder == seat).count(),
            ));
        if dekki_ledger::contender_drop_is_chosen(admissible, has_hole_cards) {
            continue;
        } else if dekki_ledger::contender_drop_absent_is_chosen(admissible, has_hole_cards) {
            // The hole-card evaluation decision itself is
            // the Verus-proved
            // `hole_card_evaluation_is_chosen` (#79):
            // chosen exactly when a hole-card entry is
            // present for the contender, and never
            // otherwise, so evaluating and ranking the
            // entry keys on the proved predicate rather
            // than the bare presence of the entry, and a
            // contender with no entry is passed over
            // exactly as before. The absent hole-card
            // evaluation branch is likewise the
            // Verus-proved
            // `hole_card_evaluation_absent_is_chosen`
            // (#79): chosen exactly when no hole-card
            // entry is present for the contender, and
            // never otherwise, so passing the contender
            // over unranked keys on the proved predicate
            // rather than the bare fallthrough after the
            // hole-card evaluation branch. In its
            // `else if` the hole-entry presence half is
            // therefore always false — determined by the
            // hole-card evaluation branch above it — so
            // no other combination reaches it; it is
            // kept as the proved, named decision, and
            // the trailing `else` is unreachable and
            // passes the contender over defensively.
            let hole_entry = hole.iter().find(|(holder, _)| *holder == seat);
            let has_hole_entry = hole_entry.is_some();
            if dekki_ledger::hole_card_evaluation_is_chosen(has_hole_entry) {
                let (_, cards) =
                    hole_entry.expect("hole-card evaluation chosen exactly when entry present");
                let seven = [
                    to_eval_card(cards[0]),
                    to_eval_card(cards[1]),
                    board_eval[0],
                    board_eval[1],
                    board_eval[2],
                    board_eval[3],
                    board_eval[4],
                ];
                ranked.push((seat, evaluate_7(seven)?));
            } else if dekki_ledger::hole_card_evaluation_absent_is_chosen(has_hole_entry) {
                // No hole-card entry: contender passed over unranked.
            } else {
                // Unreachable: the hole-card evaluation branch above
                // determines the hole-entry presence half false here.
                debug_assert!(
                    false,
                    "hole-card evaluation branch choice fell through: \
                     has_hole_entry={has_hole_entry}"
                );
            }
        } else {
            // Unreachable: the contender-drop branch above
            // determines both halves true here.
            debug_assert!(
                false,
                "contender-drop branch choice fell through: \
                 admissible={admissible}, has_hole_cards={has_hole_cards}"
            );
        }
    }

    // Whether anyone is left to rank is the Verus-proved
    // `has_ranked_contender` (#79): with no ranked contender
    // there is no first shower to search for clockwise, so
    // the result is empty; with at least one, show order and
    // reveal proceed exactly as before. The empty-result
    // decision itself is likewise the Verus-proved
    // `empty_showdown_is_chosen` (#79): chosen exactly when
    // no contender was ranked, and never otherwise, so the
    // early return keys on the proved predicate rather than
    // the bare negation of `has_ranked_contender`. The absent
    // empty-showdown branch is likewise the Verus-proved
    // `empty_showdown_absent_is_chosen` (#79): chosen
    // exactly when at least one contender was ranked, and
    // never otherwise, so proceeding to show order and
    // reveal keys on the proved predicate rather than the
    // bare fallthrough after the empty-showdown branch.
    // The trailing `else` is reached only if a contender
    // both was and was not ranked, which
    // `empty_showdown_is_chosen` excludes, so it is
    // unreachable and likewise returns the empty result
    // defensively.
    let has_ranked = dekki_ledger::has_ranked_contender(crate::count_u64(ranked.len()));
    if dekki_ledger::empty_showdown_is_chosen(has_ranked) {
        return Ok(ShowdownResult {
            ranks: Vec::new(),
            order: Vec::new(),
            shown: Vec::new(),
            mucked: Vec::new(),
            all_in,
        });
    } else if dekki_ledger::empty_showdown_absent_is_chosen(has_ranked) {
        // At least one ranked contender: proceed to show order/reveal.
    } else {
        // Unreachable: the empty-showdown branch above
        // determines the ranked half true here.
        debug_assert!(
            false,
            "empty-showdown branch choice fell through: has_ranked={has_ranked}"
        );
        return Ok(ShowdownResult {
            ranks: Vec::new(),
            order: Vec::new(),
            shown: Vec::new(),
            mucked: Vec::new(),
            all_in,
        });
    }

    // Show order: the last river aggressor first when the river was bet,
    // otherwise the first contender clockwise from the button.
    let contender_seats: Vec<Seat> = ranked.iter().map(|(seat, _)| *seat).collect();
    // Listed-contender membership is the Verus-proved
    // `seat_is_listed_contender` (#79) for both
    // first-shower picks: the river aggressor shows
    // first only when listed among the ranked
    // contenders, and the clockwise search from the
    // button stops at the first listed contender.
    // Both halves together are the Verus-proved
    // `river_aggressor_shows_first` (#79): the
    // aggressor shows first exactly when one is
    // present and listed, and never otherwise. The
    // listed half still short-circuits on the
    // aggressor half, so its scan is computed only
    // when an aggressor exists, and either failing
    // still falls back to the clockwise search. The
    // search continuation itself is likewise the
    // Verus-proved `first_shower_search_is_chosen`
    // (#79): continued exactly while the scanned seat
    // is not a listed contender, and never otherwise,
    // so the loop keys on the proved predicate rather
    // than the bare negation of
    // `seat_is_listed_contender`. The absent
    // river-aggressor-shows-first branch is likewise
    // the Verus-proved
    // `river_aggressor_shows_first_absent_is_chosen`
    // (#79): chosen exactly when no river aggressor
    // is present or the aggressor is not listed, and
    // never otherwise, so falling back to the
    // clockwise search keys on the proved predicate
    // rather than the bare fallthrough after the
    // river-aggressor branch. The trailing `else` is
    // reached only if the aggressor both shows first
    // and does not, which `river_aggressor_shows_first`
    // excludes, so it is unreachable and likewise
    // falls back to the clockwise search defensively.
    let has_river_aggressor = river_aggressor.is_some();
    let is_listed_contender = has_river_aggressor
        && river_aggressor.is_some_and(|aggressor| {
            dekki_ledger::seat_is_listed_contender(crate::count_u64(
                contender_seats
                    .iter()
                    .filter(|&contender| contender == &aggressor)
                    .count(),
            ))
        });
    let clockwise_first = || {
        let mut seat = next_clockwise(button, seat_count);
        while dekki_ledger::first_shower_search_is_chosen(dekki_ledger::seat_is_listed_contender(
            crate::count_u64(
                contender_seats
                    .iter()
                    .filter(|&contender| contender == &seat)
                    .count(),
            ),
        )) {
            seat = next_clockwise(seat, seat_count);
        }
        seat
    };
    let first =
        if dekki_ledger::river_aggressor_shows_first(has_river_aggressor, is_listed_contender)
            && let Some(aggressor) = river_aggressor
        {
            aggressor
        } else if dekki_ledger::river_aggressor_shows_first_absent_is_chosen(
            has_river_aggressor,
            is_listed_contender,
        ) {
            clockwise_first()
        } else {
            // Unreachable: the river-aggressor branch above
            // determines both halves true here.
            debug_assert!(
                false,
                "river-aggressor first-shower branch choice fell through: \
             has_river_aggressor={has_river_aggressor}, \
             is_listed_contender={is_listed_contender}"
            );
            clockwise_first()
        };
    let order = show_order(first, &contender_seats, seat_count);

    // Reveal: all-in shows everything; otherwise the first shower reveals
    // and each later contender reveals only on beating or tying the best
    // hand shown so far.
    let mut shown = Vec::new();
    let mut mucked = Vec::new();
    // The best hand shown so far, as the packed rank
    // `hand_must_reveal` and `best_rank` below consume.
    let mut best_shown: Option<u64> = None;
    for &seat in &order {
        // Ranked membership is the Verus-proved
        // `seat_is_ranked` (#79): only a seat with a
        // ranked entry has a rank to reveal or muck
        // on, so a seat with no entry is dropped
        // exactly as the inline lookup miss dropped
        // it. The drop decision itself is likewise
        // the Verus-proved `show_seat_drop_is_chosen`
        // (#79): chosen exactly when the seat in
        // show order is not ranked, and never
        // otherwise, so the drop keys on the proved
        // predicate rather than the bare negation of
        // `seat_is_ranked`.
        // The absent show-seat-drop branch is likewise
        // the Verus-proved
        // `show_seat_drop_absent_is_chosen` (#79): chosen
        // exactly when the seat in show order is ranked,
        // and never otherwise, so proceeding to the
        // reveal/muck decision keys on the proved
        // predicate rather than the bare fallthrough
        // after the show-seat-drop branch. The trailing
        // `else` is reached only if the seat both is and
        // is not ranked, which `show_seat_drop_is_chosen`
        // excludes, so it is unreachable and likewise
        // passes the seat over defensively.
        let is_ranked = dekki_ledger::seat_is_ranked(crate::count_u64(
            ranked.iter().filter(|(holder, _)| *holder == seat).count(),
        ));
        if dekki_ledger::show_seat_drop_is_chosen(is_ranked) {
            continue;
        } else if dekki_ledger::show_seat_drop_absent_is_chosen(is_ranked) {
            let rank = ranked
                .iter()
                .find(|(holder, _)| *holder == seat)
                .map(|(_, rank)| *rank);
            // The ranked-entry reveal decision itself is
            // the Verus-proved
            // `ranked_seat_reveal_is_chosen` (#79):
            // chosen exactly when a rank entry is
            // present for the seat in show order, and
            // never otherwise, so proceeding to the
            // reveal/muck decision keys on the proved
            // predicate rather than the bare presence
            // of the rank entry, and a seat with no
            // entry is passed over exactly as before.
            // The absent ranked-seat reveal branch is
            // likewise the Verus-proved
            // `ranked_seat_reveal_absent_is_chosen`
            // (#79): chosen exactly when no rank entry
            // is present for the seat, and never
            // otherwise, so passing the seat over
            // without a reveal/muck decision keys on
            // the proved predicate rather than the
            // bare fallthrough after the ranked-seat
            // reveal branch. In its `else if` the
            // rank-entry presence half is therefore
            // always false — determined by the
            // ranked-seat reveal branch above it — so
            // no other combination reaches it; it is
            // kept as the proved, named decision, and
            // the trailing `else` is unreachable and
            // passes the seat over defensively.
            let has_rank_entry = rank.is_some();
            if dekki_ledger::ranked_seat_reveal_is_chosen(has_rank_entry) {
                let rank = rank.expect("ranked-seat reveal chosen exactly when rank entry present");
                // The reveal decision is the Verus-proved
                // `hand_must_reveal` (#79): the mucking rule in
                // `docs/rules/holdem.md` §5 — all-in reveals every
                // contender, otherwise a contender reveals exactly
                // when first to show or beating/tying the best hand
                // shown so far, and a strictly worse hand mucks hidden.
                // The muck decision itself is likewise the
                // Verus-proved `hand_muck_is_chosen` (#79): chosen
                // exactly when the hand need not reveal, and never
                // otherwise, so the muck keys on the proved
                // predicate rather than the bare trailing `else` of
                // `hand_must_reveal`.
                let must_reveal =
                    dekki_ledger::hand_must_reveal(all_in, u64::from(rank.raw()), best_shown);
                // The reveal decision itself is likewise the
                // Verus-proved `hand_reveal_is_chosen` (#79):
                // chosen exactly when the hand must reveal,
                // and never otherwise, so showing the seat
                // keys on the proved predicate rather than
                // the bare `must_reveal` flag, mirroring the
                // muck complement below.
                if dekki_ledger::hand_reveal_is_chosen(must_reveal) {
                    shown.push(seat);
                    // The best-shown update is the Verus-proved
                    // `best_rank` (#79): each revealed hand folds
                    // into the running maximum, so the bar a later
                    // contender must beat or tie is the best hand
                    // shown so far — not the first or last shown —
                    // exactly as the inline max kept it.
                    best_shown = dekki_ledger::best_rank(best_shown, Some(u64::from(rank.raw())));
                } else if dekki_ledger::hand_muck_is_chosen(must_reveal) {
                    mucked.push(seat);
                }
            } else if dekki_ledger::ranked_seat_reveal_absent_is_chosen(has_rank_entry) {
                // No rank entry: seat passed over, no reveal/muck decision.
            } else {
                // Unreachable: the ranked-seat reveal branch above
                // determines the rank-entry presence half false here.
                debug_assert!(
                    false,
                    "ranked-seat reveal branch choice fell through: \
                     has_rank_entry={has_rank_entry}"
                );
            }
        } else {
            // Unreachable: the show-seat-drop branch above
            // determines the ranked half true here.
            debug_assert!(
                false,
                "show-seat-drop branch choice fell through: \
                 is_ranked={is_ranked}"
            );
        }
    }

    // `ranks` is documented as in show order, so reorder the
    // contender-input-order evaluation to match `order` — a consumer
    // pairing `ranks[i]` with `order[i]` must get that shower's hand.
    // Ranked membership is the same Verus-proved `seat_is_ranked`
    // (#79) the reveal loop above keys on: a seat in show order
    // with no ranked entry has no rank to list and is dropped
    // exactly as the inline lookup miss dropped it. The guard
    // mirrors the `find` that still does the work — it always
    // holds for engine states, where `order` is built from the
    // ranked seats, and adds a second scan.
    let ranks: Vec<(Seat, HandRank)> = order
        .iter()
        .filter(|seat| {
            dekki_ledger::seat_is_ranked(crate::count_u64(
                ranked.iter().filter(|(holder, _)| holder == *seat).count(),
            ))
        })
        .filter_map(|seat| ranked.iter().find(|(holder, _)| holder == seat).copied())
        .collect();

    Ok(ShowdownResult {
        ranks,
        order,
        shown,
        mucked,
        all_in,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::Rank as CoreRank;
    use dekki_rules_core::Suit as CoreSuit;

    fn card(rank: CoreRank, suit: CoreSuit) -> Card {
        Card::new(rank, suit)
    }

    fn hole(a: Card, b: Card) -> [Card; 2] {
        [a, b]
    }

    fn board() -> [Card; 5] {
        [
            card(CoreRank::King, CoreSuit::Spades),
            card(CoreRank::Queen, CoreSuit::Spades),
            card(CoreRank::Jack, CoreSuit::Spades),
            card(CoreRank::Nine, CoreSuit::Clubs),
            card(CoreRank::Two, CoreSuit::Diamonds),
        ]
    }

    #[test]
    fn river_aggressor_shows_first() {
        // Board K♠ Q♠ J♠ 9♣ 2♦. Seat 1 holds A♠ T♠ (royal), seat 2 holds
        // A♥ K♥ (pair of kings), seat 3 holds 8♦ 7♦ (nothing).
        let contenders = vec![Seat(1), Seat(2), Seat(3)];
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Ace, CoreSuit::Spades),
                    card(CoreRank::Ten, CoreSuit::Spades),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Ace, CoreSuit::Hearts),
                    card(CoreRank::King, CoreSuit::Hearts),
                ),
            ),
            (
                Seat(3),
                hole(
                    card(CoreRank::Eight, CoreSuit::Diamonds),
                    card(CoreRank::Seven, CoreSuit::Diamonds),
                ),
            ),
        ];
        let result = evaluate_showdown(
            &contenders,
            &hole,
            &board(),
            Seat(1),
            Some(Seat(2)),
            false,
            3,
        )
        .expect("showdown");
        assert_eq!(result.order, vec![Seat(2), Seat(3), Seat(1)]);
        // Seat 2 shows a pair of kings; seat 3's hand is worse and mucks;
        // seat 1's royal beats it and shows.
        assert_eq!(result.shown, vec![Seat(2), Seat(1)]);
        assert_eq!(result.mucked, vec![Seat(3)]);
        // Regression: `ranks` is documented as in show order, but was
        // returned in contender input order, so `ranks[0]` was seat 1's
        // royal while the first shower was seat 2.
        let rank_seats: Vec<Seat> = result.ranks.iter().map(|(seat, _)| *seat).collect();
        assert_eq!(rank_seats, result.order);
        assert_eq!(
            result.ranks[2].1.category(),
            dekki_holdem_eval::HandCategory::StraightFlush
        );
    }

    #[test]
    fn checked_river_shows_clockwise_from_the_button() {
        let contenders = vec![Seat(1), Seat(2), Seat(3)];
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Ace, CoreSuit::Spades),
                    card(CoreRank::Ten, CoreSuit::Spades),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Ace, CoreSuit::Hearts),
                    card(CoreRank::King, CoreSuit::Hearts),
                ),
            ),
            (
                Seat(3),
                hole(
                    card(CoreRank::Eight, CoreSuit::Diamonds),
                    card(CoreRank::Seven, CoreSuit::Diamonds),
                ),
            ),
        ];
        let result = evaluate_showdown(&contenders, &hole, &board(), Seat(2), None, false, 3)
            .expect("showdown");
        assert_eq!(result.order, vec![Seat(3), Seat(1), Seat(2)]);
        assert_eq!(result.shown, vec![Seat(3), Seat(1)]);
        assert_eq!(result.mucked, vec![Seat(2)]);
    }

    #[test]
    fn all_in_showdown_reveals_every_hand() {
        let contenders = vec![Seat(1), Seat(2), Seat(3)];
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Ace, CoreSuit::Spades),
                    card(CoreRank::Ten, CoreSuit::Spades),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Ace, CoreSuit::Hearts),
                    card(CoreRank::King, CoreSuit::Hearts),
                ),
            ),
            (
                Seat(3),
                hole(
                    card(CoreRank::Eight, CoreSuit::Diamonds),
                    card(CoreRank::Seven, CoreSuit::Diamonds),
                ),
            ),
        ];
        let result = evaluate_showdown(&contenders, &hole, &board(), Seat(1), None, true, 3)
            .expect("showdown");
        assert_eq!(result.shown, vec![Seat(2), Seat(3), Seat(1)]);
        assert!(result.mucked.is_empty());
    }

    #[test]
    fn tying_hands_both_show() {
        // Board plays a royal for everyone: all three tie and all show.
        let board = [
            card(CoreRank::Ace, CoreSuit::Spades),
            card(CoreRank::King, CoreSuit::Spades),
            card(CoreRank::Queen, CoreSuit::Spades),
            card(CoreRank::Jack, CoreSuit::Spades),
            card(CoreRank::Ten, CoreSuit::Spades),
        ];
        let contenders = vec![Seat(1), Seat(2)];
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Two, CoreSuit::Clubs),
                    card(CoreRank::Three, CoreSuit::Diamonds),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Four, CoreSuit::Hearts),
                    card(CoreRank::Five, CoreSuit::Clubs),
                ),
            ),
        ];
        let result = evaluate_showdown(&contenders, &hole, &board, Seat(1), None, false, 2)
            .expect("showdown");
        assert_eq!(result.ranks[0].1, result.ranks[1].1);
        assert_eq!(result.shown, vec![Seat(2), Seat(1)]);
        assert!(result.mucked.is_empty());
    }

    #[test]
    fn best_shown_not_first_shown_sets_the_muck_bar() {
        // Board K♠ Q♠ J♠ 9♣ 2♦. Seat 1 shows first with A♥ K♥ (pair
        // of kings), seat 2 then shows A♠ T♠ (royal), and seat 3
        // holds A♣ T♣ (Broadway straight) — better than the first
        // hand shown but worse than the best, so it mucks. This
        // pins the reveal loop's best-shown fold (the proved
        // `best_rank`): keying on the first shown hand instead of
        // the running maximum would reveal seat 3.
        let contenders = vec![Seat(1), Seat(2), Seat(3)];
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Ace, CoreSuit::Hearts),
                    card(CoreRank::King, CoreSuit::Hearts),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Ace, CoreSuit::Spades),
                    card(CoreRank::Ten, CoreSuit::Spades),
                ),
            ),
            (
                Seat(3),
                hole(
                    card(CoreRank::Ace, CoreSuit::Clubs),
                    card(CoreRank::Ten, CoreSuit::Clubs),
                ),
            ),
        ];
        let result = evaluate_showdown(
            &contenders,
            &hole,
            &board(),
            Seat(1),
            Some(Seat(1)),
            false,
            3,
        )
        .expect("showdown");
        assert_eq!(result.order, vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(result.shown, vec![Seat(1), Seat(2)]);
        assert_eq!(result.mucked, vec![Seat(3)]);
        // Seat 3's straight really does beat seat 1's pair, so the
        // muck above is the best-shown bar at work, not rank order.
        assert!(result.ranks[2].1 > result.ranks[0].1);
        assert!(result.ranks[2].1 < result.ranks[1].1);
    }

    #[test]
    fn no_ranked_contenders_returns_an_empty_result() {
        // Regression: with no contenders (or none holding hole cards)
        // the first-shower search cycled seats forever instead of
        // returning. The engine never calls it this way, but a public
        // helper must terminate on degenerate input.
        let result =
            evaluate_showdown(&[], &[], &board(), Seat(1), None, false, 3).expect("empty showdown");
        assert!(result.ranks.is_empty());
        assert!(result.order.is_empty());
        assert!(result.shown.is_empty());
        assert!(result.mucked.is_empty());

        let result = evaluate_showdown(&[Seat(1), Seat(2)], &[], &board(), Seat(1), None, true, 3)
            .expect("hole-less showdown");
        assert!(result.order.is_empty());
        assert!(result.all_in);
    }

    #[test]
    fn duplicate_and_out_of_range_contenders_are_dropped() {
        // A duplicated contender must show once, and a seat outside
        // `1..=seat_count` must not send the clockwise search around
        // the table forever.
        let hole = vec![
            (
                Seat(1),
                hole(
                    card(CoreRank::Ace, CoreSuit::Spades),
                    card(CoreRank::Ten, CoreSuit::Spades),
                ),
            ),
            (
                Seat(2),
                hole(
                    card(CoreRank::Ace, CoreSuit::Hearts),
                    card(CoreRank::King, CoreSuit::Hearts),
                ),
            ),
            (
                Seat(9),
                hole(
                    card(CoreRank::Eight, CoreSuit::Diamonds),
                    card(CoreRank::Seven, CoreSuit::Diamonds),
                ),
            ),
        ];
        let result = evaluate_showdown(
            &[Seat(1), Seat(1), Seat(2), Seat(9)],
            &hole,
            &board(),
            Seat(1),
            None,
            false,
            3,
        )
        .expect("showdown");
        assert_eq!(result.order, vec![Seat(2), Seat(1)]);
        assert_eq!(result.ranks.len(), 2);
        // The ranks reorder lists exactly the ranked seats, in
        // show order: the dropped duplicate and out-of-range
        // contenders have no ranked entry to list.
        let rank_seats: Vec<Seat> = result.ranks.iter().map(|(seat, _)| *seat).collect();
        assert_eq!(rank_seats, result.order);
    }
}
