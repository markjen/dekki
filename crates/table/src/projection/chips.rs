//! Chip ledger rows: the wire `ChipEntry` for one ledger [`Entry`].
//!
//! The viewer sees only their own ledger (`ListChipEntries` filters by
//! member), with the reason and the linked hand. The actor is the acting
//! leader for a host adjustment, the member for their own commit or
//! refund, and absent for a system settlement award — so the row still
//! names the leader after a leadership transfer.

use dekki_ledger::{Entry, Reason};
use dekki_proto::v1::{ChipEntry, ChipEntryKind};

use crate::lifecycle::MemberId;

/// Map one ledger entry to its wire row.
///
/// `hand_id` is the hand identifier from the hand projection (the entry
/// itself only carries the hand number within its run); `event_cursor` is
/// the cursor of the committed event that appended the entry, for paging.
#[must_use]
pub fn chip_entry(
    session_id: &str,
    entry: &Entry<String, MemberId>,
    hand_id: Option<String>,
    event_cursor: u64,
) -> ChipEntry {
    let (kind, reason) = match &entry.reason {
        Reason::Grant(note) | Reason::Correction(note) | Reason::Removal(note) => {
            (ChipEntryKind::HostAdjustment, note.clone())
        }
        Reason::Commit(_) => (
            ChipEntryKind::Contribution,
            "chips committed to the hand".to_owned(),
        ),
        Reason::Refund => (ChipEntryKind::Refund, "uncalled excess returned".to_owned()),
        Reason::Award => (ChipEntryKind::Award, "settlement award".to_owned()),
    };
    ChipEntry {
        entry_id: format!("entry-{}", entry.seq),
        session_id: session_id.to_owned(),
        hand_id,
        member_id: entry.member.0.to_string(),
        delta: entry.amount,
        balance_after: entry.balance,
        reason,
        kind: kind as i32,
        event_cursor,
        actor_member_id: entry.actor.map(|member| member.0.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_ledger::RequestId;

    fn entry(reason: Reason, actor: Option<MemberId>) -> Entry<String, MemberId> {
        Entry {
            seq: 3,
            session: "session-1".to_owned(),
            member: MemberId(2),
            actor,
            hand: Some(1),
            reason,
            amount: 500,
            balance: 1500,
        }
    }

    #[test]
    fn host_adjustment_keeps_the_note_and_the_acting_leader() {
        let row = chip_entry(
            "session-1",
            &entry(Reason::Grant("top up".to_owned()), Some(MemberId(1))),
            None,
            9,
        );
        assert_eq!(row.entry_id, "entry-3");
        assert_eq!(row.session_id, "session-1");
        assert_eq!(row.hand_id, None);
        assert_eq!(row.member_id, "2");
        assert_eq!(row.delta, 500);
        assert_eq!(row.balance_after, 1500);
        assert_eq!(row.reason, "top up");
        assert_eq!(row.kind, ChipEntryKind::HostAdjustment as i32);
        assert_eq!(row.event_cursor, 9);
        assert_eq!(row.actor_member_id.as_deref(), Some("1"));
    }

    #[test]
    fn commit_refund_and_award_map_to_their_kinds() {
        let commit = chip_entry(
            "session-1",
            &entry(Reason::Commit(RequestId(11)), Some(MemberId(2))),
            Some("hand-5".to_owned()),
            10,
        );
        assert_eq!(commit.kind, ChipEntryKind::Contribution as i32);
        assert_eq!(commit.hand_id.as_deref(), Some("hand-5"));
        assert_eq!(commit.actor_member_id.as_deref(), Some("2"));

        let refund = chip_entry(
            "session-1",
            &entry(Reason::Refund, Some(MemberId(2))),
            Some("hand-5".to_owned()),
            11,
        );
        assert_eq!(refund.kind, ChipEntryKind::Refund as i32);

        let award = chip_entry(
            "session-1",
            &entry(Reason::Award, None),
            Some("hand-5".to_owned()),
            12,
        );
        assert_eq!(award.kind, ChipEntryKind::Award as i32);
        assert_eq!(award.actor_member_id, None, "system awards have no actor");
    }

    #[test]
    fn correction_and_removal_are_host_adjustments() {
        let correction = chip_entry(
            "session-1",
            &entry(Reason::Correction("fix".to_owned()), Some(MemberId(1))),
            None,
            13,
        );
        assert_eq!(correction.kind, ChipEntryKind::HostAdjustment as i32);
        assert_eq!(correction.reason, "fix");
        let removal = chip_entry(
            "session-1",
            &entry(Reason::Removal("mistake".to_owned()), Some(MemberId(1))),
            None,
            14,
        );
        assert_eq!(removal.kind, ChipEntryKind::HostAdjustment as i32);
        assert_eq!(removal.reason, "mistake");
        assert_eq!(removal.delta, 500);
    }
}
