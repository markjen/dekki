//! History reads: `ListHands`, `GetHand` and `ListChipEntries` over the
//! committed event log, plus `ListMySessions` over the account table index
//! (`crate::accounts`), verified against each table's head.
//!
//! Every read verifies membership first, and accepts active, leaving or
//! retired members: a retired member keeps access to the history they
//! took part in (#70). Hand starts record their seated participants
//! (#86, `spec/Membership.tla` `RecordedParticipantsMatchSeats`), so a
//! retired member's `ListHands`/`GetHand` are scoped to hands whose
//! recorded participants include one of their member IDs — hands played
//! before they joined or after they left are not theirs to read. A hand
//! whose log row predates participant recording carries none and stays
//! table-scoped: non-participation cannot be proved from the log, and
//! denying it could take away history the member did take part in.
//! Active and leaving members are unscoped — they can watch the table
//! live — and `ListChipEntries` is always the viewer's own rows: every
//! member ID bound to their principal, so rows recorded under an ID an
//! account link retired stay reachable alongside the kept ID's rows.
//!
//! The reads are read-time projections over the committed log (see
//! `dekki_table::projection`): no worker, no second store. Hand summaries
//! come from `HandStarted` events plus the hand's completion record in
//! the log (#86): the `HandEnded` event appended in the settlement
//! commit carries the outcome, per-hand scores and
//! `completed_at_unix_ms`, and the settlement rows (#288) carry the
//! per-member awards. Hands ended before completion was recorded fall
//! back to deriving the outcome from those rows: `Reason::Award`
//! entries make it played, and a hand whose commits were refunded in
//! full with no awards was voided; their scores and completion time
//! stay unset. A hand with neither record nor proving rows is in
//! progress (outcome unspecified).
//! Chip rows come from chip-bearing events, mapped by
//! `projection::chip_entry`. A game selection ends the previous
//! hand's history window: selection is only possible between hands,
//! so the next run's `GameSelected` is never part of the hand before
//! it, and no chip or settlement row after a selection is attributed
//! to that hand. A settled hand's replay ends with a `HandCompleted`
//! event carrying the same summary as the response, placed at the
//! last settlement-proving row's cursor and version, and nothing after
//! that row is replayed: events committed between settlement and the
//! next hand (a member joining, say) belong to the table, not to the
//! settled hand. An in-progress hand has no such event.
//!
//! `GetHand` card faces are decided by the #55 visibility function:
//! the hand's stored public card events (#452) are replayed through
//! `dekki_rules_core::visibility::replay` and only faces that
//! projection returns are emitted (see `project_hand_events`). The
//! stored log carries no deck order, `CardMoved` records or per-step
//! module states, and no private dealt cards, so the replay is the
//! rail projection of the public faces — a participant's own dealt
//! cards cannot be reconstructed from the log yet, and folded, burn
//! and undealt cards have no stored event and never appear. Wiring
//! the full participant replay needs the game flow to record the
//! authoritative movements (#73); until then every other event kind
//! stays deny-by-default here. Chip rows come from chip-bearing events
//! (`TableEvent::ChipAdjusted`, landed with #63 in #73 slice 3); host
//! adjustments are refused during a hand, so a hand replay never
//! contains one.

use std::collections::{BTreeMap, BTreeSet};

use dekki_auth::{Principal, Verifier};
use dekki_proto::v1::{
    CardList, CardsRevealed, ChipEntry, EventView, GetHandRequest, GetHandResponse, HandCompleted,
    HandOutcome, HandStarted, ListChipEntriesRequest, ListChipEntriesResponse, ListHandsRequest,
    ListHandsResponse, ListMySessionsRequest, ListMySessionsResponse, MemberAmount, PlayedCards,
    SessionSummary, event_view,
};
use dekki_rules_core::{
    Card, CardMoved, Dealt, Entropy, GameModule, HandCards, Seat, Transition, Viewer, Zone,
    commitment::Salt,
    visibility::{ReplayStep, replay as visibility_replay},
};
use dekki_store::{Page, Store, StoreError, TableId};
use dekki_table::{
    command::{CommandError, Head, Sequenced},
    lifecycle::{MemberId, MemberState},
    projection::{
        HandSettlement, HandStart, chip_entry, clamp_page_size, decode_cursor_token, hand_id_for,
        page, summarize_hand,
    },
};

use crate::{
    Service, ServiceError,
    accounts::{ACCOUNTS_INDEX, account_key_prefix},
    flow::card_to_proto,
    machine::{SessionState, TableError, TableEvent, wire_phase},
    safety::blocks::blocked_principals,
};

impl<St, V> Service<St, V>
where
    St: Store<SessionState, TableEvent, Principal>,
    V: Verifier,
{
    /// List the hands on one table, newest first, with bounded paging.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown session,
    /// `PERMISSION_DENIED` for a non-member, or
    /// [`ServiceError::InvalidArgument`] for a malformed page token.
    pub fn list_hands(
        &self,
        principal: &Principal,
        request: &ListHandsRequest,
    ) -> Result<ListHandsResponse, ServiceError> {
        let table = TableId(request.session_id.clone());
        let head = self.store().head(&table)?;
        let viewer = self.history_member(&head, principal)?;
        let events = self.read_all_events(&table)?;
        let starts = hand_starts(&events);
        let settlements = hand_settlements(&events);
        // Newest first, scoped to the hands a retired viewer took
        // part in (see the module docs).
        let mut starts: Vec<&HandStart> = starts
            .iter()
            .filter(|start| self.hand_visible_to(&head, principal, viewer, start))
            .collect();
        starts.reverse();
        let page_size = clamp_page_size(request.page_size);
        let after = decode_page_token(&request.page_token)?;
        let (items, next_page_token) = page(
            &starts,
            |start| start.started_cursor,
            after,
            true,
            page_size,
        );
        Ok(ListHandsResponse {
            hands: items
                .iter()
                .map(|start| {
                    summarize_hand(
                        start,
                        settlements
                            .get(&start.hand_id)
                            .map(|found| &found.settlement),
                    )
                })
                .collect(),
            next_page_token,
        })
    }

    /// Replay one hand for a participant, paged by event cursor.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown session or hand,
    /// `PERMISSION_DENIED` for a non-member, or
    /// [`ServiceError::InvalidArgument`] for a malformed page token.
    pub fn get_hand(
        &self,
        principal: &Principal,
        request: &GetHandRequest,
    ) -> Result<GetHandResponse, ServiceError> {
        let table = TableId(request.session_id.clone());
        let head = self.store().head(&table)?;
        let viewer = self.history_member(&head, principal)?;
        let events = self.read_all_events(&table)?;
        let starts = hand_starts(&events);
        // A hand outside a retired viewer's participation scope reads
        // as unknown, exactly like a hand that never started: the
        // response does not confirm that other hands exist.
        let start = starts
            .iter()
            .find(|start| {
                start.hand_id == request.hand_id
                    && self.hand_visible_to(&head, principal, viewer, start)
            })
            .ok_or(ServiceError::NotFound)?;
        // The hand's window runs from its start to the next hand start
        // or game selection, whichever comes first: a selection is only
        // possible between hands, so it and everything after it belong
        // to the next run, never to this hand.
        let hand_events: Vec<&Sequenced<TableEvent>> = events
            .iter()
            .skip_while(|sequenced| sequenced.cursor < start.started_cursor)
            .take_while(|sequenced| {
                sequenced.cursor == start.started_cursor
                    || !matches!(
                        &sequenced.event,
                        TableEvent::HandStarted { .. } | TableEvent::GameSelected { .. }
                    )
            })
            .collect();
        let mut projected = project_hand_events(&hand_events, &start.hand_id);
        let settlements = hand_settlements(&events);
        let summary = summarize_hand(
            start,
            settlements
                .get(&start.hand_id)
                .map(|found| &found.settlement),
        );
        // A settled hand's replay ends with its completion: the wire
        // event carries the same summary as the response, at the last
        // settlement-proving row's cursor and version. That row is a
        // chip event, which the replay itself never emits, so the
        // cursor cannot collide with a projected event. Projected
        // events after that row — the window runs to the next hand
        // start or selection, so a member joining between hands lands
        // in it — belong to the table after the hand, not to the hand,
        // and are dropped so the completion stays last.
        if let Some(found) = settlements.get(&start.hand_id) {
            projected.retain(|view| view.cursor < found.terminal_cursor);
            projected.push(EventView {
                cursor: found.terminal_cursor,
                state_version: found.terminal_version,
                hand_id: Some(start.hand_id.clone()),
                event: Some(event_view::Event::HandCompleted(HandCompleted {
                    summary: Some(summary.clone()),
                })),
            });
        }
        let page_size = clamp_page_size(request.page_size);
        let after = decode_page_token(&request.page_token)?;
        let (items, next_page_token) =
            page(&projected, |view| view.cursor, after, false, page_size);
        Ok(GetHandResponse {
            hand: Some(summary),
            events: items.into_iter().cloned().collect(),
            next_page_token,
        })
    }

    /// List the viewer's own chip ledger rows on one table, newest first.
    ///
    /// Own means every member ID bound to the viewer's principal: an
    /// account link that keeps the guest membership retires the account
    /// ID with its ledger intact (#66), and those rows are the same
    /// person's. No other member's rows are returned.
    ///
    /// Rows come from the committed `TableEvent::ChipAdjusted` events,
    /// mapped by `dekki_table::projection::chip_entry`. Host adjustments
    /// happen between hands, so their rows carry no hand; a hand's
    /// settlement rows (commits, refunds, awards, #288) carry the hand
    /// they belong to — the latest `HandStarted` before the entry, the
    /// same hand_id `hand_starts` derives, unless a game selection
    /// intervened: a selection ends the previous hand's attribution.
    /// A refund row's reason tells the two refunds apart: the escrow a
    /// voided hand returns in its terminal commit is not an uncalled
    /// excess return, even though the ledger records both as
    /// `Reason::Refund`.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown session,
    /// `PERMISSION_DENIED` for a non-member, or
    /// [`ServiceError::InvalidArgument`] for a malformed page token.
    pub fn list_chip_entries(
        &self,
        principal: &Principal,
        request: &ListChipEntriesRequest,
    ) -> Result<ListChipEntriesResponse, ServiceError> {
        let table = TableId(request.session_id.clone());
        let head = self.store().head(&table)?;
        self.history_member(&head, principal)?;
        let viewer_ids: BTreeSet<String> = head
            .state
            .membership
            .members_for(principal)
            .iter()
            .map(|member| member.0.to_string())
            .collect();
        let events = self.read_all_events(&table)?;
        let settlements = hand_settlements(&events);
        let mut current_hand: Option<String> = None;
        let entries: Vec<ChipEntry> = events
            .iter()
            .filter_map(|sequenced| match &sequenced.event {
                TableEvent::HandStarted { .. } => {
                    current_hand = Some(hand_id_for(sequenced.cursor));
                    None
                }
                // A selection ends the previous hand's attribution: a
                // row after it belongs to no hand until the next start.
                TableEvent::GameSelected { .. } => {
                    current_hand = None;
                    None
                }
                TableEvent::ChipAdjusted { entry } => {
                    // Only a hand's rows carry a hand: the ledger's
                    // hand counter marks them (`entry.hand`), and the
                    // hand is the latest one started before this entry.
                    let hand_id = entry.hand.is_some().then(|| current_hand.clone()).flatten();
                    let mut row = chip_entry(&table.0, entry, hand_id.clone(), sequenced.cursor);
                    // The projection labels every refund an uncalled
                    // excess return. A voided hand's escrow refunds
                    // land in its terminal commit — the version the
                    // settlement derivation reports — and are not
                    // uncalled excess; an earlier mid-hand return in
                    // the same hand keeps its reason.
                    if matches!(entry.reason, dekki_ledger::Reason::Refund)
                        && let Some(found) = hand_id.as_ref().and_then(|id| settlements.get(id))
                        && found.settlement.outcome == HandOutcome::Void
                        && sequenced.version == found.terminal_version
                    {
                        row.reason = "hand voided; escrow returned".to_owned();
                    }
                    Some(row)
                }
                _ => None,
            })
            .collect();
        let mut entries: Vec<&ChipEntry> = entries
            .iter()
            .filter(|entry| viewer_ids.contains(&entry.member_id))
            .collect();
        // Newest first: `page` takes descending pages from the front, so
        // the rows must already be in delivery order (see `list_hands`).
        entries.reverse();
        let page_size = clamp_page_size(request.page_size);
        let after = decode_page_token(&request.page_token)?;
        let (items, next_page_token) =
            page(&entries, |entry| entry.event_cursor, after, true, page_size);
        Ok(ListChipEntriesResponse {
            entries: items.into_iter().map(|entry| (*entry).clone()).collect(),
            next_page_token,
        })
    }

    /// List the caller's tables, resumable and archived, with bounded paging.
    ///
    /// The account table index ([`crate::accounts`]) is scanned by the
    /// caller's `{issuer}/{subject}/` prefix in key order, so tables come
    /// back in table-ID order. The index is a hint and the head is the
    /// truth. Each entry is verified against its table's head on every
    /// read: an entry for a table that no longer exists, or whose
    /// membership does not know the caller, is skipped. A retired or
    /// leaving member still sees the table (history-only, per #70), with
    /// the table's own phase.
    ///
    /// Blocking (#71) hides a table from this list — the Recent
    /// tables — while a member the caller blocked is active on it.
    /// Only the caller's own blocks hide: a member who blocked the
    /// caller is never revealed here, and unblocking brings the table
    /// back. The table itself, its history reads and the caller's
    /// membership are untouched.
    ///
    /// The page token names the last table scanned, so skipped entries
    /// never repeat or stall paging. A page can hold fewer sessions than
    /// the page size only when entries were skipped or the list ended,
    /// and the next-page token is empty exactly when no later entry
    /// would be delivered — a full page whose remaining entries are all
    /// skipped is the last page, not a page before an empty one.
    ///
    /// `updated_at_unix_ms` is the head's last activity time (#359), or 0
    /// for a table created before the service recorded it.
    ///
    /// # Errors
    ///
    /// `INVALID_ARGUMENT` for a malformed page token, or a store error.
    pub fn list_my_sessions(
        &self,
        principal: &Principal,
        request: &ListMySessionsRequest,
    ) -> Result<ListMySessionsResponse, ServiceError> {
        let prefix = account_key_prefix(principal);
        let caller_blocks = blocked_principals(self.store(), principal)?;
        let page_size = clamp_page_size(request.page_size) as usize;
        let mut after = match request.page_token.as_str() {
            "" => None,
            token => Some(format!("{prefix}{}", decode_table_token(token)?)),
        };
        let mut sessions = Vec::new();
        let mut last_scanned = None;
        let mut exhausted = false;
        while sessions.len() < page_size {
            let want = u32::try_from(page_size - sessions.len()).unwrap_or(u32::MAX);
            let scan =
                self.store()
                    .list_entries(ACCOUNTS_INDEX, &prefix, after.as_deref(), want)?;
            for (key, _standing) in &scan.entries {
                let Some(table) = key.strip_prefix(&prefix) else {
                    continue;
                };
                last_scanned = Some(table.to_owned());
                if let Some(summary) =
                    self.verified_summary(&TableId(table.to_owned()), principal, &caller_blocks)?
                {
                    sessions.push(summary);
                }
            }
            match scan.next_after {
                Some(next) if !scan.entries.is_empty() => after = Some(next),
                _ => {
                    exhausted = true;
                    break;
                }
            }
        }
        if !exhausted {
            // A full page: look ahead so the last page ends with an empty
            // token instead of one more, empty page. Existence is not
            // enough — every remaining entry may be skipped (stale, or
            // hidden by blocking) — so scan until an entry verifies
            // against its head or the index ends. The token still names
            // the last table this page scanned, so the next page
            // re-verifies the skipped entries it passes; they deliver
            // nothing and cannot repeat a session.
            exhausted = true;
            'lookahead: loop {
                let scan = self.store().list_entries(
                    ACCOUNTS_INDEX,
                    &prefix,
                    after.as_deref(),
                    dekki_store::MAX_PAGE_LIMIT,
                )?;
                for (key, _standing) in &scan.entries {
                    let Some(table) = key.strip_prefix(&prefix) else {
                        continue;
                    };
                    if self
                        .verified_summary(&TableId(table.to_owned()), principal, &caller_blocks)?
                        .is_some()
                    {
                        exhausted = false;
                        break 'lookahead;
                    }
                }
                match scan.next_after {
                    Some(next) if !scan.entries.is_empty() => after = Some(next),
                    _ => break,
                }
            }
        }
        let next_page_token = match (exhausted, last_scanned) {
            (false, Some(table)) => encode_table_token(&table),
            _ => String::new(),
        };
        Ok(ListMySessionsResponse {
            sessions,
            next_page_token,
        })
    }

    /// The caller's summary of `table`, or `None` when the index entry is
    /// stale (the table is gone or its membership never knew the
    /// caller) or when blocking hides the table: a member the caller
    /// blocked is active on it (#71).
    fn verified_summary(
        &self,
        table: &TableId,
        principal: &Principal,
        caller_blocks: &[Principal],
    ) -> Result<Option<SessionSummary>, ServiceError> {
        let head = match self.store().head(table) {
            Ok(head) => head,
            Err(StoreError::NotFound) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if head.state.membership.member_for(principal).is_none() {
            return Ok(None);
        }
        let hidden_by_block = !caller_blocks.is_empty()
            && head.state.lifecycle().members().iter().any(|member| {
                head.state
                    .membership
                    .principal_for(*member)
                    .is_some_and(|member_principal| {
                        member_principal != principal && caller_blocks.contains(member_principal)
                    })
            });
        if hidden_by_block {
            return Ok(None);
        }
        Ok(Some(SessionSummary {
            session_id: table.0.clone(),
            title: head.state.title.clone(),
            phase: wire_phase(head.state.lifecycle().phase()) as i32,
            updated_at_unix_ms: head.state.last_activity_ms,
        }))
    }

    /// The caller's member ID for history reads: any member the table ever
    /// had — active, leaving or retired. A stranger is not a member.
    fn history_member(
        &self,
        head: &Head<SessionState>,
        principal: &Principal,
    ) -> Result<MemberId, ServiceError> {
        head.state
            .membership
            .member_for(principal)
            .ok_or(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember,
            )))
    }

    /// Whether `viewer` may read `start`'s hand in history. Everyone
    /// but a retired member may: active and leaving members can watch
    /// the table live. A retired member may read the hands they took
    /// part in — a recorded participant list containing any member ID
    /// bound to their principal (an account link can leave one person
    /// holding a retired ID and a later one) — plus hands whose log
    /// row predates participant recording, where non-participation
    /// cannot be proved.
    fn hand_visible_to(
        &self,
        head: &Head<SessionState>,
        principal: &Principal,
        viewer: MemberId,
        start: &HandStart,
    ) -> bool {
        if head.state.membership.state(viewer) != Some(MemberState::Retired) {
            return true;
        }
        start.participants.is_empty()
            || head
                .state
                .membership
                .members_for(principal)
                .iter()
                .any(|member| start.participants.contains(member))
    }

    /// Every committed event on the table, in cursor order.
    fn read_all_events(&self, table: &TableId) -> Result<Vec<Sequenced<TableEvent>>, ServiceError> {
        let mut after = 0u64;
        let mut all = Vec::new();
        loop {
            match self
                .store()
                .events_after(table, after, dekki_store::MAX_PAGE_LIMIT)?
            {
                Page::Events {
                    events,
                    next_cursor,
                    more,
                } => {
                    after = next_cursor;
                    all.extend(events);
                    if !more {
                        break;
                    }
                }
                Page::Reset { .. } => {
                    return Err(ServiceError::Unavailable(
                        "event log truncated; history beyond the retained log is unavailable"
                            .to_owned(),
                    ));
                }
            }
        }
        Ok(all)
    }
}

/// The hand starts in an event log, in cursor order. The hand number
/// counts starts within each game run, resetting when a new run begins.
fn hand_starts(events: &[Sequenced<TableEvent>]) -> Vec<HandStart> {
    let mut starts = Vec::new();
    let mut current_run: Option<String> = None;
    let mut hand_number = 0u64;
    for sequenced in events {
        match &sequenced.event {
            TableEvent::GameSelected { game_run_id, .. } => {
                if current_run.as_deref() != Some(game_run_id.as_str()) {
                    current_run = Some(game_run_id.clone());
                    hand_number = 0;
                }
            }
            TableEvent::HandStarted {
                rules,
                game_run_id,
                participants,
            } => {
                if current_run.as_deref() != Some(game_run_id.as_str()) {
                    current_run = Some(game_run_id.clone());
                    hand_number = 0;
                }
                hand_number += 1;
                starts.push(HandStart {
                    hand_id: hand_id_for(sequenced.cursor),
                    hand_number,
                    rules: rules.clone(),
                    game_run_id: game_run_id.clone(),
                    started_cursor: sequenced.cursor,
                    participants: participants.clone(),
                });
            }
            TableEvent::SessionChanged => {}
            // Chip events carry no hand: they never start one. Card
            // events belong to a hand that already started.
            TableEvent::ChipAdjusted { .. }
            | TableEvent::DefaultStackSet { .. }
            | TableEvent::HandEnded { .. }
            | TableEvent::CardsPlayed { .. }
            | TableEvent::CardsRevealed { .. }
            | TableEvent::BoardRevealed { .. } => {}
        }
    }
    starts
}

/// A hand's settlement plus where its replay completion event sits:
/// the cursor and version of the last row that proves the outcome
/// (the last award for a played hand, the last refund for a void).
struct FoundSettlement {
    settlement: HandSettlement,
    terminal_cursor: u64,
    terminal_version: u64,
}

/// The settlement each hand's chip rows prove, keyed by hand ID.
///
/// A hand's rows are the `ChipAdjusted` entries stamped with a hand
/// (`entry.hand`) between its `HandStarted` and the next hand start or
/// game selection — the same attribution `list_chip_entries` uses for
/// a row's linked hand.
/// The recorded completion (#86) decides the outcome, scores and
/// completion time when present; the rows still carry the awards,
/// aggregated per member in member order. Hands ended before
/// completion was recorded derive the outcome from the rows:
/// settlement awards (#288) are only appended when a finished hand
/// settles, so any award row makes the outcome played. A voided
/// (aborted) hand refunds every escrowed chip and pays no awards; a
/// mid-hand uncalled return always leaves the matched pot in escrow,
/// so commits refunded in full with no awards can only be the void.
/// Anything else — a hand still in progress, or a score-only hand
/// ended before recording — has no settlement here.
fn hand_settlements(events: &[Sequenced<TableEvent>]) -> BTreeMap<String, FoundSettlement> {
    #[derive(Default)]
    struct Rows {
        awards: BTreeMap<MemberId, u64>,
        committed: i128,
        refunded: i128,
        last_award: Option<(u64, u64)>,
        last_refund: Option<(u64, u64)>,
    }
    let mut by_hand: BTreeMap<String, Rows> = BTreeMap::new();
    let mut recorded: BTreeMap<String, FoundSettlement> = BTreeMap::new();
    let mut current: Option<String> = None;
    for sequenced in events {
        match &sequenced.event {
            TableEvent::HandStarted { .. } => {
                current = Some(hand_id_for(sequenced.cursor));
            }
            // A selection ends the previous hand's attribution.
            TableEvent::GameSelected { .. } => {
                current = None;
            }
            TableEvent::HandEnded {
                played,
                scores,
                completed_at_unix_ms,
                ..
            } => {
                // Attribute the record to the hand in progress at this
                // point in the log — the cursor-derived ID `hand_starts`
                // keys by, the same attribution chip rows use. The
                // event's stored `hand_id` is the client-supplied
                // `BeginHand` ID, a different namespace, so keying by it
                // would orphan the record under an ID no summary lookup
                // uses. A record with no hand in progress (before any
                // start, or after a game selection ended attribution)
                // is stray and settles nothing: it must not create a
                // phantom settlement.
                let Some(hand_id) = &current else { continue };
                // The first record wins: exactly one is appended per
                // ended hand, and a later duplicate (a replayed log
                // row) must not move the completion.
                recorded.entry(hand_id.clone()).or_insert(FoundSettlement {
                    settlement: HandSettlement {
                        outcome: if *played {
                            HandOutcome::Played
                        } else {
                            HandOutcome::Void
                        },
                        awards: Vec::new(),
                        scores: scores.clone(),
                        completed_at_unix_ms: *completed_at_unix_ms,
                    },
                    terminal_cursor: sequenced.cursor,
                    terminal_version: sequenced.version,
                });
            }
            TableEvent::ChipAdjusted { entry } if entry.hand.is_some() => {
                let Some(hand_id) = &current else { continue };
                let rows = by_hand.entry(hand_id.clone()).or_default();
                match entry.reason {
                    dekki_ledger::Reason::Award => {
                        if let Ok(amount) = u64::try_from(entry.amount)
                            && amount > 0
                        {
                            let total = rows.awards.entry(entry.member).or_default();
                            *total = total.saturating_add(amount);
                            rows.last_award = Some((sequenced.cursor, sequenced.version));
                        }
                    }
                    dekki_ledger::Reason::Commit(_) => {
                        rows.committed += i128::from(entry.amount);
                    }
                    dekki_ledger::Reason::Refund => {
                        rows.refunded += i128::from(entry.amount);
                        rows.last_refund = Some((sequenced.cursor, sequenced.version));
                    }
                    dekki_ledger::Reason::Grant(_)
                    | dekki_ledger::Reason::Correction(_)
                    | dekki_ledger::Reason::Removal(_) => {}
                }
            }
            _ => {}
        }
    }
    // Recorded hands settle even with no chip rows at all (score-only
    // games); give them an empty row set so the merge below sees them.
    for hand_id in recorded.keys() {
        by_hand.entry(hand_id.clone()).or_default();
    }
    by_hand
        .into_iter()
        .filter_map(|(hand_id, rows)| {
            if let Some(mut found) = recorded.remove(&hand_id) {
                found.settlement.awards = rows
                    .awards
                    .into_iter()
                    .map(|(member, amount)| MemberAmount {
                        member_id: member.0.to_string(),
                        amount,
                    })
                    .collect();
                return Some((hand_id, found));
            }
            let (outcome, terminal) = if !rows.awards.is_empty() {
                (HandOutcome::Played, rows.last_award)
            } else if rows.committed < 0 && rows.refunded == -rows.committed {
                (HandOutcome::Void, rows.last_refund)
            } else {
                return None;
            };
            let (terminal_cursor, terminal_version) = terminal?;
            Some((
                hand_id,
                FoundSettlement {
                    settlement: HandSettlement {
                        outcome,
                        awards: rows
                            .awards
                            .into_iter()
                            .map(|(member, amount)| MemberAmount {
                                member_id: member.0.to_string(),
                                amount,
                            })
                            .collect(),
                        scores: Vec::new(),
                        completed_at_unix_ms: 0,
                    },
                    terminal_cursor,
                    terminal_version,
                },
            ))
        })
        .collect()
}

/// Decode a history page token: empty means the first page.
/// Encode a table ID as an opaque `ListMySessions` page token: `t1-` plus
/// the lowercase hex of its UTF-8 bytes.
fn encode_table_token(table: &str) -> String {
    let hex: String = table.bytes().map(|b| format!("{b:02x}")).collect();
    format!("t1-{hex}")
}

/// Decode a `ListMySessions` page token back to its table ID.
fn decode_table_token(token: &str) -> Result<String, ServiceError> {
    let invalid =
        || ServiceError::InvalidArgument("page_token is not a valid session token".into());
    let hex = token.strip_prefix("t1-").ok_or_else(invalid)?;
    if hex.is_empty() || hex.len() % 2 != 0 {
        return Err(invalid());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(hex.get(i..i + 2).ok_or_else(invalid)?, 16).map_err(|_| invalid())
        })
        .collect::<Result<Vec<u8>, _>>()?;
    String::from_utf8(bytes).map_err(|_| invalid())
}

fn decode_page_token(token: &str) -> Result<Option<u64>, ServiceError> {
    match token {
        "" => Ok(None),
        token => decode_cursor_token(token).map(Some).ok_or_else(|| {
            ServiceError::InvalidArgument("page_token is not a valid history cursor".to_owned())
        }),
    }
}

/// The module the history replay projects through. It carries no game
/// state and no per-game rules: it exists so the replay runs the
/// shared #55 visibility function with its default zone rules (own
/// hand and face-up zones visible; stock, burn, kitty and discard
/// hidden from everyone). It never deals or applies an action.
struct PublicReplay;

/// `PublicReplay` never deals or applies, so its error is unreachable.
#[derive(Debug)]
struct PublicReplayError;

impl std::fmt::Display for PublicReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the history replay module does not deal or apply actions")
    }
}

impl std::error::Error for PublicReplayError {}

impl GameModule for PublicReplay {
    type Config = ();
    type State = ();
    type Action = ();
    type Event = ();
    type Error = PublicReplayError;

    const NAME: &'static str = "history-public-replay";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        Vec::new()
    }

    fn deal(
        &self,
        _config: &Self::Config,
        _seats: u8,
        _entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        Err(PublicReplayError)
    }

    fn legal_actions(
        &self,
        _state: &Self::State,
        _cards: &HandCards,
        _seat: Seat,
    ) -> Vec<Self::Action> {
        Vec::new()
    }

    fn apply(
        &self,
        _state: &Self::State,
        _cards: &HandCards,
        _seat: Seat,
        _action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        Err(PublicReplayError)
    }

    fn is_complete(&self, _state: &Self::State) -> bool {
        false
    }
}

/// The card faces each stored public card event may show in a replay,
/// keyed by event cursor, decided by the #55 visibility function.
///
/// The committed log records only public card actions (#452): faces
/// the committing step's rail projection already showed everyone. It
/// records no deck order, `CardMoved` records, per-step module states
/// or private dealt cards, so the authoritative hand cannot be
/// rebuilt from it. What can be rebuilt is the public hand: each
/// stored event becomes one replay step moving its faces from the
/// stock into the face-up zone the event names — a play to the trick,
/// a board deal to the board, a rule-authorized reveal face-up in
/// public — and [`visibility_replay`] projects every step for the
/// rail. Only faces that projection returns are kept, in the stored
/// (public) order. The membership check in `get_hand` decides who may
/// fetch the replay; the rail is the right viewer for the faces
/// themselves because the log holds no participant-private faces to
/// widen it with. A participant's own dealt cards stay unreplayable
/// until the game flow records the authoritative movements (#73).
///
/// Deny by default: an event naming another hand, an empty event, a
/// face repeated within or across events, or a log the visibility
/// replay refuses contributes no faces. Folded, burn and undealt
/// cards have no stored event and no zone is ever constructed for
/// them, so they cannot appear.
fn visible_public_faces(
    hand_events: &[&Sequenced<TableEvent>],
    hand_id: &str,
) -> BTreeMap<u64, Vec<Card>> {
    let mut steps: Vec<(u64, Zone, Vec<Card>)> = Vec::new();
    let mut seen: BTreeSet<Card> = BTreeSet::new();
    for sequenced in hand_events {
        let (zone, cards) = match &sequenced.event {
            TableEvent::CardsPlayed {
                hand_id: stored,
                cards,
                ..
            } if stored == hand_id => (Zone::Trick, cards),
            TableEvent::CardsRevealed {
                hand_id: stored,
                cards,
                ..
            } if stored == hand_id => (Zone::Public, cards),
            TableEvent::BoardRevealed {
                hand_id: stored,
                cards,
            } if stored == hand_id => (Zone::Board, cards),
            _ => continue,
        };
        let mut step_cards: BTreeSet<Card> = BTreeSet::new();
        if cards.is_empty()
            || cards
                .iter()
                .any(|card| seen.contains(card) || !step_cards.insert(*card))
        {
            continue;
        }
        seen.extend(step_cards);
        steps.push((sequenced.cursor, zone, cards.clone()));
    }
    if steps.is_empty() {
        return BTreeMap::new();
    }
    // The reconstructed deck is exactly the public faces, in the order
    // they became public; the salt and commitment are never exposed.
    let order: Vec<Card> = steps
        .iter()
        .flat_map(|(_, _, cards)| cards.iter().copied())
        .collect();
    let Ok((initial, _record)) = HandCards::from_order(order, Salt([0; 32])) else {
        return BTreeMap::new();
    };
    let mut seq = 0u32;
    let mut moves: Vec<Vec<CardMoved>> = Vec::with_capacity(steps.len());
    for (_, zone, cards) in &steps {
        let mut step_moves = Vec::with_capacity(cards.len());
        for card in cards {
            let Some(next) = seq.checked_add(1) else {
                return BTreeMap::new();
            };
            seq = next;
            step_moves.push(CardMoved {
                seq,
                card: *card,
                from: Zone::Stock,
                to: *zone,
            });
        }
        moves.push(step_moves);
    }
    let state = ();
    let replay_steps: Vec<ReplayStep<'_, ()>> = moves
        .iter()
        .map(|step_moves| ReplayStep {
            state: &state,
            moves: step_moves,
        })
        .collect();
    let Ok(views) = visibility_replay(&PublicReplay, &initial, &replay_steps, Viewer::Rail) else {
        return BTreeMap::new();
    };
    let mut visible = BTreeMap::new();
    for ((cursor, zone, cards), view) in steps.iter().zip(&views) {
        let shown: BTreeSet<Card> = view
            .zone(*zone)
            .map(|zone_view| zone_view.visible.iter().copied().collect())
            .unwrap_or_default();
        let faces: Vec<Card> = cards
            .iter()
            .copied()
            .filter(|card| shown.contains(card))
            .collect();
        if !faces.is_empty() {
            visible.insert(*cursor, faces);
        }
    }
    visible
}

/// Project one hand's stored events into its replay views.
///
/// Card faces come only from [`visible_public_faces`] — the #55
/// visibility projection — never straight from the stored event.
/// Every other kind is deny-by-default: lifecycle and hand-start
/// events carry no faces, a game selection is never a hand event
/// (the hand window already ends before it; this is the second
/// fence), and chip events are not hand events (a hand's settlement
/// rows occur mid-hand and are surfaced by `ListChipEntries`, not by
/// the replay). The exhaustive match fails
/// compilation when a new `TableEvent` variant lands, so a future
/// card-bearing event cannot slip into replays until its projection
/// is authorized. The shuffle commitment is never exposed: replay
/// carries an empty commitment, as in the live event read.
fn project_hand_events(hand_events: &[&Sequenced<TableEvent>], hand_id: &str) -> Vec<EventView> {
    use event_view::Event as Wire;
    let visible = visible_public_faces(hand_events, hand_id);
    let faces = |sequenced: &Sequenced<TableEvent>| {
        visible
            .get(&sequenced.cursor)
            .map(|cards| cards.iter().copied().map(card_to_proto).collect::<Vec<_>>())
    };
    hand_events
        .iter()
        .filter_map(|sequenced| {
            let event = match &sequenced.event {
                TableEvent::SessionChanged => {
                    Wire::SessionChanged(dekki_proto::v1::SessionChanged {})
                }
                TableEvent::GameSelected { .. } => return None,
                TableEvent::HandStarted { rules, .. } => Wire::HandStarted(HandStarted {
                    rules: Some(rules.clone()),
                    shuffle_commitment: vec![],
                }),
                // The completion record is surfaced by `get_hand` as
                // the synthesized `HandCompleted` at its cursor, not
                // projected twice.
                TableEvent::ChipAdjusted { .. }
                | TableEvent::DefaultStackSet { .. }
                | TableEvent::HandEnded { .. } => {
                    return None;
                }
                TableEvent::CardsPlayed { member, .. } => Wire::CardsPlayed(PlayedCards {
                    member_id: member.0.to_string(),
                    cards: faces(sequenced)?,
                }),
                TableEvent::CardsRevealed { member, .. } => Wire::CardsRevealed(CardsRevealed {
                    member_id: member.0.to_string(),
                    cards: faces(sequenced)?,
                }),
                TableEvent::BoardRevealed { .. } => Wire::BoardRevealed(CardList {
                    cards: faces(sequenced)?,
                }),
            };
            Some(EventView {
                cursor: sequenced.cursor,
                state_version: sequenced.version,
                hand_id: Some(hand_id.to_owned()),
                event: Some(event),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_auth::PrincipalKind;
    use dekki_ledger::AdjustKind;
    use dekki_proto::v1::{
        ChipEntryKind, CreateSessionRequest, Game as ProtoGame, GameRules, ReadEventsRequest,
    };
    use dekki_store::{MemoryStore, execute};
    use dekki_table::command::{Context, PayloadDigest, ReceiptKey, Request, RequestId};
    use event_view::Event as WireEvent;

    use crate::accounts::{AccountMembership, account_key};
    use crate::machine::{TableCommand, TableMachine};
    use dekki_table::lifecycle::Phase;

    fn principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        }
    }

    fn holdem_rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    fn service()
    -> Service<MemoryStore<SessionState, TableEvent, Principal>, dekki_auth::TestVerifier> {
        Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
    }

    fn ctx() -> Context {
        Context {
            now_ms: 1_000,
            seed: [7; 32],
        }
    }

    /// Run one machine command against the store, as `apply_command` does,
    /// returning the outcome for commands expected to be refused.
    fn execute_command_outcome(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        table: &TableId,
        who: &Principal,
        command: TableCommand,
        request_number: u128,
    ) -> dekki_store::Outcome<SessionState, TableEvent, Principal, crate::machine::TableError> {
        let head = service.store().head(table).expect("the table exists");
        let request = Request {
            key: ReceiptKey {
                principal: who.clone(),
                request_id: RequestId(request_number),
            },
            digest: PayloadDigest([request_number as u8; 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            command,
        };
        execute(
            service.store(),
            &TableMachine::default(),
            table,
            &request,
            &ctx(),
        )
        .expect("the store answers")
    }

    fn execute_command(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        table: &TableId,
        who: &Principal,
        command: TableCommand,
        request_number: u128,
    ) {
        let outcome = execute_command_outcome(service, table, who, command, request_number);
        assert!(
            matches!(outcome, dekki_store::Outcome::Committed(_)),
            "command commits: {outcome:?}"
        );
    }

    /// A session with owner + two guests, a game selected and a hand begun.
    /// Returns the session ID.
    fn session_with_hand(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
    ) -> String {
        let owner = principal("owner");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        execute_command(
            service,
            &table,
            &principal("guest-one"),
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        execute_command(
            service,
            &table,
            &principal("guest-two"),
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest Two".to_owned(),
            },
            2,
        );
        execute_command(
            service,
            &table,
            &owner,
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            3,
        );
        // Fund every seated member (#288): the hand deals the ledger's
        // stacks, so the members need chips before `BeginHand`.
        for (request_number, member) in [(4, MemberId(1)), (5, MemberId(2)), (6, MemberId(3))] {
            execute_command(
                service,
                &table,
                &owner,
                TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
                request_number,
            );
        }
        // #218 seats the owner in seat one when the game is selected; the
        // two guests join on the rail, so seat them before the hand starts
        // (#86 follow-up): BeginHand refuses with NotEnoughSeated below two
        // seated, and RailWaiting while anyone present is unseated.
        execute_command(
            service,
            &table,
            &owner,
            TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
            7,
        );
        execute_command(
            service,
            &table,
            &owner,
            TableCommand::SetSeat {
                member: MemberId(3),
                seat: Some(3),
            },
            8,
        );
        execute_command(
            service,
            &table,
            &owner,
            TableCommand::BeginHand {
                hand_id: "hand-6".to_owned(),
            },
            9,
        );
        session_id
    }

    /// Append raw events to the log. Multi-hand logs are seeded directly
    /// rather than played, as a deliberate test shortcut.
    fn append_events(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        table: &TableId,
        events: Vec<TableEvent>,
    ) {
        use dekki_table::command::{Commit, Receipt};

        let head = service.store().head(table).expect("the table exists");
        let mut cursor = head.next_cursor;
        // One seed commit: every seeded event shares its committed version.
        let version = head.version + 1;
        let sequenced: Vec<Sequenced<TableEvent>> = events
            .into_iter()
            .map(|event| {
                let sequenced = Sequenced {
                    cursor,
                    version,
                    event,
                };
                cursor += 1;
                sequenced
            })
            .collect();
        let receipt = Receipt {
            key: ReceiptKey {
                principal: principal("seeder"),
                request_id: RequestId(999),
            },
            digest: PayloadDigest([9; 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            committed_version: head.version + 1,
            first_cursor: head.next_cursor,
            end_cursor: cursor,
            committed_at_ms: 1_000,
        };
        let next = Head {
            state: head.state.clone(),
            version: head.version + 1,
            next_cursor: cursor,
            authority_epoch: head.authority_epoch,
        };
        service
            .store()
            .commit(
                table,
                head.version,
                &Commit {
                    head: next,
                    events: sequenced,
                    receipt,
                },
            )
            .expect("the seed commit lands");
    }

    fn hand_id_of(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        session_id: &str,
    ) -> String {
        service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.to_owned(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds")
            .hands
            .first()
            .expect("one hand")
            .hand_id
            .clone()
    }

    #[test]
    fn list_hands_returns_the_started_hand() {
        let service = service();
        let session_id = session_with_hand(&service);
        let listed = service
            .list_hands(
                &principal("guest-one"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(listed.hands.len(), 1);
        let hand = &listed.hands[0];
        assert_eq!(hand.hand_number, 1);
        assert_eq!(hand.rules, Some(holdem_rules()));
        assert!(!hand.game_run_id.is_empty());
        assert_eq!(
            hand.outcome,
            dekki_proto::v1::HandOutcome::Unspecified as i32
        );
        assert!(hand.awards.is_empty());
        assert_eq!(hand.completed_at_unix_ms, 0);
        assert_eq!(listed.next_page_token, "");
    }

    #[test]
    fn settled_hand_reports_played_outcome_and_aggregated_awards() {
        // Settlement award rows (#288) in the log make the summary
        // played, with awards aggregated per member in member order,
        // in both ListHands and GetHand.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let award = |seq: u64, member: MemberId, amount: i64| TableEvent::ChipAdjusted {
            entry: dekki_ledger::Entry {
                seq,
                session: session_id.clone(),
                member,
                actor: None,
                hand: Some(1),
                reason: dekki_ledger::Reason::Award,
                amount,
                balance: 0,
            },
        };
        append_events(
            &service,
            &table,
            vec![
                award(100, MemberId(3), 50),
                award(101, MemberId(2), 100),
                award(102, MemberId(2), 25),
            ],
        );
        let listed = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        let hand = &listed.hands[0];
        assert_eq!(hand.outcome, dekki_proto::v1::HandOutcome::Played as i32);
        assert_eq!(
            hand.awards,
            vec![
                MemberAmount {
                    member_id: "2".to_owned(),
                    amount: 125,
                },
                MemberAmount {
                    member_id: "3".to_owned(),
                    amount: 50,
                },
            ]
        );
        // The log carries no scores or wall-clock completion time.
        assert!(hand.scores.is_empty());
        assert_eq!(hand.completed_at_unix_ms, 0);
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id: hand.hand_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert_eq!(fetched.hand.clone().expect("summary"), *hand);
        // The replay ends with the completion event: same summary as
        // the response, at the last award row's cursor (the log's
        // last event here), after every projected event.
        let completed = fetched.events.last().expect("replay events");
        assert!(
            fetched
                .events
                .windows(2)
                .all(|pair| pair[0].cursor < pair[1].cursor),
            "replay cursors strictly increase"
        );
        match &completed.event {
            Some(WireEvent::HandCompleted(done)) => {
                assert_eq!(done.summary.as_ref(), fetched.hand.as_ref());
            }
            other => panic!("last replay event is the completion, got {other:?}"),
        }
        assert_eq!(completed.hand_id.as_deref(), Some(hand.hand_id.as_str()));
    }

    #[test]
    fn settled_hand_replay_ends_at_completion_despite_later_table_events() {
        // The hand window runs to the next hand start or selection, so
        // table events committed after settlement (a member joining
        // between hands) fall inside it. They belong to the table
        // after the hand: the replay still ends with HandCompleted
        // and carries nothing past the terminal settlement row.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        append_events(
            &service,
            &table,
            vec![
                TableEvent::ChipAdjusted {
                    entry: dekki_ledger::Entry {
                        seq: 100,
                        session: session_id.clone(),
                        member: MemberId(2),
                        actor: None,
                        hand: Some(1),
                        reason: dekki_ledger::Reason::Award,
                        amount: 50,
                        balance: 0,
                    },
                },
                TableEvent::SessionChanged,
            ],
        );
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert!(
            fetched
                .events
                .iter()
                .all(|view| !matches!(view.event, Some(WireEvent::SessionChanged(_)))),
            "no post-settlement table event in the replay"
        );
        let last = fetched.events.last().expect("replay events");
        assert!(
            matches!(last.event, Some(WireEvent::HandCompleted(_))),
            "the completion is the last replay event, got {:?}",
            last.event
        );
    }

    #[test]
    fn in_progress_hand_replay_has_no_completion_event() {
        let service = service();
        let session_id = session_with_hand(&service);
        let hand_id = hand_id_of(&service, &session_id);
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert!(
            fetched
                .events
                .iter()
                .all(|view| !matches!(view.event, Some(WireEvent::HandCompleted(_)))),
            "no settlement rows, no completion event"
        );
    }

    #[test]
    fn aborted_hand_reports_void_outcome() {
        // Ending an unfinished hand refunds the blinds in full and pays
        // no awards: the summary is void, not in progress.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        execute_command(
            &service,
            &table,
            &principal("owner"),
            TableCommand::EndHand,
            10,
        );
        let listed = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(listed.hands.len(), 1);
        assert_eq!(
            listed.hands[0].outcome,
            dekki_proto::v1::HandOutcome::Void as i32
        );
        assert!(listed.hands[0].awards.is_empty());
        // The recorded completion (#86) carries the commit clock and
        // no scores for a void hand.
        assert_eq!(listed.hands[0].completed_at_unix_ms, 1_000);
        assert!(listed.hands[0].scores.is_empty());
        // A repeated EndHand between hands is refused (no hand in
        // progress) and records no second completion: exactly one
        // HandEnded lands in the log.
        let repeated = execute_command_outcome(
            &service,
            &table,
            &principal("owner"),
            TableCommand::EndHand,
            11,
        );
        assert!(
            matches!(repeated, dekki_store::Outcome::Refused(_)),
            "repeated EndHand is refused: {repeated:?}"
        );
        let recorded = service
            .read_all_events(&table)
            .expect("events read")
            .iter()
            .filter(|sequenced| matches!(sequenced.event, TableEvent::HandEnded { .. }))
            .count();
        assert_eq!(recorded, 1, "exactly one completion record");
        // The void hand's replay carries its completion too, with the
        // same summary, in cursor order.
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id: listed.hands[0].hand_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert!(
            fetched
                .events
                .windows(2)
                .all(|pair| pair[0].cursor < pair[1].cursor),
            "replay cursors strictly increase"
        );
        let completions: Vec<_> = fetched
            .events
            .iter()
            .filter_map(|view| match &view.event {
                Some(WireEvent::HandCompleted(done)) => Some(done),
                _ => None,
            })
            .collect();
        assert_eq!(completions.len(), 1, "exactly one completion event");
        assert_eq!(completions[0].summary.as_ref(), fetched.hand.as_ref());
    }

    #[test]
    fn recorded_completion_settles_a_score_only_hand() {
        // A score-only hand (Hearts/Euchre/Big Two) settles with no
        // chip awards: the recorded HandEnded (#86) alone makes the
        // summary played, with its scores and completion time, where
        // chip-row derivation reported it in progress forever.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        append_events(
            &service,
            &table,
            // Stamped as the machine stamps it: the client-supplied
            // BeginHand ID, not history's cursor-derived ID. History
            // attributes the record by log position.
            vec![TableEvent::HandEnded {
                hand_id: "hand-6".to_owned(),
                played: true,
                scores: vec![
                    dekki_proto::v1::GameScore {
                        member_ids: vec!["1".to_owned()],
                        points: 3,
                    },
                    dekki_proto::v1::GameScore {
                        member_ids: vec!["2".to_owned(), "3".to_owned()],
                        points: -1,
                    },
                ],
                completed_at_unix_ms: 42_000,
            }],
        );
        let listed = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        let hand = &listed.hands[0];
        assert_eq!(hand.outcome, dekki_proto::v1::HandOutcome::Played as i32);
        assert!(hand.awards.is_empty());
        assert_eq!(hand.scores.len(), 2);
        assert_eq!(hand.scores[0].points, 3);
        assert_eq!(hand.scores[1].member_ids, vec!["2", "3"]);
        assert_eq!(hand.completed_at_unix_ms, 42_000);
        // The replay ends with the completion at the record's cursor.
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert_eq!(fetched.hand.as_ref(), Some(hand));
        let completions: Vec<_> = fetched
            .events
            .iter()
            .filter_map(|view| match &view.event {
                Some(WireEvent::HandCompleted(done)) => Some(done),
                _ => None,
            })
            .collect();
        assert_eq!(completions.len(), 1, "exactly one completion event");
        assert_eq!(completions[0].summary.as_ref(), fetched.hand.as_ref());
    }

    #[test]
    fn played_hand_through_end_hand_reports_recorded_completion() {
        // End to end through the real commands (#86): fold the hand to
        // a winner, end it with EndHand, and read the history back.
        // The machine stamps HandEnded with the client BeginHand ID
        // ("hand-6"); history must still attribute the record to the
        // hand it ended, with outcome, scores and completion time.
        use crate::flow::TurnAction;
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let principals = ["owner", "guest-one", "guest-two"];
        let mut request_number = 10;
        loop {
            let head = service.store().head(&table).expect("the table exists");
            let flow = head.state.flow.as_ref().expect("a flow exists");
            if flow.run.is_complete() {
                break;
            }
            let seat = flow.run.acting_seat().expect("a member is to act");
            let member = flow.member_at(seat).expect("the acting member");
            execute_command(
                &service,
                &table,
                &principal(principals[usize::try_from(member.0 - 1).expect("member fits")]),
                TableCommand::Act {
                    hand_id: "hand-6".to_owned(),
                    action: TurnAction::Holdem(dekki_game_holdem::Action::Fold),
                },
                request_number,
            );
            request_number += 1;
            assert!(request_number < 20, "the hand completes by folding");
        }
        execute_command(
            &service,
            &table,
            &principal("owner"),
            TableCommand::EndHand,
            request_number,
        );
        let listed = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(listed.hands.len(), 1);
        let hand = &listed.hands[0];
        assert_eq!(hand.outcome, dekki_proto::v1::HandOutcome::Played as i32);
        assert_eq!(hand.completed_at_unix_ms, 1_000);
        assert_eq!(
            hand.scores.iter().map(|score| score.points).sum::<i64>(),
            1,
            "the winner's point is recorded"
        );
        assert!(!hand.awards.is_empty(), "the pot award is recorded");
        let fetched = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id: hand.hand_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("get succeeds");
        assert_eq!(fetched.hand.as_ref(), Some(hand));
        let completions: Vec<_> = fetched
            .events
            .iter()
            .filter_map(|view| match &view.event {
                Some(WireEvent::HandCompleted(done)) => Some(done),
                _ => None,
            })
            .collect();
        assert_eq!(completions.len(), 1, "exactly one completion event");
        assert_eq!(completions[0].summary.as_ref(), fetched.hand.as_ref());
    }

    #[test]
    fn partial_refund_without_awards_stays_in_progress() {
        // A mid-hand uncalled return refunds only the excess; the
        // matched pot stays in escrow, so the hand is not void.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let row = |seq: u64, reason: dekki_ledger::Reason, amount: i64| TableEvent::ChipAdjusted {
            entry: dekki_ledger::Entry {
                seq,
                session: session_id.clone(),
                member: MemberId(2),
                actor: Some(MemberId(2)),
                hand: Some(1),
                reason,
                amount,
                balance: 0,
            },
        };
        append_events(
            &service,
            &table,
            vec![
                row(
                    100,
                    dekki_ledger::Reason::Commit(dekki_ledger::RequestId(1)),
                    -40,
                ),
                row(101, dekki_ledger::Reason::Refund, 15),
            ],
        );
        let listed = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(
            listed.hands[0].outcome,
            dekki_proto::v1::HandOutcome::Unspecified as i32
        );
        assert!(listed.hands[0].awards.is_empty());
        // The mid-hand return keeps its uncalled-excess reason: only a
        // voided hand's terminal escrow refunds are relabeled.
        let rows = service
            .list_chip_entries(
                &principal("guest-one"),
                &ListChipEntriesRequest {
                    session_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        let refund = rows
            .entries
            .iter()
            .find(|entry| entry.delta == 15)
            .expect("the refund row");
        assert_eq!(refund.reason, "uncalled excess returned");
    }

    #[test]
    fn list_hands_pages_newest_first_with_bounds() {
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        // Two more hands, seeded directly as a test shortcut.
        let run_id = service
            .store()
            .head(&table)
            .expect("head")
            .state
            .game_run_id
            .clone()
            .expect("a run");
        append_events(
            &service,
            &table,
            vec![
                TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_id.clone(),
                    participants: Vec::new(),
                },
                TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_id,
                    participants: Vec::new(),
                },
            ],
        );
        // page_size 0 means the default 50: all three hands, no next token.
        let all = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(all.hands.len(), 3);
        assert_eq!(all.hands[0].hand_number, 3, "newest first");
        assert_eq!(all.hands[2].hand_number, 1);
        assert_eq!(all.next_page_token, "");
        // page_size above the maximum clamps to 100: still one page.
        let clamped = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 500,
                },
            )
            .expect("list succeeds");
        assert_eq!(clamped.hands.len(), 3);
        // Two per page: first page holds hands 3 and 2 with a next token.
        let first = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 2,
                },
            )
            .expect("list succeeds");
        assert_eq!(first.hands.len(), 2);
        assert_eq!(first.hands[0].hand_number, 3);
        assert!(!first.next_page_token.is_empty());
        let second = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: first.next_page_token.clone(),
                    page_size: 2,
                },
            )
            .expect("list succeeds");
        assert_eq!(second.hands.len(), 1);
        assert_eq!(second.hands[0].hand_number, 1);
        assert_eq!(second.next_page_token, "");
        // A malformed token is refused, never a silent restart.
        let bad = service.list_hands(
            &principal("owner"),
            &ListHandsRequest {
                session_id,
                page_token: "not-a-token".to_owned(),
                page_size: 2,
            },
        );
        assert!(matches!(bad, Err(ServiceError::InvalidArgument(_))));
    }

    #[test]
    fn get_hand_replays_events_without_card_faces() {
        let service = service();
        let session_id = session_with_hand(&service);
        let hand_id = hand_id_of(&service, &session_id);
        let replay = service
            .get_hand(
                &principal("guest-two"),
                &GetHandRequest {
                    session_id: session_id.clone(),
                    hand_id: hand_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("replay succeeds");
        let hand = replay.hand.expect("summary");
        assert_eq!(hand.hand_id, hand_id);
        assert_eq!(hand.hand_number, 1);
        // The replay holds the select and the hand start, and no event
        // carries card faces: folded and burn cards cannot appear.
        assert!(!replay.events.is_empty());
        for view in &replay.events {
            assert_eq!(view.hand_id.as_deref(), Some(hand_id.as_str()));
            match view.event.as_ref().expect("an event") {
                WireEvent::SessionChanged(_)
                | WireEvent::GameSelected(_)
                | WireEvent::HandStarted(_) => {}
                WireEvent::CardsDealt(_)
                | WireEvent::CardsPlayed(_)
                | WireEvent::Wager(_)
                | WireEvent::HandCompleted(_)
                | WireEvent::ChipEntry(_)
                | WireEvent::BoardRevealed(_)
                | WireEvent::RuleProgress(_)
                | WireEvent::CardsRevealed(_)
                | WireEvent::PrivateCardMove(_) => {
                    panic!("a card-bearing event reached the replay: {view:?}")
                }
            }
            if let WireEvent::HandStarted(started) = view.event.as_ref().expect("an event") {
                assert!(started.shuffle_commitment.is_empty());
            }
        }
        assert_eq!(replay.next_page_token, "");
    }

    #[test]
    fn get_hand_pages_events_by_cursor() {
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        // One more event inside the hand, seeded: a lifecycle change.
        append_events(&service, &table, vec![TableEvent::SessionChanged]);
        let first = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id: session_id.clone(),
                    hand_id: hand_id.clone(),
                    page_token: String::new(),
                    page_size: 1,
                },
            )
            .expect("replay succeeds");
        assert_eq!(first.events.len(), 1);
        assert!(!first.next_page_token.is_empty());
        let second = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id,
                    hand_id,
                    page_token: first.next_page_token.clone(),
                    page_size: 1,
                },
            )
            .expect("replay succeeds");
        assert_eq!(second.events.len(), 1);
        assert_eq!(second.next_page_token, "");
        assert_ne!(first.events[0].cursor, second.events[0].cursor);
    }

    #[test]
    fn game_selection_ends_the_previous_hands_history_window() {
        // A selection is only possible between hands, so the next run's
        // GameSelected — and everything after it, up to the next hand
        // start — is not part of the previous hand: the replay stops
        // before it, and a hand-stamped chip row after it is attributed
        // to no hand.
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        let selection_cursor = service.store().head(&table).expect("head").next_cursor + 1;
        append_events(
            &service,
            &table,
            vec![
                // A hand-stamped row inside the hand keeps its link.
                TableEvent::ChipAdjusted {
                    entry: dekki_ledger::Entry {
                        seq: 998,
                        session: session_id.clone(),
                        member: MemberId(1),
                        actor: Some(MemberId(1)),
                        hand: Some(1),
                        reason: dekki_ledger::Reason::Commit(dekki_ledger::RequestId(1)),
                        amount: -40,
                        balance: 60,
                    },
                },
                TableEvent::GameSelected {
                    rules: holdem_rules(),
                    game_run_id: "run-b".to_owned(),
                },
                TableEvent::SessionChanged,
                TableEvent::ChipAdjusted {
                    entry: dekki_ledger::Entry {
                        seq: 999,
                        session: session_id.clone(),
                        member: MemberId(1),
                        actor: None,
                        hand: Some(1),
                        reason: dekki_ledger::Reason::Award,
                        amount: 25,
                        balance: 125,
                    },
                },
                TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: "run-b".to_owned(),
                    participants: Vec::new(),
                },
            ],
        );
        let replay = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id: session_id.clone(),
                    hand_id: hand_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("replay succeeds");
        assert!(!replay.events.is_empty());
        for view in &replay.events {
            assert!(
                view.cursor < selection_cursor,
                "the replay stops before the selection: {view:?}"
            );
            assert!(
                !matches!(view.event, Some(WireEvent::GameSelected(_))),
                "a selection is never a hand event: {view:?}"
            );
        }
        // The seeded award after the selection settles nothing: the
        // first hand stays in progress.
        assert_eq!(
            replay.hand.expect("summary").outcome,
            HandOutcome::Unspecified as i32
        );
        // The owner's newest chip row is the seeded award, linked to no
        // hand; the hand's own blind commit still links to the hand.
        let rows = service
            .list_chip_entries(
                &principal("owner"),
                &ListChipEntriesRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(rows.entries[0].delta, 25);
        assert_eq!(rows.entries[0].hand_id, None);
        assert!(
            rows.entries[1..]
                .iter()
                .any(|row| row.hand_id.as_deref() == Some(hand_id.as_str())),
            "the hand's own rows keep their link: {:?}",
            rows.entries
        );
        // The next run's hand is listed first, numbered within its run.
        let hands = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(hands.hands.len(), 2);
        assert_eq!(hands.hands[0].game_run_id, "run-b");
        assert_eq!(hands.hands[0].hand_number, 1);
        assert_eq!(hands.hands[1].hand_id, hand_id);
    }

    #[test]
    fn get_hand_replays_public_cards_through_visibility() {
        use dekki_rules_core::{Rank, Suit};

        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        let played = vec![
            Card::new(Rank::Ace, Suit::Spades),
            Card::new(Rank::King, Suit::Spades),
        ];
        // Board order is deal order, not canonical card order.
        let board = vec![
            Card::new(Rank::Queen, Suit::Hearts),
            Card::new(Rank::Jack, Suit::Hearts),
            Card::new(Rank::Ten, Suit::Hearts),
        ];
        let revealed = vec![
            Card::new(Rank::Two, Suit::Clubs),
            Card::new(Rank::Three, Suit::Clubs),
        ];
        let stray = Card::new(Rank::Nine, Suit::Diamonds);
        append_events(
            &service,
            &table,
            vec![
                TableEvent::CardsPlayed {
                    hand_id: hand_id.clone(),
                    member: MemberId(2),
                    cards: played.clone(),
                },
                TableEvent::BoardRevealed {
                    hand_id: hand_id.clone(),
                    cards: board.clone(),
                },
                TableEvent::CardsRevealed {
                    hand_id: hand_id.clone(),
                    member: MemberId(3),
                    cards: revealed.clone(),
                },
                // Deny by default: a face already public in this hand, an
                // event naming another hand, and an empty event all
                // contribute no faces to the replay.
                TableEvent::BoardRevealed {
                    hand_id: hand_id.clone(),
                    cards: vec![played[0]],
                },
                TableEvent::CardsPlayed {
                    hand_id: "hand-999".to_owned(),
                    member: MemberId(2),
                    cards: vec![stray],
                },
                TableEvent::BoardRevealed {
                    hand_id: hand_id.clone(),
                    cards: Vec::new(),
                },
            ],
        );
        let card_events = |who: &str| -> Vec<WireEvent> {
            service
                .get_hand(
                    &principal(who),
                    &GetHandRequest {
                        session_id: session_id.clone(),
                        hand_id: hand_id.clone(),
                        page_token: String::new(),
                        page_size: 0,
                    },
                )
                .expect("replay succeeds")
                .events
                .into_iter()
                .filter_map(|view| match view.event.expect("an event") {
                    event @ (WireEvent::CardsPlayed(_)
                    | WireEvent::BoardRevealed(_)
                    | WireEvent::CardsRevealed(_)) => Some(event),
                    _ => None,
                })
                .collect()
        };
        let faces = |cards: &[Card]| cards.iter().copied().map(card_to_proto).collect::<Vec<_>>();
        // Exactly the public faces, in stored order, through the #55
        // projection. The stray face never appears.
        let expected = vec![
            WireEvent::CardsPlayed(PlayedCards {
                member_id: "2".to_owned(),
                cards: faces(&played),
            }),
            WireEvent::BoardRevealed(CardList {
                cards: faces(&board),
            }),
            WireEvent::CardsRevealed(CardsRevealed {
                member_id: "3".to_owned(),
                cards: faces(&revealed),
            }),
        ];
        assert_eq!(card_events("owner"), expected);
        // The log holds no participant-private faces, so every member's
        // replay carries the same public faces.
        assert_eq!(card_events("guest-one"), expected);
        // A malformed page token is refused, never a silent restart.
        let bad = service.get_hand(
            &principal("owner"),
            &GetHandRequest {
                session_id,
                hand_id,
                page_token: "bogus".to_owned(),
                page_size: 0,
            },
        );
        assert!(matches!(bad, Err(ServiceError::InvalidArgument(_))));
    }

    #[test]
    fn visibility_projection_never_shows_folded_or_burn_cards() {
        use dekki_rules_core::{Rank, Suit, visibility::project};

        // One card each in the burn, the discard (folded/mucked), seat
        // one's hand and on the board.
        let order = vec![
            Card::new(Rank::Ace, Suit::Spades),
            Card::new(Rank::King, Suit::Spades),
            Card::new(Rank::Queen, Suit::Spades),
            Card::new(Rank::Jack, Suit::Spades),
        ];
        let (mut cards, _record) =
            HandCards::from_order(order.clone(), Salt([0; 32])).expect("valid order");
        cards.draw(Zone::Burn).expect("burn");
        cards.draw(Zone::Discard).expect("folded");
        cards.draw(Zone::Hand(Seat(1))).expect("dealt");
        cards.draw(Zone::Board).expect("board");
        let shown = |viewer: Viewer| {
            project(&PublicReplay, &(), &cards, viewer)
                .visible_cards()
                .collect::<BTreeSet<_>>()
        };
        // The rail and another seat see only the board: folded and burn
        // cards never appear, even after the hand.
        assert_eq!(shown(Viewer::Rail), BTreeSet::from([order[3]]));
        assert_eq!(shown(Viewer::Seat(Seat(2))), BTreeSet::from([order[3]]));
        // The owner seat sees its own hand plus the board, never the
        // burn or the folded card.
        assert_eq!(
            shown(Viewer::Seat(Seat(1))),
            BTreeSet::from([order[2], order[3]])
        );
    }

    #[test]
    fn read_events_and_get_hand_agree_on_state_version() {
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let hand_id = hand_id_of(&service, &session_id);
        // One more commit after the hand starts, so the head version is
        // strictly above every version the hand itself committed at: the
        // #387 symptom was every cursor reporting the head version.
        append_events(&service, &table, vec![TableEvent::SessionChanged]);
        let head_version = service.store().head(&table).expect("head").version;
        let live = service
            .read_events(
                &principal("owner"),
                &ReadEventsRequest {
                    session_id: session_id.clone(),
                    after_cursor: 0,
                    limit: 0,
                },
            )
            .expect("live read succeeds");
        let replay = service
            .get_hand(
                &principal("owner"),
                &GetHandRequest {
                    session_id: session_id.clone(),
                    hand_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("replay succeeds");
        assert!(!replay.events.is_empty());
        let live_by_cursor: std::collections::HashMap<u64, u64> = live
            .events
            .iter()
            .map(|view| (view.cursor, view.state_version))
            .collect();
        let mut previous = 0;
        for view in &replay.events {
            let live_version = live_by_cursor
                .get(&view.cursor)
                .expect("a replayed event is in the live log");
            assert_eq!(
                view.state_version, *live_version,
                "cursor {} reports the same version live and replayed",
                view.cursor
            );
            assert!(
                view.state_version >= previous,
                "versions are non-decreasing in cursor order"
            );
            previous = view.state_version;
        }
        assert!(
            replay.events.first().expect("events").state_version < head_version,
            "the earliest replayed event predates the head version"
        );
        assert_eq!(
            replay.events.last().expect("events").state_version,
            head_version,
            "the latest event carries the head version"
        );
    }

    #[test]
    fn non_participant_cannot_fetch_history() {
        let service = service();
        let session_id = session_with_hand(&service);
        let hand_id = hand_id_of(&service, &session_id);
        let stranger = principal("stranger");
        let hands = service.list_hands(
            &stranger,
            &ListHandsRequest {
                session_id: session_id.clone(),
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(
            hands,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
        let replay = service.get_hand(
            &stranger,
            &GetHandRequest {
                session_id: session_id.clone(),
                hand_id,
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(
            replay,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
        let chips = service.list_chip_entries(
            &stranger,
            &ListChipEntriesRequest {
                session_id,
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(
            chips,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
    }

    #[test]
    fn retired_member_keeps_history_access_but_not_live_access() {
        let service = service();
        let owner = principal("owner");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        // Guest one joins, then leaves while idle: retired at once.
        execute_command(
            &service,
            &table,
            &principal("guest-one"),
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        execute_command(
            &service,
            &table,
            &principal("guest-one"),
            TableCommand::Leave,
            2,
        );
        // Guest two joins so a hand can start.
        execute_command(
            &service,
            &table,
            &principal("guest-two"),
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest Two".to_owned(),
            },
            3,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            4,
        );
        // Seat guest two (MemberId(3); guest one retired as MemberId(2)):
        // #218 seats only the owner at game selection, and BeginHand
        // refuses while a present member is on the rail.
        // Fund both seated members first (#288): the hand deals the
        // ledger's stacks.
        for (request_number, member) in [(5, MemberId(1)), (6, MemberId(3))] {
            execute_command(
                &service,
                &table,
                &owner,
                TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
                request_number,
            );
        }
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::SetSeat {
                member: MemberId(3),
                seat: Some(2),
            },
            7,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::BeginHand {
                hand_id: "hand-6".to_owned(),
            },
            8,
        );
        // The hand started after guest one retired and its recorded
        // participants are the owner and guest two, so it is outside
        // the retired member's participation scope (#86): the list is
        // empty and the replay reads as unknown, without confirming
        // the hand exists.
        let hands = service
            .list_hands(
                &principal("guest-one"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("a retired member keeps history access");
        assert!(
            hands.hands.is_empty(),
            "hands they did not play are scoped out"
        );
        let hand_id = hand_id_of(&service, &session_id);
        let replay = service.get_hand(
            &principal("guest-one"),
            &GetHandRequest {
                session_id: session_id.clone(),
                hand_id,
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(replay, Err(ServiceError::NotFound)));
        // ...but not the live view.
        let live = service.get_session(
            &principal("guest-one"),
            &dekki_proto::v1::GetSessionRequest {
                session_id: session_id.clone(),
            },
        );
        assert!(matches!(
            live,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
    }

    #[test]
    fn retired_member_reads_only_hands_they_played_and_legacy_hands() {
        let service = service();
        let session_id = session_with_hand(&service);
        let table = TableId(session_id.clone());
        let played = hand_id_of(&service, &session_id);
        // End the hand guest one played in (participants recorded as
        // members 1, 2 and 3 at BeginHand), then guest one leaves
        // while idle and retires.
        execute_command(
            &service,
            &table,
            &principal("owner"),
            TableCommand::EndHand,
            10,
        );
        execute_command(
            &service,
            &table,
            &principal("guest-one"),
            TableCommand::Leave,
            11,
        );
        // Two later hands land in the log: one with recorded
        // participants guest one is not among, and a legacy hand whose
        // row predates participant recording.
        let run_id = service
            .store()
            .head(&table)
            .expect("head")
            .state
            .game_run_id
            .clone()
            .expect("a run");
        append_events(
            &service,
            &table,
            vec![
                TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_id.clone(),
                    participants: vec![MemberId(1), MemberId(3)],
                },
                TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_id,
                    participants: Vec::new(),
                },
            ],
        );
        let owner_hands = service
            .list_hands(
                &principal("owner"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("the owner lists every hand");
        assert_eq!(owner_hands.hands.len(), 3);
        // Newest first: legacy, scoped-out, played.
        let legacy = owner_hands.hands[0].hand_id.clone();
        let scoped_out = owner_hands.hands[1].hand_id.clone();
        let retired_hands = service
            .list_hands(
                &principal("guest-one"),
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("a retired member keeps history access");
        assert_eq!(
            retired_hands
                .hands
                .iter()
                .map(|hand| hand.hand_id.clone())
                .collect::<Vec<_>>(),
            vec![legacy.clone(), played.clone()],
            "the played hand and the unscoped legacy hand, not the scoped-out hand"
        );
        for hand_id in [played, legacy] {
            service
                .get_hand(
                    &principal("guest-one"),
                    &GetHandRequest {
                        session_id: session_id.clone(),
                        hand_id,
                        page_token: String::new(),
                        page_size: 0,
                    },
                )
                .expect("a retired member replays hands in scope");
        }
        let replay = service.get_hand(
            &principal("guest-one"),
            &GetHandRequest {
                session_id: session_id.clone(),
                hand_id: scoped_out,
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(replay, Err(ServiceError::NotFound)));
    }

    #[test]
    fn list_chip_entries_returns_the_viewers_own_rows() {
        let service = service();
        let owner = principal("owner");
        let guest = principal("guest-one");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        execute_command(
            &service,
            &table,
            &guest,
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 500,
                note: "starting stack".to_owned(),
            },
            2,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::AdjustStack {
                member: MemberId(1),
                kind: AdjustKind::Grant,
                amount: 1_000,
                note: "owner stack".to_owned(),
            },
            3,
        );
        // Setting the default stack moves no chips: it adds no row.
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::SetDefaultStack { amount: 1_000 },
            4,
        );
        let guest_rows = service
            .list_chip_entries(
                &guest,
                &ListChipEntriesRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(guest_rows.entries.len(), 1);
        let row = &guest_rows.entries[0];
        assert_eq!(row.session_id, session_id);
        assert_eq!(row.member_id, "2");
        assert_eq!(row.delta, 500);
        assert_eq!(row.balance_after, 500);
        assert_eq!(row.reason, "starting stack");
        assert_eq!(row.kind, ChipEntryKind::HostAdjustment as i32);
        assert_eq!(row.actor_member_id.as_deref(), Some("1"));
        assert_eq!(guest_rows.next_page_token, "");
        // The owner sees only their own row, not the guest's.
        let owner_rows = service
            .list_chip_entries(
                &owner,
                &ListChipEntriesRequest {
                    session_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(owner_rows.entries.len(), 1);
        assert_eq!(owner_rows.entries[0].member_id, "1");
        assert_eq!(owner_rows.entries[0].delta, 1_000);
    }

    #[test]
    fn list_chip_entries_includes_rows_under_a_link_retired_id() {
        // #66/#86: an account link that keeps the guest membership
        // retires the account ID with its ledger intact, bound to the
        // same principal. The viewer's own rows are both IDs' rows;
        // filtering to the single resolved (kept) ID would strand the
        // retired ID's ledger.
        use dekki_table::account::KeepMembership;

        let service = service();
        let owner = principal("owner");
        let guest = principal("guest-one");
        let account = principal("account-one");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        // Guest joins as MemberId(2), the account as MemberId(3).
        execute_command(
            &service,
            &table,
            &guest,
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        execute_command(
            &service,
            &table,
            &account,
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Account One".to_owned(),
            },
            2,
        );
        for (request_number, member, amount) in [
            (3, MemberId(3), 300),
            (4, MemberId(2), 500),
            (5, MemberId(1), 1_000),
        ] {
            execute_command(
                &service,
                &table,
                &owner,
                TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount,
                    note: "test funding".to_owned(),
                },
                request_number,
            );
        }
        // Keep the guest membership: MemberId(2) is rebound to the
        // account principal and MemberId(3) retires under it.
        execute_command(
            &service,
            &table,
            &guest,
            TableCommand::LinkAccount {
                account: account.clone(),
                resolution: Some((MemberId(2), MemberId(3), KeepMembership::Guest)),
            },
            6,
        );
        let rows = service
            .list_chip_entries(
                &account,
                &ListChipEntriesRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        // Newest first: the kept ID's row, then the retired ID's row.
        // The owner's row is not the viewer's and stays out.
        assert_eq!(
            rows.entries
                .iter()
                .map(|entry| (entry.member_id.clone(), entry.delta))
                .collect::<Vec<_>>(),
            vec![("2".to_owned(), 500), ("3".to_owned(), 300)]
        );
        assert_eq!(rows.next_page_token, "");
    }

    #[test]
    fn list_chip_entries_carries_the_hand_for_settlement_rows() {
        // #288: a hand's settlement rows (the blinds committed, the
        // abort's refunds) carry the hand they belong to; a host grant
        // between hands carries none.
        let service = service();
        let owner = principal("owner");
        let guest = principal("guest-one");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        execute_command(
            &service,
            &table,
            &guest,
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        for (request_number, member) in [(2, MemberId(1)), (3, MemberId(2))] {
            execute_command(
                &service,
                &table,
                &owner,
                TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
                request_number,
            );
        }
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            4,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
            5,
        );
        execute_command(
            &service,
            &table,
            &owner,
            TableCommand::BeginHand {
                hand_id: "hand-6".to_owned(),
            },
            6,
        );
        // End the unfinished hand: the blinds are refunded.
        execute_command(&service, &table, &owner, TableCommand::EndHand, 7);
        // The hand's id, as `list_hands` derives it.
        let hands = service
            .list_hands(
                &owner,
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(hands.hands.len(), 1);
        let hand_id = hands.hands[0].hand_id.clone();
        // The owner's rows, newest first: refund, commit, grant.
        let rows = service
            .list_chip_entries(
                &owner,
                &ListChipEntriesRequest {
                    session_id,
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .expect("list succeeds");
        assert_eq!(rows.entries.len(), 3);
        let (refund, commit, grant) = (&rows.entries[0], &rows.entries[1], &rows.entries[2]);
        assert_eq!(refund.hand_id.as_deref(), Some(hand_id.as_str()));
        assert_eq!(refund.kind, ChipEntryKind::Refund as i32);
        assert_eq!(
            refund.reason, "hand voided; escrow returned",
            "an aborted hand's escrow refund is not an uncalled excess return"
        );
        assert_eq!(commit.hand_id.as_deref(), Some(hand_id.as_str()));
        assert_eq!(commit.kind, ChipEntryKind::Contribution as i32);
        assert_eq!(
            refund.delta, -commit.delta,
            "the abort refunds the blind in full"
        );
        assert_eq!(grant.hand_id, None, "a host grant carries no hand");
        assert_eq!(grant.delta, 100);
        assert_eq!(grant.kind, ChipEntryKind::HostAdjustment as i32);
    }

    #[test]
    fn list_chip_entries_pages_newest_first_across_pages() {
        let service = service();
        let owner = principal("owner");
        let guest = principal("guest-one");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        execute_command(
            &service,
            &table,
            &guest,
            TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest One".to_owned(),
            },
            1,
        );
        // Three grants to the same viewer: balances 100, 300, 600.
        for (request_number, amount) in [(2, 100), (3, 200), (4, 300)] {
            execute_command(
                &service,
                &table,
                &owner,
                TableCommand::AdjustStack {
                    member: MemberId(2),
                    kind: AdjustKind::Grant,
                    amount,
                    note: format!("grant {amount}"),
                },
                request_number,
            );
        }
        // Two per page: the first page holds the two newest rows.
        let first = service
            .list_chip_entries(
                &guest,
                &ListChipEntriesRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 2,
                },
            )
            .expect("list succeeds");
        assert_eq!(first.entries.len(), 2);
        assert_eq!(first.entries[0].delta, 300, "newest first");
        assert_eq!(first.entries[0].balance_after, 600);
        assert_eq!(first.entries[1].delta, 200);
        assert_eq!(first.entries[1].balance_after, 300);
        assert!(!first.next_page_token.is_empty());
        // The second page holds only the oldest row: no duplicates, and
        // the walk reaches the oldest row instead of re-returning the
        // first page.
        let second = service
            .list_chip_entries(
                &guest,
                &ListChipEntriesRequest {
                    session_id,
                    page_token: first.next_page_token.clone(),
                    page_size: 2,
                },
            )
            .expect("list succeeds");
        assert_eq!(second.entries.len(), 1);
        assert_eq!(second.entries[0].delta, 100);
        assert_eq!(second.entries[0].balance_after, 100);
        assert_eq!(second.next_page_token, "");
    }

    #[test]
    fn get_hand_for_an_unknown_hand_is_not_found() {
        let service = service();
        let session_id = session_with_hand(&service);
        let missing = service.get_hand(
            &principal("owner"),
            &GetHandRequest {
                session_id,
                hand_id: "hand-999".to_owned(),
                page_token: String::new(),
                page_size: 0,
            },
        );
        assert!(matches!(missing, Err(ServiceError::NotFound)));
    }

    fn create(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        who: &Principal,
        title: &str,
        request: u8,
    ) -> String {
        service
            .create_session(
                who,
                &CreateSessionRequest {
                    request_id: format!("123e4567-e89b-12d3-a456-4266141740{request:02x}"),
                    title: title.to_owned(),
                    display_name: "Me".to_owned(),
                },
            )
            .expect("create succeeds")
            .session
            .expect("view")
            .session_id
    }

    fn list(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        who: &Principal,
        page_token: &str,
        page_size: u32,
    ) -> Result<ListMySessionsResponse, ServiceError> {
        service.list_my_sessions(
            who,
            &ListMySessionsRequest {
                page_token: page_token.to_owned(),
                page_size,
            },
        )
    }

    #[test]
    fn list_my_sessions_lists_only_the_callers_tables() {
        let service = service();
        let owner = principal("owner");
        let first = create(&service, &owner, "Friday", 1);
        let second = create(&service, &owner, "Saturday", 2);
        create(&service, &principal("someone-else"), "Theirs", 3);

        let listed = list(&service, &owner, "", 0).expect("list succeeds");
        let mut ids: Vec<_> = listed
            .sessions
            .iter()
            .map(|s| s.session_id.clone())
            .collect();
        ids.sort();
        let mut expected = vec![first.clone(), second];
        expected.sort();
        assert_eq!(ids, expected);
        assert!(listed.next_page_token.is_empty(), "one page holds both");
        let friday = listed
            .sessions
            .iter()
            .find(|s| s.session_id == first)
            .expect("listed");
        assert_eq!(friday.title, "Friday");
        assert!(
            friday.updated_at_unix_ms > 0,
            "create stamps the activity time (#359)"
        );
        assert_eq!(friday.phase, wire_phase(Phase::Idle) as i32);

        let nobody = list(&service, &principal("nobody"), "", 0).expect("list succeeds");
        assert!(nobody.sessions.is_empty() && nobody.next_page_token.is_empty());
    }

    #[test]
    fn list_my_sessions_skips_stale_index_entries() {
        let service = service();
        let owner = principal("owner");
        let stranger = principal("stranger");
        let table = create(&service, &owner, "Friday", 1);
        // Entries the head does not back: a table the stranger never
        // joined, and a table that does not exist.
        for id in [table.as_str(), "no-such-table"] {
            service
                .store()
                .put_entry(
                    ACCOUNTS_INDEX,
                    &account_key(&stranger, &TableId(id.to_owned())),
                    AccountMembership::Member.as_bytes(),
                )
                .expect("put succeeds");
        }
        let listed = list(&service, &stranger, "", 0).expect("list succeeds");
        assert!(listed.sessions.is_empty(), "{listed:?}");
        assert!(listed.next_page_token.is_empty());
    }

    #[test]
    fn list_my_sessions_keeps_retired_members_tables() {
        let service = service();
        let session = session_with_hand(&service);
        let guest = principal("guest-one");
        // The helper joins through the machine alone, so record the
        // guest's entry as the service's join path would, then retire them.
        service
            .store()
            .put_entry(
                ACCOUNTS_INDEX,
                &account_key(&guest, &TableId(session.clone())),
                AccountMembership::Retired.as_bytes(),
            )
            .expect("put succeeds");
        let listed = list(&service, &guest, "", 0).expect("list succeeds");
        assert_eq!(
            listed
                .sessions
                .iter()
                .map(|s| s.session_id.as_str())
                .collect::<Vec<_>>(),
            [session.as_str()],
            "a member the head knows keeps the table, history-only"
        );
    }

    #[test]
    fn list_my_sessions_hides_tables_with_a_blocked_member() {
        use crate::safety::blocks::set_blocked;

        let service = service();
        let owner = principal("owner");
        let guest = principal("guest-one");
        let session = session_with_hand(&service);
        // The helper joins through the machine alone, so record the
        // guest's entry as the service's join path would.
        service
            .store()
            .put_entry(
                ACCOUNTS_INDEX,
                &account_key(&guest, &TableId(session.clone())),
                AccountMembership::Member.as_bytes(),
            )
            .expect("put succeeds");
        assert_eq!(
            list(&service, &owner, "", 0).expect("list").sessions.len(),
            1
        );

        // The owner blocks the guest (#71): the table leaves the
        // owner's Recent tables, but stays in the guest's — being
        // blocked is never revealed.
        set_blocked(service.store(), &owner, &guest, true, 1_000).expect("block records");
        assert!(
            list(&service, &owner, "", 0)
                .expect("list")
                .sessions
                .is_empty(),
            "a table with a blocked active member is hidden"
        );
        assert_eq!(
            list(&service, &guest, "", 0).expect("list").sessions.len(),
            1,
            "the blocked member's list is unchanged"
        );

        // Unblocking brings the table back.
        set_blocked(service.store(), &owner, &guest, false, 2_000).expect("unblock records");
        assert_eq!(
            list(&service, &owner, "", 0).expect("list").sessions.len(),
            1
        );
    }

    #[test]
    fn list_my_sessions_pages_without_repeats_or_gaps() {
        let service = service();
        let owner = principal("owner");
        let mut created: Vec<String> = (0..5)
            .map(|n| create(&service, &owner, &format!("Table {n}"), n))
            .collect();
        created.sort();

        let mut seen = Vec::new();
        let mut token = String::new();
        let mut pages = 0;
        loop {
            let page = list(&service, &owner, &token, 2).expect("list succeeds");
            assert!(page.sessions.len() <= 2, "bounded: {page:?}");
            seen.extend(page.sessions.into_iter().map(|s| s.session_id));
            pages += 1;
            if page.next_page_token.is_empty() {
                break;
            }
            token = page.next_page_token;
        }
        assert_eq!(seen, created, "key order, each table once");
        assert_eq!(pages, 3, "2 + 2 + 1, with no trailing empty page");
    }

    #[test]
    fn list_my_sessions_full_page_before_only_stale_entries_is_the_last_page() {
        let service = service();
        let owner = principal("owner");
        let first = create(&service, &owner, "Friday", 1);
        let second = create(&service, &owner, "Saturday", 2);
        // Stale entries after both real tables in key order (session IDs
        // are hex, so these sort last): tables that do not exist. A
        // lookahead that only checks another entry exists would hand
        // back a token whose next page is empty.
        for id in ["gone-table", "zzzz-gone-table"] {
            service
                .store()
                .put_entry(
                    ACCOUNTS_INDEX,
                    &account_key(&owner, &TableId(id.to_owned())),
                    AccountMembership::Member.as_bytes(),
                )
                .expect("put succeeds");
        }
        let page = list(&service, &owner, "", 2).expect("list succeeds");
        let mut ids: Vec<_> = page.sessions.iter().map(|s| s.session_id.clone()).collect();
        ids.sort();
        let mut expected = vec![first, second];
        expected.sort();
        assert_eq!(ids, expected, "the full page holds both real tables");
        assert!(
            page.next_page_token.is_empty(),
            "only skipped entries remain, so this is the last page: {page:?}"
        );
    }

    #[test]
    fn list_my_sessions_refuses_malformed_tokens() {
        let service = service();
        for token in [
            "garbage",
            "t1-",
            "t1-abc",
            "t1-zz",
            "v1-0000000000000001",
            "t1-ff",
        ] {
            assert!(
                matches!(
                    list(&service, &principal("owner"), token, 0),
                    Err(ServiceError::InvalidArgument(_))
                ),
                "{token}"
            );
        }
        assert_eq!(
            decode_table_token(&encode_table_token("tbl-1")).ok(),
            Some("tbl-1".into())
        );
    }

    #[test]
    fn hand_starts_count_within_each_run() {
        let run_a = "run-a".to_owned();
        let run_b = "run-b".to_owned();
        let events = vec![
            Sequenced {
                cursor: 1,
                version: 1,
                event: TableEvent::GameSelected {
                    rules: holdem_rules(),
                    game_run_id: run_a.clone(),
                },
            },
            Sequenced {
                cursor: 2,
                version: 2,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_a.clone(),
                    participants: Vec::new(),
                },
            },
            Sequenced {
                cursor: 3,
                version: 3,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_a.clone(),
                    participants: Vec::new(),
                },
            },
            Sequenced {
                cursor: 4,
                version: 4,
                event: TableEvent::GameSelected {
                    rules: holdem_rules(),
                    game_run_id: run_b.clone(),
                },
            },
            Sequenced {
                cursor: 5,
                version: 5,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: run_b.clone(),
                    participants: Vec::new(),
                },
            },
        ];
        let starts = hand_starts(&events);
        assert_eq!(
            starts
                .iter()
                .map(|start| (start.hand_number, start.hand_id.clone()))
                .collect::<Vec<_>>(),
            vec![
                (1, "hand-2".to_owned()),
                (2, "hand-3".to_owned()),
                (1, "hand-5".to_owned()),
            ]
        );
    }

    #[test]
    fn hand_settlements_attribute_rows_to_their_own_hand() {
        // Rows belong to the latest hand started before them: the first
        // hand settles played (an uncalled return plus awards), the
        // second is still in progress and inherits nothing, and rows
        // with no hand stamp (host adjustments) settle nothing.
        let chip = |cursor: u64,
                    member: u64,
                    hand: Option<u32>,
                    reason: dekki_ledger::Reason,
                    amount: i64| Sequenced {
            cursor,
            version: cursor,
            event: TableEvent::ChipAdjusted {
                entry: dekki_ledger::Entry {
                    seq: cursor,
                    session: "tbl-1".to_owned(),
                    member: MemberId(member),
                    actor: None,
                    hand,
                    reason,
                    amount,
                    balance: 0,
                },
            },
        };
        let started = |cursor: u64| Sequenced {
            cursor,
            version: cursor,
            event: TableEvent::HandStarted {
                rules: holdem_rules(),
                game_run_id: "run-a".to_owned(),
                participants: Vec::new(),
            },
        };
        let events = vec![
            // A host grant before any hand: no hand stamp, ignored.
            chip(
                1,
                2,
                None,
                dekki_ledger::Reason::Grant("funding".to_owned()),
                100,
            ),
            started(2),
            chip(
                3,
                2,
                Some(1),
                dekki_ledger::Reason::Commit(dekki_ledger::RequestId(1)),
                -40,
            ),
            chip(4, 2, Some(1), dekki_ledger::Reason::Refund, 15),
            chip(5, 2, Some(1), dekki_ledger::Reason::Award, 25),
            started(6),
            chip(
                7,
                3,
                Some(2),
                dekki_ledger::Reason::Commit(dekki_ledger::RequestId(2)),
                -2,
            ),
        ];
        let settlements = hand_settlements(&events);
        assert_eq!(settlements.len(), 1);
        let settled = settlements.get("hand-2").expect("first hand settled");
        assert_eq!(settled.settlement.outcome, HandOutcome::Played);
        assert_eq!(
            settled.settlement.awards,
            vec![MemberAmount {
                member_id: "2".to_owned(),
                amount: 25,
            }]
        );
        assert!(!settlements.contains_key("hand-6"));
    }

    #[test]
    fn hand_settlements_stop_at_a_game_selection() {
        // Rows after a selection belong to no hand until the next start:
        // an award there settles neither the hand before the selection
        // nor the hand after it.
        let chip = |cursor: u64, reason: dekki_ledger::Reason, amount: i64| Sequenced {
            cursor,
            version: cursor,
            event: TableEvent::ChipAdjusted {
                entry: dekki_ledger::Entry {
                    seq: cursor,
                    session: "tbl-1".to_owned(),
                    member: MemberId(2),
                    actor: None,
                    hand: Some(1),
                    reason,
                    amount,
                    balance: 0,
                },
            },
        };
        let events = vec![
            Sequenced {
                cursor: 1,
                version: 1,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: "run-a".to_owned(),
                    participants: Vec::new(),
                },
            },
            chip(
                2,
                dekki_ledger::Reason::Commit(dekki_ledger::RequestId(1)),
                -40,
            ),
            Sequenced {
                cursor: 3,
                version: 3,
                event: TableEvent::GameSelected {
                    rules: holdem_rules(),
                    game_run_id: "run-b".to_owned(),
                },
            },
            chip(4, dekki_ledger::Reason::Award, 40),
            Sequenced {
                cursor: 5,
                version: 5,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: "run-b".to_owned(),
                    participants: Vec::new(),
                },
            },
        ];
        assert!(hand_settlements(&events).is_empty());
    }

    #[test]
    fn hand_settlements_ignore_a_stray_completion_record() {
        // A HandEnded with no hand in progress — before any start, or
        // after a game selection ended attribution — settles nothing
        // and creates no phantom entry keyed by its stored client ID.
        let ended = |cursor: u64| Sequenced {
            cursor,
            version: cursor,
            event: TableEvent::HandEnded {
                hand_id: "client-hand".to_owned(),
                played: true,
                scores: Vec::new(),
                completed_at_unix_ms: 1_000,
            },
        };
        let events = vec![
            ended(1),
            Sequenced {
                cursor: 2,
                version: 2,
                event: TableEvent::HandStarted {
                    rules: holdem_rules(),
                    game_run_id: "run-a".to_owned(),
                    participants: Vec::new(),
                },
            },
            Sequenced {
                cursor: 3,
                version: 3,
                event: TableEvent::GameSelected {
                    rules: holdem_rules(),
                    game_run_id: "run-b".to_owned(),
                },
            },
            ended(4),
        ];
        assert!(hand_settlements(&events).is_empty());
    }
}
