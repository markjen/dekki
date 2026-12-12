//! Storage codec for the service state (#276).
//!
//! The service stores [`SessionState`] heads, [`TableEvent`]s and
//! [`Principal`] receipt keys through any `Store` adapter. The durable
//! adapters (`dekki-store-sqlite`, `dekki-store-firestore`) encode values
//! with serde as JSON, so the domain types derive `Serialize` and
//! `Deserialize` directly (owner decision on #276). Prost-generated types
//! such as [`GameRules`] have no serde impls; they are stored as base64
//! protobuf bytes through [`proto_bytes`] rather than mirrored, so the
//! stored shape follows the wire schema and its compatibility rules.
//!
//! Storage crates never depend on this module: the codec lives with the
//! types it encodes.

use std::sync::Arc;
use std::time::Instant;

use dekki_auth::Principal;
use dekki_store::{IndexOp, IndexPage, Page, Store, StoreError, TableId};
use dekki_table::command::{Commit, Head, Receipt, ReceiptKey};
use serde::{Serialize, de::DeserializeOwned};

use crate::logging;
use crate::machine::{SessionState, TableEvent};

#[cfg(doc)]
use dekki_proto::v1::GameRules;

/// Serde helpers that store a prost message as base64 protobuf bytes.
///
/// Use with `#[serde(with = "crate::storage::proto_bytes")]`, or the
/// [`proto_bytes::option`] form for `Option<M>` fields.
pub mod proto_bytes {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use prost::Message;
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};

    /// Serialize `message` as base64 protobuf bytes.
    ///
    /// # Errors
    ///
    /// Returns the serializer's error; encoding the message never fails.
    pub fn serialize<M: Message, S: Serializer>(
        message: &M,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(message.encode_to_vec()))
    }

    /// Deserialize a message stored by [`serialize`].
    ///
    /// # Errors
    ///
    /// Fails on invalid base64 or a protobuf decode error.
    pub fn deserialize<'de, M: Message + Default, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<M, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = STANDARD.decode(text).map_err(D::Error::custom)?;
        M::decode(bytes.as_slice()).map_err(D::Error::custom)
    }

    /// The same encoding for a list of messages (a JSON array of
    /// base64 protobuf bytes, in order).
    pub mod vec {
        use prost::Message;
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        /// Serialize each message as base64 protobuf bytes.
        ///
        /// # Errors
        ///
        /// Returns the serializer's error; encoding never fails.
        pub fn serialize<M: Message, S: Serializer>(
            messages: &[M],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            use base64::{Engine as _, engine::general_purpose::STANDARD};
            let encoded: Vec<String> = messages
                .iter()
                .map(|message| STANDARD.encode(message.encode_to_vec()))
                .collect();
            encoded.serialize(serializer)
        }

        /// Deserialize messages stored by [`serialize`].
        ///
        /// # Errors
        ///
        /// Fails on invalid base64 or a protobuf decode error.
        pub fn deserialize<'de, M: Message + Default, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<M>, D::Error> {
            #[derive(Deserialize)]
            struct Wrapped<M: Message + Default>(
                #[serde(deserialize_with = "super::deserialize")] M,
            );
            Ok(Vec::<Wrapped<M>>::deserialize(deserializer)?
                .into_iter()
                .map(|Wrapped(message)| message)
                .collect())
        }
    }

    /// The same encoding for an optional message (`null` when absent).
    pub mod option {
        use prost::Message;
        use serde::{Deserialize, Deserializer, Serializer};

        /// Serialize `Some(message)` as base64 protobuf bytes, `None` as null.
        ///
        /// # Errors
        ///
        /// Returns the serializer's error.
        pub fn serialize<M: Message, S: Serializer>(
            message: &Option<M>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match message {
                Some(message) => super::serialize(message, serializer),
                None => serializer.serialize_none(),
            }
        }

        /// Deserialize an optional message stored by [`serialize`].
        ///
        /// # Errors
        ///
        /// Fails on invalid base64 or a protobuf decode error.
        pub fn deserialize<'de, M: Message + Default, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<M>, D::Error> {
            #[derive(Deserialize)]
            struct Wrapped<M: Message + Default>(
                #[serde(deserialize_with = "super::deserialize")] M,
            );
            Ok(Option::<Wrapped<M>>::deserialize(deserializer)?.map(|Wrapped(message)| message))
        }
    }
}

/// A store chosen at startup: any adapter over the service's types behind
/// one type, so the server can pick memory, SQLite or Firestore from its
/// configuration without changing the service's type.
///
/// Every method delegates, including those with default bodies, so an
/// adapter's own `create` or `commit` is never bypassed.
///
/// `commit` and `commit_indexed` also emit the redacted `store_commit`
/// latency line (#101) around the delegated call — timing only; the
/// result and the write itself are untouched, so this wrapper stays
/// observability, never state.
#[derive(Clone)]
pub struct SharedStore(Arc<DynStore>);

/// The object-safe store over the service's types.
pub type DynStore = dyn Store<SessionState, TableEvent, Principal> + Send + Sync;

/// The `store_commit` outcome label for one commit attempt: `ok` for a
/// committed write, `conflict` for a version conflict that wrote nothing
/// (the caller retries), `error` for everything else. The error itself
/// is never logged — its text can carry index keys.
fn commit_outcome(result: &Result<(), StoreError>) -> &'static str {
    match result {
        Ok(()) => "ok",
        Err(StoreError::Conflict) => "conflict",
        Err(_) => "error",
    }
}

impl SharedStore {
    /// Share `store` as the service's store.
    pub fn new(
        store: impl Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(store))
    }
}

impl Store<SessionState, TableEvent, Principal> for SharedStore {
    fn create(&self, table: &TableId, head: Head<SessionState>) -> Result<(), StoreError> {
        self.0.create(table, head)
    }

    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<SessionState>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.create_indexed(table, head, ops)
    }

    fn head(&self, table: &TableId) -> Result<Head<SessionState>, StoreError> {
        self.0.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<Principal>,
    ) -> Result<Option<Receipt<Principal>>, StoreError> {
        self.0.receipt(table, key)
    }

    fn commit(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
    ) -> Result<(), StoreError> {
        let started = Instant::now();
        let result = self.0.commit(table, read_version, commit);
        logging::log_store_commit(
            &table.0,
            commit_outcome(&result),
            started.elapsed().as_millis(),
        );
        result
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let started = Instant::now();
        let result = self.0.commit_indexed(table, read_version, commit, ops);
        logging::log_store_commit(
            &table.0,
            commit_outcome(&result),
            started.elapsed().as_millis(),
        );
        result
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.0.index_owner(index, key)
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        self.0.count(counter, window)
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.entry(index, key)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0.put_entry(index, key, value)
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.0.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.0.list_entries(index, prefix, after, limit)
    }

    fn events_after(
        &self,
        table: &TableId,
        after: u64,
        limit: u32,
    ) -> Result<Page<TableEvent>, StoreError> {
        self.0.events_after(table, after, limit)
    }
}

/// Compile-time proof that the service's stored types satisfy the bounds
/// the durable store adapters require.
#[allow(dead_code)]
fn assert_storable() {
    fn storable<T: Serialize + DeserializeOwned>() {}
    storable::<SessionState>();
    storable::<TableEvent>();
    storable::<Principal>();
}

#[cfg(test)]
mod tests {
    //! Round trips through the JSON encoding the durable stores use: what
    //! comes back must equal what was stored, for every game's dealt and
    //! settled state, and a principal must encode as its identity only.

    use dekki_auth::PrincipalKind;
    use dekki_game_holdem::Action as HoldemAction;
    use dekki_proto::v1::{Game as ProtoGame, GameRules};
    use dekki_rules_core::Seat;
    use dekki_table::lifecycle::{Game, MemberId};

    use super::*;
    use crate::flow::{FlowState, GameRun, RequestEntropy, TurnAction};
    use crate::machine::OWNER_ID;

    fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) {
        let json = serde_json::to_vec(value).expect("encodes");
        let back: T = serde_json::from_slice(&json).expect("decodes");
        assert_eq!(&back, value);
    }

    fn principal(subject: &str, kind: PrincipalKind) -> Principal {
        Principal {
            issuer: "https://securetoken.google.com/dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind,
        }
    }

    fn rules(game: ProtoGame) -> GameRules {
        GameRules {
            game: game as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    /// A run of `game` dealt from a fixed seed with `seats` seats.
    fn dealt(game: Game, proto: ProtoGame, seats: u8) -> FlowState {
        let run = GameRun::new(game, &rules(proto)).expect("valid rules");
        let stacks = (1..=seats).map(|seat| (Seat(seat), 200)).collect();
        let (run, _) = run
            .start_hand(seats, stacks, &mut RequestEntropy::from_seed([7; 32]))
            .expect("the hand deals");
        FlowState {
            run,
            hand_members: (1..=u64::from(seats)).map(MemberId).collect(),
            hand_id: "hand-1".to_owned(),
        }
    }

    fn session(flow: Option<FlowState>, game: ProtoGame) -> SessionState {
        let mut state = SessionState::create(
            "Friday cards".to_owned(),
            principal("owner", PrincipalKind::Guest),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state.selected_rules = Some(rules(game));
        state.flow = flow;
        state
    }

    #[test]
    fn every_game_round_trips_dealt() {
        for (game, proto, seats) in [
            (Game::Hearts, ProtoGame::Hearts, 4),
            (Game::Euchre, ProtoGame::Euchre, 4),
            (Game::BigTwo, ProtoGame::BigTwo, 4),
            (Game::Holdem, ProtoGame::TexasHoldEm, 3),
        ] {
            let state = session(Some(dealt(game, proto, seats)), proto);
            round_trip(&state);
        }
    }

    #[test]
    fn a_settled_holdem_hand_round_trips() {
        // Two folds end the hand: pots, the outcome and the settlement
        // all cross the codec.
        let mut flow = dealt(Game::Holdem, ProtoGame::TexasHoldEm, 3);
        for _ in 0..2 {
            let seat = flow.run.acting_seat().expect("a seat is to act");
            let run = flow
                .run
                .apply_game(
                    seat,
                    &TurnAction::Holdem(HoldemAction::Fold),
                    &mut RequestEntropy::from_seed([0; 32]),
                )
                .expect("folding is legal")
                .run;
            flow = FlowState { run, ..flow };
        }
        assert!(flow.run.acting_seat().is_none(), "the hand is over");
        round_trip(&session(Some(flow), ProtoGame::TexasHoldEm));
    }

    #[test]
    fn membership_with_a_retired_principal_round_trips() {
        // `retired_at` is keyed by principal, which has no JSON object-key
        // form; it is stored as pairs.
        let mut state = session(None, ProtoGame::Hearts);
        let epoch = state.lifecycle().invite_epoch();
        state
            .membership
            .join(principal("guest", PrincipalKind::Guest), MemberId(2), epoch)
            .expect("joins");
        state
            .membership
            .remove(OWNER_ID, MemberId(2), 0)
            .expect("removes");
        round_trip(&state);
    }

    #[test]
    fn a_principal_stores_its_identity_only() {
        // Receipt keys are encoded principals, so a guest who upgrades to
        // an account must encode the same way (#292).
        let guest = principal("user-1", PrincipalKind::Guest);
        let account = principal(
            "user-1",
            PrincipalKind::Account {
                provider: "google.com".to_owned(),
            },
        );
        let guest_json = serde_json::to_string(&guest).expect("encodes");
        assert_eq!(
            guest_json,
            serde_json::to_string(&account).expect("encodes")
        );
        assert_eq!(
            guest_json,
            r#"{"issuer":"https://securetoken.google.com/dekki-test","subject":"user-1"}"#
        );
        let back: Principal = serde_json::from_str(&guest_json).expect("decodes");
        assert_eq!(back, guest);
        assert_eq!(back.kind, PrincipalKind::Restored);
        assert!(!back.is_guest(), "a restored principal claims no kind");
    }

    #[test]
    fn game_rules_store_as_protobuf_bytes() {
        let state = session(None, ProtoGame::Euchre);
        let json = serde_json::to_value(&state).expect("encodes");
        let stored = json["selected_rules"].as_str().expect("base64 text");
        let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, stored)
            .expect("base64");
        assert_eq!(
            <GameRules as prost::Message>::decode(bytes.as_slice()).expect("protobuf"),
            rules(ProtoGame::Euchre)
        );
        let none = session(None, ProtoGame::Euchre);
        let none = SessionState {
            selected_rules: None,
            ..none
        };
        assert!(serde_json::to_value(&none).expect("encodes")["selected_rules"].is_null());
        round_trip(&none);
    }

    #[test]
    fn a_stored_hand_never_loads_into_another_game() {
        let hearts = dealt(Game::Hearts, ProtoGame::Hearts, 4);
        let mut json = serde_json::to_value(&hearts).expect("encodes");
        // Relabel the Hearts run as Euchre: loading must refuse it rather
        // than reinterpret Hearts state as a Euchre hand.
        let run = json["run"].as_object_mut().expect("an enum object");
        let flow = run.remove("Hearts").expect("a Hearts run");
        run.insert("Euchre".to_owned(), flow);
        serde_json::from_value::<FlowState>(json).expect_err("refused");
    }
}
