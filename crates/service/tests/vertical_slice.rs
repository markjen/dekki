//! The phase-1 vertical-slice exit test (#98, `docs/architecture.md`):
//! clients drive the table service end to end over the real HTTP router.
//!
//! 1. The owner creates a table and shares the code; the guest resolves
//!    it and joins (two more members join to fill the Hearts seats).
//! 2. The owner selects Hearts, seats everyone and starts the hand, and
//!    the seats play it out from their legal actions.
//! 3. The guest disconnects mid-hand: it stops reading events while the
//!    others play, then resumes from its cursor when its turn comes.
//! 4. The hand completes, and both clients fetch the hand and its replay.
//! 5. Each client's replay matches the hand's events it read live.
//!
//! The whole flow runs twice: on one server, and with a fresh server over
//! the same store and invite keys between every step (a restart). Every
//! request and every store read and write is counted; the counts are the
//! baseline for the benchmarks and may not grow unnoticed.
//!
//! The slice runs on the in-memory store and on SQLite through the
//! service state codec (#276); the counts must match on both. The hand is
//! a real Hearts hand because the scripted mini-game is not in the
//! service's rule catalog.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use axum::{
    Router,
    body::Body,
    http::{HeaderValue, Request, StatusCode, header::CONTENT_TYPE},
};
use dekki_auth::{Principal, TestVerifier};
use dekki_invite::LocalKms;
use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, Card, CardList, CreateSessionRequest,
        CreateSessionResponse, Empty, EventView, Game, GameRules, GetHandRequest, GetHandResponse,
        GetSessionRequest, GetSessionResponse, HandOutcome, HeartsCommand, JoinSessionRequest,
        JoinSessionResponse, ListHandsRequest, ListHandsResponse, ReadEventsRequest,
        ReadEventsResponse, ResolveInviteRequest, ResolveInviteResponse, SeatChange, SessionView,
        TurnCommand, apply_command_request, event_view, hearts_command, legal_action, turn_command,
    },
};
use dekki_service::{
    Service,
    http::service_router,
    machine::{SessionState, TableEvent},
};
use dekki_store::{IndexOp, IndexPage, MemoryStore, Page, Store, StoreError, TableId};
use dekki_store_sqlite::SqliteStore;
use dekki_table::command::{Commit, Head, Receipt, ReceiptKey};
use tower::ServiceExt;
use zeroize::Zeroizing;

const ORIGIN: &str = "http://localhost:8081";
const SERVICE: &str = "/dekki.card.v1.CardTableService";

/// The clients: the owner and the guest under test, then two members who
/// only fill the remaining Hearts seats.
const OWNER: &str = "test:owner";
const GUEST: &str = "test:guest";
const FILLERS: [&str; 2] = ["test:third", "test:fourth"];

/// Store reads and writes, counted across every server instance.
#[derive(Default)]
struct Counts {
    reads: AtomicU64,
    writes: AtomicU64,
}

type DynStore = dyn Store<SessionState, TableEvent, Principal> + Send + Sync;

/// The store behind every server instance, counting each call.
#[derive(Clone)]
struct Counted {
    store: Arc<DynStore>,
    counts: Arc<Counts>,
}

/// Which store the slice runs on.
#[derive(Clone, Copy, Debug)]
enum Backend {
    Memory,
    /// A fresh SQLite database file, so every value crosses the JSON
    /// codec (#276).
    Sqlite,
    /// The Firestore emulator, as the cloud binary runs (#290). Each run
    /// opens its own emulator project: the adapter's collections have
    /// fixed names, so a shared project would mix the runs' tables.
    #[cfg(feature = "emulator")]
    Firestore,
}

impl Counted {
    fn read(&self) {
        self.counts.reads.fetch_add(1, Ordering::Relaxed);
    }

    fn write(&self) {
        self.counts.writes.fetch_add(1, Ordering::Relaxed);
    }
}

impl Store<SessionState, TableEvent, Principal> for Counted {
    fn create(&self, table: &TableId, head: Head<SessionState>) -> Result<(), StoreError> {
        self.write();
        self.store.create(table, head)
    }

    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<SessionState>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.write();
        self.store.create_indexed(table, head, ops)
    }

    fn head(&self, table: &TableId) -> Result<Head<SessionState>, StoreError> {
        self.read();
        self.store.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<Principal>,
    ) -> Result<Option<Receipt<Principal>>, StoreError> {
        self.read();
        self.store.receipt(table, key)
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.write();
        self.store.commit_indexed(table, read_version, commit, ops)
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.read();
        self.store.index_owner(index, key)
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        // A rate-limit counter increments as it reads: a write.
        self.write();
        self.store.count(counter, window)
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read();
        self.store.entry(index, key)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.write();
        self.store.put_entry(index, key, value)
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.write();
        self.store.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.read();
        self.store.list_entries(index, prefix, after, limit)
    }

    fn events_after(
        &self,
        table: &TableId,
        after: u64,
        limit: u32,
    ) -> Result<Page<TableEvent>, StoreError> {
        self.read();
        self.store.events_after(table, after, limit)
    }
}

/// The invite keys every server instance shares, as production servers
/// share them through the secret store: fixed test keys, version 1.
fn invite_kms() -> Arc<LocalKms> {
    Arc::new(
        LocalKms::new([(1, Zeroizing::new([3; 32]))], Zeroizing::new([5; 32]))
            .expect("fixed test keys are valid"),
    )
}

/// What one run of the slice spent.
#[derive(Debug, PartialEq, Eq)]
struct Baseline {
    requests: u64,
    store_reads: u64,
    store_writes: u64,
    hand_moves: u64,
}

/// One client: its bearer token and the events it has read so far.
struct Client {
    token: &'static str,
    cursor: u64,
    events: Vec<EventView>,
}

impl Client {
    fn new(token: &'static str) -> Self {
        Self {
            token,
            cursor: 0,
            events: Vec::new(),
        }
    }
}

/// The slice under test: the shared store, the current server, and the
/// request count.
struct Slice {
    store: Counted,
    /// Keeps the SQLite database directory alive for the run.
    _database: Option<tempfile::TempDir>,
    kms: Arc<LocalKms>,
    restart: bool,
    app: Router,
    requests: u64,
    request_ids: u64,
}

impl Slice {
    fn new(restart: bool, backend: Backend) -> Self {
        let (store, database): (Arc<DynStore>, _) = match backend {
            Backend::Memory => (Arc::new(MemoryStore::default()), None),
            Backend::Sqlite => {
                let dir = tempfile::tempdir().expect("temp dir");
                let store = SqliteStore::open(dir.path().join("dekki.db")).expect("open SQLite");
                (Arc::new(store), Some(dir))
            }
            #[cfg(feature = "emulator")]
            Backend::Firestore => {
                let project = format!("dekki-slice-{}", rand::random::<u64>());
                let store = dekki_store_firestore::FirestoreStore::open(project)
                    .expect("open Firestore (is FIRESTORE_EMULATOR_HOST set?)");
                (Arc::new(store), None)
            }
        };
        let store = Counted {
            store,
            counts: Arc::new(Counts::default()),
        };
        let kms = invite_kms();
        let app = server(&store, &kms);
        Self {
            store,
            _database: database,
            kms,
            restart,
            app,
            requests: 0,
            request_ids: 0,
        }
    }

    /// Between steps: on the restart run, replace the server with a fresh
    /// one over the same store and keys.
    fn step(&mut self) {
        if self.restart {
            self.app = server(&self.store, &self.kms);
        }
    }

    /// A fresh request ID: a UUID v4 from a counter, so runs repeat.
    fn request_id(&mut self) -> String {
        self.request_ids += 1;
        format!("123e4567-e89b-42d3-a456-{:012x}", self.request_ids)
    }

    /// One unary Connect call that must succeed.
    async fn rpc<Req: Message, Resp: Message + Default>(
        &mut self,
        method: &str,
        token: &str,
        request: &Req,
    ) -> Resp {
        self.requests += 1;
        let mut http = Request::builder()
            .method("POST")
            .uri(format!("{SERVICE}/{method}"))
            .header(CONTENT_TYPE, "application/proto")
            .header("connect-protocol-version", "1")
            .body(Body::from(request.encode_to_vec()))
            .expect("the request builds");
        http.headers_mut().insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}").parse().expect("a token header"),
        );
        let response = self
            .app
            .clone()
            .oneshot(http)
            .await
            .expect("the router responds");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the body reads");
        assert_eq!(
            status,
            StatusCode::OK,
            "{method}: {}",
            String::from_utf8_lossy(&bytes)
        );
        Resp::decode(bytes.as_ref()).expect("a protobuf response")
    }

    async fn session(&mut self, token: &str, session_id: &str) -> SessionView {
        let response: GetSessionResponse = self
            .rpc(
                "GetSession",
                token,
                &GetSessionRequest {
                    session_id: session_id.to_owned(),
                },
            )
            .await;
        response.session.expect("a session view")
    }

    async fn command(
        &mut self,
        token: &str,
        session_id: &str,
        command: apply_command_request::Command,
    ) -> SessionView {
        let version = self.session(token, session_id).await.state_version;
        let request = ApplyCommandRequest {
            session_id: session_id.to_owned(),
            request_id: self.request_id(),
            expected_state_version: version,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(command),
        };
        let response: ApplyCommandResponse = self.rpc("ApplyCommand", token, &request).await;
        response.session.expect("the command returns the session")
    }

    /// Read every event after the client's cursor, page by page.
    async fn catch_up(&mut self, client: &mut Client, session_id: &str) -> usize {
        let mut read = 0;
        loop {
            let page: ReadEventsResponse = self
                .rpc(
                    "ReadEvents",
                    client.token,
                    &ReadEventsRequest {
                        session_id: session_id.to_owned(),
                        after_cursor: client.cursor,
                        limit: 0,
                    },
                )
                .await;
            assert!(
                page.reset_snapshot.is_none(),
                "a cursor inside the log resumes without a reset"
            );
            for event in &page.events {
                assert!(event.cursor > client.cursor, "cursors only move forward");
            }
            read += page.events.len();
            client.events.extend(page.events);
            client.cursor = page.next_cursor;
            if !page.has_more {
                return read;
            }
        }
    }

    /// The acting member's token, from the owner's view of the hand.
    async fn acting(&mut self, session_id: &str) -> Option<&'static str> {
        let view = self.session(OWNER, session_id).await;
        let hand = view.active_hand?;
        let acting = hand.acting_member_id?;
        Some(token_for(&acting))
    }

    /// The acting member plays its first legal Hearts move. Returns the
    /// member and the card for a trick play, or `None` for a pass.
    async fn play(&mut self, token: &str, session_id: &str) -> Option<(String, Card)> {
        let view = self.session(token, session_id).await;
        let member = view.viewer_member_id.clone();
        let hand = view.active_hand.expect("a hand is in play");
        let action = hand
            .legal_actions
            .iter()
            .find_map(|legal| legal.action.as_ref())
            .expect("the acting member has a legal action");
        let hearts = match action {
            legal_action::Action::PassCards(selection) => {
                let count = usize::try_from(selection.min_cards.max(1)).expect("a small count");
                hearts_command::Action::PassCards(CardList {
                    cards: selection
                        .eligible_cards
                        .iter()
                        .take(count)
                        .cloned()
                        .collect(),
                })
            }
            legal_action::Action::PlayCards(selection) => hearts_command::Action::PlayCard(
                selection
                    .eligible_cards
                    .first()
                    .cloned()
                    .expect("an eligible card"),
            ),
            other => panic!("not a Hearts move: {other:?}"),
        };
        let played = match &hearts {
            hearts_command::Action::PlayCard(card) => Some((member, *card)),
            _ => None,
        };
        self.command(
            token,
            session_id,
            apply_command_request::Command::Act(TurnCommand {
                hand_id: hand.hand_id.clone(),
                action: Some(turn_command::Action::Hearts(HeartsCommand {
                    action: Some(hearts),
                })),
            }),
        )
        .await;
        played
    }

    /// Every replay event of `hand_id` the client may see, page by page.
    async fn replay(&mut self, token: &str, session_id: &str, hand_id: &str) -> Vec<EventView> {
        let mut events = Vec::new();
        let mut page_token = String::new();
        loop {
            let page: GetHandResponse = self
                .rpc(
                    "GetHand",
                    token,
                    &GetHandRequest {
                        session_id: session_id.to_owned(),
                        hand_id: hand_id.to_owned(),
                        page_token: page_token.clone(),
                        page_size: 0,
                    },
                )
                .await;
            assert_eq!(
                page.hand.as_ref().map(|hand| hand.hand_id.as_str()),
                Some(hand_id)
            );
            events.extend(page.events);
            if page.next_page_token.is_empty() {
                return events;
            }
            page_token = page.next_page_token;
        }
    }

    fn baseline(&self, hand_moves: u64) -> Baseline {
        Baseline {
            requests: self.requests,
            store_reads: self.store.counts.reads.load(Ordering::Relaxed),
            store_writes: self.store.counts.writes.load(Ordering::Relaxed),
            hand_moves,
        }
    }
}

fn server(store: &Counted, kms: &Arc<LocalKms>) -> Router {
    let service = Service::new(store.clone(), TestVerifier).with_invite_kms(kms.clone(), 1, None);
    service_router(service, HeaderValue::from_static(ORIGIN))
}

/// The bearer token for a member ID, in join order.
fn token_for(member_id: &str) -> &'static str {
    match member_id {
        "1" => OWNER,
        "2" => GUEST,
        "3" => FILLERS[0],
        "4" => FILLERS[1],
        other => panic!("unknown member ID {other}"),
    }
}

/// An event as replay and live can agree on it: without the hand tag
/// (live events carry one only for public card events, #452). Cursor, `state_version` (the version after the
/// commit that produced the event, #387) and payload must match exactly.
fn untagged(event: &EventView) -> EventView {
    EventView {
        hand_id: None,
        ..event.clone()
    }
}

/// Run the whole slice once; returns what it spent.
async fn run(restart: bool, backend: Backend) -> Baseline {
    let mut slice = Slice::new(restart, backend);
    let mut owner = Client::new(OWNER);
    let mut guest = Client::new(GUEST);

    // 1. Create, share the code, resolve and join.
    let request_id = slice.request_id();
    let created: CreateSessionResponse = slice
        .rpc(
            "CreateSession",
            OWNER,
            &CreateSessionRequest {
                request_id,
                title: "Vertical slice".to_owned(),
                display_name: "Owner".to_owned(),
            },
        )
        .await;
    let session = created.session.expect("create returns the session");
    let session_id = session.session_id.clone();
    let code = session.join_code.expect("the owner sees the code");
    slice.step();

    let resolved: ResolveInviteResponse = slice
        .rpc(
            "ResolveInvite",
            GUEST,
            &ResolveInviteRequest {
                join_code: code.clone(),
            },
        )
        .await;
    assert_eq!(resolved.title, "Vertical slice");
    slice.step();
    for (token, name) in [
        (GUEST, "Guest"),
        (FILLERS[0], "Third"),
        (FILLERS[1], "Fourth"),
    ] {
        let request_id = slice.request_id();
        let joined: JoinSessionResponse = slice
            .rpc(
                "JoinSession",
                token,
                &JoinSessionRequest {
                    request_id,
                    join_code: code.clone(),
                    display_name: name.to_owned(),
                },
            )
            .await;
        assert_eq!(
            joined.session.expect("join returns the session").session_id,
            session_id
        );
        slice.step();
    }
    let view = slice.session(OWNER, &session_id).await;
    assert_eq!(view.members.len(), 4);
    slice.catch_up(&mut owner, &session_id).await;
    slice.catch_up(&mut guest, &session_id).await;
    slice.step();

    // 2. Select Hearts, seat everyone, start the hand.
    slice
        .command(
            OWNER,
            &session_id,
            apply_command_request::Command::SelectGame(GameRules {
                game: Game::Hearts as i32,
                rules_version: "1".to_owned(),
                settings: None,
            }),
        )
        .await;
    slice.step();
    for member in 2..=4u32 {
        slice
            .command(
                OWNER,
                &session_id,
                apply_command_request::Command::SetSeat(SeatChange {
                    member_id: member.to_string(),
                    seat_number: Some(member),
                }),
            )
            .await;
        slice.step();
    }
    let started = slice
        .command(
            OWNER,
            &session_id,
            apply_command_request::Command::StartHand(Empty {}),
        )
        .await;
    let hand_id = started.active_hand.expect("the hand is dealt").hand_id;
    slice.step();

    // 3. Play the hand. The owner reads after every move; the guest reads
    //    for the first quarter, then disconnects until its turn comes
    //    round again past the halfway mark, and resumes from its cursor.
    let mut moves = 0u64;
    let mut plays = Vec::new();
    let mut disconnected_at = None;
    let mut resumed_with = 0;
    while let Some(token) = slice.acting(&session_id).await {
        if token == GUEST
            && let Some(cursor) = disconnected_at
            && moves >= 28
            && resumed_with == 0
        {
            assert_eq!(guest.cursor, cursor, "the guest read nothing offline");
            resumed_with = slice.catch_up(&mut guest, &session_id).await;
        }
        let played = slice.play(token, &session_id).await;
        moves += 1;
        let before = owner.events.len();
        slice.catch_up(&mut owner, &session_id).await;
        // A trick play reaches the owner's live read as one public
        // `cards_played` event naming the member and the card (#452); a
        // private pass shows no card.
        let cards_played: Vec<_> = owner.events[before..]
            .iter()
            .filter_map(|event| match &event.event {
                Some(event_view::Event::CardsPlayed(play)) => Some((event, play)),
                _ => None,
            })
            .collect();
        match &played {
            Some((member, card)) => {
                assert_eq!(cards_played.len(), 1, "one play event per trick play");
                let (event, play) = cards_played[0];
                assert_eq!(&play.member_id, member);
                assert_eq!(play.cards, vec![*card]);
                assert_eq!(event.hand_id.as_deref(), Some(hand_id.as_str()));
            }
            None => assert!(cards_played.is_empty(), "a pass is never public"),
        }
        assert!(
            owner.events[before..].iter().all(|event| !matches!(
                event.event,
                Some(
                    event_view::Event::CardsRevealed(_)
                        | event_view::Event::BoardRevealed(_)
                        | event_view::Event::CardsDealt(_)
                        | event_view::Event::PrivateCardMove(_)
                )
            )),
            "Hearts reveals no hand"
        );
        plays.extend(played);
        if disconnected_at.is_none() {
            slice.catch_up(&mut guest, &session_id).await;
            if moves >= 14 {
                disconnected_at = Some(guest.cursor);
            }
        } else if resumed_with > 0 {
            slice.catch_up(&mut guest, &session_id).await;
        }
        slice.step();
    }
    assert!(disconnected_at.is_some(), "the guest disconnected mid-hand");
    assert!(
        resumed_with > 1,
        "the guest resumed several missed events at once"
    );
    // Four passes of three cards, then thirteen tricks of four cards.
    assert_eq!(moves, 56);
    assert_eq!(plays.len(), 52, "every card is played once");
    // The guest, who sees only its own hand and the public faces, read
    // the same plays in the same cursor order, including the ones it
    // caught up on after its disconnect.
    let guest_plays: Vec<(String, Card)> = guest
        .events
        .iter()
        .filter_map(|event| match &event.event {
            Some(event_view::Event::CardsPlayed(play)) => {
                Some((play.member_id.clone(), play.cards[0]))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        guest_plays, plays,
        "the guest reads every public play in order"
    );
    // The owner settles the finished hand.
    slice
        .command(
            OWNER,
            &session_id,
            apply_command_request::Command::EndHand(Empty {}),
        )
        .await;
    slice.step();
    for token in [OWNER, GUEST] {
        let settled = slice.session(token, &session_id).await;
        // Every Hearts hand moves points: 26 between the takers, or a
        // moon, which may settle as -26 to the shooter. Either way some
        // score is nonzero.
        assert!(
            settled.game_scores.iter().any(|score| score.points != 0),
            "{token} sees the hand's points settled into the run scores: {:?}",
            settled.game_scores
        );
    }
    slice.catch_up(&mut owner, &session_id).await;
    slice.catch_up(&mut guest, &session_id).await;
    // The live log's end after settlement: the replay must reach it.
    let settled_cursor = owner.cursor;
    assert_eq!(guest.cursor, settled_cursor);

    // 4. The hand completed: both clients list it and fetch the replay.
    for client in [&owner, &guest] {
        let listed: ListHandsResponse = slice
            .rpc(
                "ListHands",
                client.token,
                &ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 0,
                },
            )
            .await;
        // The recorded completion (#86) settles the summary: a played
        // Hearts hand carries its outcome, scores and completion time.
        let summary = listed
            .hands
            .iter()
            .find(|hand| hand.hand_id == hand_id)
            .expect("the completed hand is listed")
            .clone();
        assert_eq!(summary.outcome, HandOutcome::Played as i32);
        assert!(summary.scores.iter().any(|score| score.points != 0));
        assert!(summary.completed_at_unix_ms > 0);
        slice.step();

        // 5. The replay matches the hand's events the client read live.
        let replay = slice.replay(client.token, &session_id, &hand_id).await;
        // Live events carry no hand ID; the replay tags its hand. Past
        // that, the replay is the run of events the client read live
        // from the hand's start through its settlement, except the
        // closing event: live readers see the completion record as a
        // `SessionChanged`, while the replay ends with the synthesized
        // `HandCompleted` carrying the summary, at the same cursor.
        // Both ends come from the live log, so a replay that stops
        // early fails.
        let started_cursor = client
            .events
            .iter()
            .find(|event| matches!(event.event, Some(event_view::Event::HandStarted(_))))
            .expect("the client read the hand start live")
            .cursor;
        assert!(
            replay
                .iter()
                .all(|event| event.hand_id.as_deref() == Some(hand_id.as_str()))
        );
        let live: Vec<_> = client
            .events
            .iter()
            .filter(|event| (started_cursor..=settled_cursor).contains(&event.cursor))
            .map(untagged)
            .collect();
        assert!(live.len() > 56, "the live segment covers every move");
        // Each event carries the version its own commit produced (#387):
        // never decreasing along the log, and advancing with every move.
        assert!(
            live.windows(2)
                .all(|pair| pair[0].state_version <= pair[1].state_version),
            "event versions never decrease"
        );
        assert!(
            live.last()
                .map(|event| event.state_version)
                .unwrap_or_default()
                >= live[0].state_version + moves,
            "event versions advance with every move"
        );
        let replayed: Vec<_> = replay.iter().map(untagged).collect();
        assert_eq!(
            replayed.len(),
            live.len(),
            "{}'s replay covers its live segment",
            client.token
        );
        assert_eq!(
            replayed[..replayed.len() - 1],
            live[..live.len() - 1],
            "{}'s replay matches its live projection up to the completion",
            client.token
        );
        let closing = replay.last().expect("the replay has a closing event");
        assert_eq!(closing.cursor, settled_cursor);
        match &closing.event {
            Some(event_view::Event::HandCompleted(done)) => {
                assert_eq!(done.summary.as_ref(), Some(&summary));
            }
            other => panic!("the replay ends with HandCompleted, got {other:?}"),
        }
        assert!(
            matches!(
                live.last().map(|event| &event.event),
                Some(Some(event_view::Event::SessionChanged(_)))
            ),
            "live readers see the completion record as SessionChanged"
        );
        assert!(
            matches!(replay[0].event, Some(event_view::Event::HandStarted(_))),
            "the replay opens with the hand start"
        );
        slice.step();
    }
    assert_eq!(
        owner.cursor, guest.cursor,
        "both clients caught up to the same cursor"
    );
    assert_eq!(
        owner.events.iter().map(untagged).collect::<Vec<_>>(),
        guest.events.iter().map(untagged).collect::<Vec<_>>(),
        "the resumed guest saw exactly the owner's event log"
    );

    slice.baseline(moves)
}

#[tokio::test]
async fn vertical_slice_on_one_server() {
    let spent = run(false, Backend::Memory).await;
    eprintln!("vertical slice baseline, one server: {spent:?}");
    assert_baseline(&spent);
}

#[tokio::test]
async fn vertical_slice_across_server_restarts() {
    // A restart drops no state and costs nothing extra: the server keeps
    // nothing between requests that the store does not hold, so the
    // restarted run stays inside the same baseline.
    let spent = run(true, Backend::Memory).await;
    eprintln!("vertical slice baseline, restart between steps: {spent:?}");
    assert_baseline(&spent);
}

#[tokio::test]
async fn vertical_slice_on_sqlite() {
    // The same slice on a durable store (#276): every head, event and
    // receipt key round-trips through the JSON codec, and the replay and
    // live-event checks inside `run` compare what comes back.
    let spent = run(false, Backend::Sqlite).await;
    eprintln!("vertical slice baseline, SQLite: {spent:?}");
    assert_baseline(&spent);
}

#[tokio::test]
async fn vertical_slice_on_sqlite_across_server_restarts() {
    let spent = run(true, Backend::Sqlite).await;
    eprintln!("vertical slice baseline, SQLite with restarts: {spent:?}");
    assert_baseline(&spent);
}

#[cfg(feature = "emulator")]
#[tokio::test]
async fn vertical_slice_on_firestore() {
    // The cloud store (#290), against the emulator.
    let spent = run(false, Backend::Firestore).await;
    eprintln!("vertical slice baseline, Firestore: {spent:?}");
    assert_baseline(&spent);
}

#[cfg(feature = "emulator")]
#[tokio::test]
async fn vertical_slice_on_firestore_across_server_restarts() {
    let spent = run(true, Backend::Firestore).await;
    eprintln!("vertical slice baseline, Firestore with restarts: {spent:?}");
    assert_baseline(&spent);
}

/// The recorded baseline (#98), from the in-memory store. Writes are
/// exact: one per create, join, command and move. Requests and reads vary
/// by a few with the deal, because who leads decides when the guest's
/// turn ends its offline stretch and how many pages its catch-up reads,
/// so they are ceilings at the largest observed run. An increase fails
/// here; a decrease should lower these numbers in the same change.
fn assert_baseline(spent: &Baseline) {
    assert_eq!(spent.hand_moves, 56, "{spent:?}");
    assert_eq!(spent.store_writes, BASELINE_STORE_WRITES, "{spent:?}");
    assert!(
        spent.requests <= BASELINE_REQUESTS && spent.store_reads <= BASELINE_STORE_READS,
        "the slice spent more than its baseline \
         ({BASELINE_REQUESTS} requests, {BASELINE_STORE_READS} store reads): {spent:?}"
    );
}

/// Requests over the whole slice, at most. Raised from 354 with #452:
/// each trick play now commits a public `cards_played` event alongside
/// its `session_changed`, so the guest's resume after its offline
/// stretch reads up to one more page (one request, two store reads).
/// Writes are unchanged: the events commit with the move.
const BASELINE_REQUESTS: u64 = 356;
/// Store reads over the whole slice, at most. 610 before #452 (614
/// after: the extra resume page costs two store reads) and before
/// member blocking (#71), which raised it to 772: each join checks
/// the block index in both directions, and each view loads the
/// viewer's block list for `blocked_by_viewer` — cached for 30s per
/// instance, so a warm server spends ~620 reads, while the
/// restart-between-steps variant (a cold cache on every request, the
/// worst case) spends ~756-766. 776 = 772 plus #452's 4, the largest
/// observed blocking run plus the deal variance above.
const BASELINE_STORE_READS: u64 = 776;
/// Store writes over the whole slice, exactly.
const BASELINE_STORE_WRITES: u64 = 67;
