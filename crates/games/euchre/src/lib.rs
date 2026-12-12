//! Euchre game module (`euchre` v1).
//!
//! Implements the variant pinned in `docs/rules/euchre.md` and modeled
//! in `spec/Euchre.tla`: fixed opposite teams, a 24-card deck, deal
//! with upcard and kitty, two trump rounds, dealer pick-up and discard,
//! right and left bowers, going alone (and, with the flip on,
//! defending alone), and team scoring to a target.
//! The pure rules (bower ranking, trick strength, scoring) live in
//! [`rules`]; this module is the [`GameModule`] state machine over
//! them, one hand at a time.
//!
//! A hand is one deal through one scoring. The run layer
//! (`dekki-table`, #64) owns the match: it keeps the team scores,
//! rotates the dealer each hand, and deals that seat as the dealer
//! through [`GameModule::deal_with_dealer`] (#79);
//! [`rules::match_winner`] tells it when the match is over.

pub mod rules;

use dekki_rules_core::{
    Card, CardError, Dealt, Entropy, GameModule, HandCards, Rank, Seat, Suit, Transition, Zone,
    uniform_below,
};
use rules::{
    discard_value, effective_suit, is_left_bower, is_trump, legal_plays, next_seat, partner,
    score_hand, team_of, trick_winner,
};

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_euchre::crate_name(), "dekki-game-euchre");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-euchre"
}

/// The module: a unit struct; all state lives in [`State`] and
/// [`HandCards`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Euchre;

/// Variant options chosen with the game run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    /// Team points needed to win the match.
    pub target_score: u8,
    /// When the second trump round passes out, the dealer must name
    /// trump. When false, the hand is thrown in and redealt instead.
    ///
    /// Official default (confirmed Dec 6, 2026, #42); both behaviours
    /// are implemented, so flipping it is a one-line change — the
    /// session owner or leader flips it in the admin UI, between hands.
    pub stick_the_dealer: bool,
    /// Whether a defender may defend alone against a lone maker.
    /// Official default (confirmed Dec 6, 2026, #42): false — only the
    /// maker may go alone. When true, once the maker goes alone each
    /// defender in turn, clockwise from the maker, may defend alone;
    /// the first to accept plays alone and their partner sits out too,
    /// and a lone defender who euchres the maker scores 4. The session
    /// owner or leader flips it in the admin UI, between hands.
    pub allow_defend_alone: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            target_score: 10,
            stick_the_dealer: true,
            allow_defend_alone: false,
        }
    }
}

impl Config {
    /// Check the config before dealing.
    ///
    /// # Errors
    ///
    /// The target score is zero.
    pub const fn validate(self) -> Result<(), Error> {
        if self.target_score == 0 {
            return Err(Error::InvalidTargetScore);
        }
        Ok(())
    }
}

/// Which part of a hand the state machine is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// First trump round: order up the upcard's suit, or pass.
    BidRound1,
    /// Second trump round: name another suit, or pass.
    BidRound2,
    /// The dealer picked up the upcard and must discard one card.
    DealerDiscard,
    /// The maker decides whether to play alone.
    DeclareAlone,
    /// The maker went alone and the defend-alone flip is on: each
    /// defender in turn, clockwise from the maker, decides whether to
    /// defend alone.
    DeclareDefendAlone,
    /// Trick play.
    Play,
    /// Scored, or thrown in.
    Complete,
}

/// Per-hand game state. Cards live in [`HandCards`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// The variant options pinned for this hand.
    pub config: Config,
    /// The hand's dealer.
    pub dealer: Seat,
    /// The current phase.
    pub phase: Phase,
    /// The seat whose action the hand waits for.
    pub turn: Seat,
    /// The turned-up card.
    pub upcard: Card,
    /// Trump once named.
    pub trump: Option<Suit>,
    /// The seat that made trump.
    pub maker: Option<Seat>,
    /// The seat playing alone, if the maker went alone.
    pub alone: Option<Seat>,
    /// The defender playing alone against a lone maker, if one did.
    #[serde(default)]
    pub defender_alone: Option<Seat>,
    /// Tricks won per team this hand: index 0 is seats 1 and 3.
    pub tricks: [u8; 2],
    /// Cards played to the current trick, in play order.
    pub trick: Vec<(Seat, Card)>,
    /// The seat leading the current trick.
    pub trick_leader: Seat,
    /// Completed tricks this hand.
    pub tricks_played: u8,
    /// Team points from this hand once complete: `(team one, team two)`.
    pub points: Option<(u8, u8)>,
    /// The hand was thrown in (second round passed out, redeal).
    pub thrown_in: bool,
    /// Passes so far in the current bidding round, or defenders who
    /// declined to defend alone.
    pub passes: u8,
    /// The dealer must name trump: round 2 passed out with
    /// stick-the-dealer on.
    pub forced: bool,
}

impl State {
    /// Whether `seat` sits out this hand: the partner of a lone maker
    /// or of a lone defender (model `Out`).
    #[must_use]
    pub fn sits_out(&self, seat: Seat) -> bool {
        self.alone.is_some_and(|alone| partner(alone) == seat)
            || self
                .defender_alone
                .is_some_and(|lone| partner(lone) == seat)
    }

    /// How many cards a trick holds: one per playing seat — four, three
    /// when a maker plays alone, two when a defender also plays alone.
    #[must_use]
    pub fn trick_size(&self) -> usize {
        4 - usize::from(self.alone.is_some()) - usize::from(self.defender_alone.is_some())
    }

    /// The seat leading the first trick: left of the dealer, unless
    /// that seat sits out, in which case the next playing seat leads
    /// (model `FirstLeader`).
    #[must_use]
    pub fn first_leader(&self) -> Seat {
        let left = next_seat(self.dealer);
        if self.sits_out(left) {
            self.next_playing(left)
        } else {
            left
        }
    }

    /// The next playing seat clockwise from `seat`, skipping the seats
    /// that sit out (model `NextIn`). At most two seats sit out, so
    /// three steps always reach a player.
    #[must_use]
    pub fn next_playing(&self, seat: Seat) -> Seat {
        let mut next = next_seat(seat);
        for _ in 0..3 {
            if !self.sits_out(next) {
                return next;
            }
            next = next_seat(next);
        }
        next
    }
}

/// A player command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Round 1: accept the upcard's suit as trump.
    OrderUp,
    /// Pass in a trump round, or decline to go (or defend) alone.
    Pass,
    /// Round 2: name `0` as trump (never the upcard's suit).
    NameTrump(Suit),
    /// Dealer only: discard `0` after picking up the upcard.
    Discard(Card),
    /// The maker: play this hand without your partner. A defender
    /// facing a lone maker (defend-alone flip on): defend alone, your
    /// partner sits out too.
    GoAlone,
    /// Play `0` to the current trick.
    Play(Card),
}

/// A typed game event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A hand was dealt: `dealer` deals, `upcard` is turned up.
    Dealt {
        /// The hand's dealer.
        dealer: Seat,
        /// The turned-up card.
        upcard: Card,
    },
    /// `seat` ordered up the upcard's suit as trump.
    OrderedUp {
        /// The seat that ordered it up.
        seat: Seat,
        /// The trump suit (the upcard's suit).
        trump: Suit,
    },
    /// `seat` passed, or declined to go alone.
    Passed {
        /// The passing seat.
        seat: Seat,
    },
    /// `seat` named `suit` as trump in round 2.
    TrumpNamed {
        /// The seat that named trump.
        seat: Seat,
        /// The named suit.
        suit: Suit,
    },
    /// The dealer picked up the upcard.
    DealerPickedUp {
        /// The dealer.
        seat: Seat,
        /// The upcard.
        card: Card,
    },
    /// The dealer discarded after picking up.
    Discarded {
        /// The dealer.
        seat: Seat,
        /// The discarded card.
        card: Card,
    },
    /// The maker decided to play alone.
    WentAlone {
        /// The maker, playing alone.
        seat: Seat,
    },
    /// The maker declined to play alone.
    DeclinedAlone {
        /// The maker.
        seat: Seat,
    },
    /// A defender chose to defend alone against the lone maker.
    DefendedAlone {
        /// The defender, playing alone.
        seat: Seat,
    },
    /// A defender declined to defend alone.
    DeclinedDefendAlone {
        /// The defender.
        seat: Seat,
    },
    /// `seat` played `card` to the current trick.
    Played {
        /// The seat that played.
        seat: Seat,
        /// The card played.
        card: Card,
    },
    /// `winner` took the trick with `cards`.
    TrickWon {
        /// The trick winner.
        winner: Seat,
        /// The trick's cards, in play order.
        cards: Vec<Card>,
    },
    /// The hand scored.
    HandScored {
        /// The maker.
        maker: Seat,
        /// Tricks the makers took.
        maker_tricks: u8,
        /// Team points: `(team one, team two)`.
        points: (u8, u8),
    },
    /// The hand was thrown in: round 2 passed out with redeal on.
    ThrownIn,
}

/// Why a deal or an action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Euchre needs exactly four seats.
    #[error("euchre needs exactly four seats")]
    WrongSeatCount,
    /// The seat is not in this hand.
    #[error("seat {0:?} is not in this hand")]
    NotSeated(Seat),
    /// The target score must be at least 1.
    #[error("the target score must be at least 1")]
    InvalidTargetScore,
    /// It is not this seat's turn.
    #[error("it is not {0:?}'s turn")]
    NotYourTurn(Seat),
    /// That action is not legal now.
    #[error("that action is not legal now")]
    IllegalAction,
    /// A card operation failed.
    #[error(transparent)]
    Card(#[from] CardError),
}

/// A legal move with the explanation the UI shows for it
/// (`euchre.proto`, `EuchreLegalMove`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegalMove {
    /// The action.
    pub action: Action,
    /// Why this move is legal.
    pub explanation: String,
}

/// Bower flags for one card in a hand (`euchre.proto`,
/// `EuchreHandCard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandCardFlags {
    /// The jack of the suit of the same colour as trump.
    pub is_left_bower: bool,
    /// The card's effective suit is trump.
    pub counts_as_trump: bool,
}

/// Bower flags for `card` under `trump` (`None` while bidding).
#[must_use]
pub fn hand_card_flags(card: Card, trump: Option<Suit>) -> HandCardFlags {
    match trump {
        Some(trump) => HandCardFlags {
            is_left_bower: is_left_bower(card, trump),
            counts_as_trump: is_trump(card, trump),
        },
        None => HandCardFlags {
            is_left_bower: false,
            counts_as_trump: false,
        },
    }
}

impl Euchre {
    /// The dealer of the next hand: one seat clockwise.
    #[must_use]
    pub const fn next_dealer(dealer: Seat) -> Seat {
        next_seat(dealer)
    }

    /// Deal a hand with `dealer` dealing. The run layer calls this
    /// with its rotating dealer (through
    /// [`GameModule::deal_with_dealer`]); [`GameModule::deal`] with no
    /// dealer supplied draws one from entropy instead.
    ///
    /// # Errors
    ///
    /// The seat count is not four, or the config is invalid.
    pub fn deal_with_dealer(
        &self,
        config: &Config,
        seats: u8,
        dealer: Seat,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<State, Event>, Error> {
        config.validate()?;
        if seats != 4 || dealer.0 < 1 || dealer.0 > 4 {
            return Err(Error::WrongSeatCount);
        }
        let (mut cards, record) = HandCards::shuffle(&self.composition(config), entropy)?;
        // Five cards each, starting left of the dealer, then the
        // upcard face up, then three cards to the kitty.
        let mut seat = next_seat(dealer);
        for _ in 0..4 {
            for _ in 0..5 {
                cards.draw(Zone::Hand(seat))?;
            }
            seat = next_seat(seat);
        }
        let upcard = cards.draw(Zone::Public)?.card;
        for _ in 0..3 {
            cards.draw(Zone::Kitty)?;
        }
        let state = State {
            config: *config,
            dealer,
            phase: Phase::BidRound1,
            turn: next_seat(dealer),
            upcard,
            trump: None,
            maker: None,
            alone: None,
            defender_alone: None,
            tricks: [0, 0],
            trick: Vec::new(),
            trick_leader: next_seat(dealer),
            tricks_played: 0,
            points: None,
            thrown_in: false,
            passes: 0,
            forced: false,
        };
        Ok(Dealt {
            transition: Transition {
                state,
                cards,
                events: vec![Event::Dealt { dealer, upcard }],
            },
            record,
        })
    }

    /// The legal moves for `seat` with the explanation for each.
    #[must_use]
    pub fn legal_moves(&self, state: &State, cards: &HandCards, seat: Seat) -> Vec<LegalMove> {
        self.legal_actions(state, cards, seat)
            .into_iter()
            .map(|action| LegalMove {
                explanation: explain_action(state, action),
                action,
            })
            .collect()
    }
}

/// The explanation for one legal action, in UI copy.
fn explain_action(state: &State, action: Action) -> String {
    match action {
        Action::OrderUp => format!(
            "Order up: make {} (the upcard's suit) trump",
            suit_name(state.upcard.suit())
        ),
        Action::Pass => match state.phase {
            Phase::DeclareAlone | Phase::DeclareDefendAlone => "Play with your partner".to_string(),
            _ => "Pass: decline to make trump".to_string(),
        },
        Action::NameTrump(suit) => format!("Name {} as trump", suit_name(suit)),
        Action::Discard(card) => {
            format!("Discard {card}: you picked up the upcard and hold six cards")
        }
        Action::GoAlone => match state.phase {
            Phase::DeclareDefendAlone => {
                "Defend alone: your partner sits out and you play the maker one on one".to_string()
            }
            _ => "Go alone: play this hand without your partner".to_string(),
        },
        Action::Play(card) => {
            let Some(trump) = state.trump else {
                return format!("Play {card}");
            };
            if is_left_bower(card, trump) {
                format!("Play {card}: the left bower — it counts as trump")
            } else if card.rank() == Rank::Jack && card.suit() == trump {
                format!("Play {card}: the right bower, the highest trump")
            } else if let Some((_, led)) = state.trick.first() {
                let led = effective_suit(*led, trump);
                if effective_suit(card, trump) == led {
                    format!("Play {card}: it follows the led suit")
                } else {
                    format!(
                        "Play {card}: you hold no {}, so you may shed it",
                        suit_name(led)
                    )
                }
            } else if is_trump(card, trump) {
                format!("Play {card}: lead trump")
            } else {
                format!("Play {card}")
            }
        }
    }
}

fn suit_name(suit: Suit) -> &'static str {
    match suit {
        Suit::Clubs => "clubs",
        Suit::Diamonds => "diamonds",
        Suit::Hearts => "hearts",
        Suit::Spades => "spades",
    }
}

impl GameModule for Euchre {
    type Config = Config;
    type State = State;
    type Action = Action;
    type Event = Event;
    type Error = Error;

    const NAME: &'static str = "euchre";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        Card::euchre_deck()
    }

    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        // With no dealer supplied the dealer is drawn from entropy;
        // the run layer supplies its rotating dealer through the
        // trait's `deal_with_dealer` below.
        let dealer = Seat(u8::try_from(uniform_below(entropy, 4).unwrap_or(0) + 1).unwrap_or(1));
        self.deal_with_dealer(config, seats, dealer, entropy)
    }

    /// Deal with the run's rotating dealer (#79): bidding starts left
    /// of that seat, not left of an entropy draw. Euchre is score-only,
    /// so the starting stacks are ignored, as in the default
    /// `deal_with_stacks`.
    fn deal_with_dealer(
        &self,
        config: &Self::Config,
        seats: u8,
        stacks: &[u64],
        dealer: Seat,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        let _ = stacks;
        // The inherent four-argument deal; the trait method being
        // defined here is the five-argument one.
        Euchre::deal_with_dealer(self, config, seats, dealer, entropy)
    }

    fn legal_actions(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action> {
        if state.phase == Phase::Complete || seat != state.turn {
            return Vec::new();
        }
        match state.phase {
            Phase::BidRound1 => vec![Action::OrderUp, Action::Pass],
            Phase::BidRound2 => {
                let eligible: Vec<Suit> = Suit::ALL
                    .iter()
                    .copied()
                    .filter(|suit| *suit != state.upcard.suit())
                    .collect();
                let mut actions: Vec<Action> =
                    eligible.into_iter().map(Action::NameTrump).collect();
                if !state.forced {
                    actions.push(Action::Pass);
                }
                actions
            }
            Phase::DealerDiscard => {
                // The dealer holds five cards and the upcard on the
                // table: six to choose the discard from, including
                // discarding the upcard itself.
                let mut hand = cards.cards_in(Zone::Hand(seat));
                hand.push(state.upcard);
                hand.sort_by_key(|card| card.id());
                hand.dedup();
                hand.into_iter().map(Action::Discard).collect()
            }
            Phase::DeclareAlone | Phase::DeclareDefendAlone => vec![Action::GoAlone, Action::Pass],
            Phase::Play => {
                let Some(trump) = state.trump else {
                    return Vec::new();
                };
                let hand = cards.cards_in(Zone::Hand(seat));
                let led = state
                    .trick
                    .first()
                    .map(|(_, card)| effective_suit(*card, trump));
                legal_plays(&hand, led, trump)
                    .into_iter()
                    .map(Action::Play)
                    .collect()
            }
            Phase::Complete => Vec::new(),
        }
    }

    /// Pinned fallbacks (#75, #78): pass when bidding, or decline to
    /// go (or defend) alone; when the dealer must name trump, name the suit of
    /// their highest card; discard the lowest card by
    /// [`discard_value`] (plain low cards first, trump kept, bowers
    /// kept most); when playing, the lowest legal card by the same
    /// order.
    fn automatic_action(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Option<Self::Action> {
        let legal = self.legal_actions(state, cards, seat);
        if legal.is_empty() {
            return None;
        }
        match state.phase {
            Phase::BidRound1 => Some(Action::Pass),
            Phase::BidRound2 if state.forced => {
                let hand = cards.cards_in(Zone::Hand(seat));
                let mut best: Option<(Rank, Suit)> = None;
                for action in &legal {
                    if let Action::NameTrump(suit) = action {
                        let rank = hand
                            .iter()
                            .filter(|card| card.suit() == *suit)
                            .map(|card| card.rank())
                            .max();
                        if let Some(rank) = rank
                            && best.is_none_or(|(held, _)| rank > held)
                        {
                            best = Some((rank, *suit));
                        }
                    }
                }
                best.map(|(_, suit)| Action::NameTrump(suit)).or_else(|| {
                    legal
                        .into_iter()
                        .find(|a| matches!(a, Action::NameTrump(_)))
                })
            }
            Phase::BidRound2 => Some(Action::Pass),
            Phase::DeclareAlone | Phase::DeclareDefendAlone => Some(Action::Pass),
            Phase::DealerDiscard | Phase::Play => {
                let trump = state.trump;
                legal.into_iter().min_by_key(|action| match action {
                    Action::Discard(card) | Action::Play(card) => {
                        let value = trump.map_or(0, |t| discard_value(*card, t));
                        (value, card.id())
                    }
                    _ => (u8::MAX, u8::MAX),
                })
            }
            Phase::Complete => None,
        }
    }

    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        if seat.0 < 1 || seat.0 > 4 {
            return Err(Error::NotSeated(seat));
        }
        if seat != state.turn {
            return Err(Error::NotYourTurn(seat));
        }
        if !self.legal_actions(state, cards, seat).contains(action) {
            return Err(Error::IllegalAction);
        }
        let mut next = state.clone();
        let mut next_cards = cards.clone();
        let events = match (state.phase, action) {
            (Phase::BidRound1, Action::OrderUp) => {
                let trump = state.upcard.suit();
                next.trump = Some(trump);
                next.maker = Some(seat);
                next.phase = Phase::DealerDiscard;
                next.turn = state.dealer;
                next.passes = 0;
                vec![Event::OrderedUp { seat, trump }]
            }
            (Phase::BidRound1, Action::Pass) => {
                next.passes += 1;
                if next.passes == 4 {
                    next.phase = Phase::BidRound2;
                    next.turn = next_seat(state.dealer);
                    next.passes = 0;
                } else {
                    next.turn = next_seat(seat);
                }
                vec![Event::Passed { seat }]
            }
            (Phase::BidRound2, Action::NameTrump(suit)) => {
                next.trump = Some(*suit);
                next.maker = Some(seat);
                next.phase = Phase::DeclareAlone;
                next.turn = seat;
                next.passes = 0;
                next.forced = false;
                vec![Event::TrumpNamed { seat, suit: *suit }]
            }
            (Phase::BidRound2, Action::Pass) => {
                next.passes += 1;
                if next.passes == 4 {
                    if state.config.stick_the_dealer {
                        next.forced = true;
                        next.turn = state.dealer;
                        next.passes = 0;
                        vec![Event::Passed { seat }]
                    } else {
                        next.phase = Phase::Complete;
                        next.thrown_in = true;
                        vec![Event::Passed { seat }, Event::ThrownIn]
                    }
                } else {
                    next.turn = next_seat(seat);
                    vec![Event::Passed { seat }]
                }
            }
            (Phase::DealerDiscard, Action::Discard(card)) => {
                let upcard = state.upcard;
                next_cards.move_card(upcard, Zone::Public, Zone::Hand(state.dealer))?;
                next_cards.move_card(*card, Zone::Hand(state.dealer), Zone::Discard)?;
                next.phase = Phase::DeclareAlone;
                next.turn = state.maker.ok_or(Error::IllegalAction)?;
                vec![
                    Event::DealerPickedUp {
                        seat: state.dealer,
                        card: upcard,
                    },
                    Event::Discarded {
                        seat: state.dealer,
                        card: *card,
                    },
                ]
            }
            (Phase::DeclareAlone, Action::GoAlone) => {
                let maker = state.maker.ok_or(Error::IllegalAction)?;
                next.alone = Some(maker);
                if state.config.allow_defend_alone {
                    // Each defender in turn, clockwise from the maker,
                    // may defend alone (model `GoAlone` with defendOn).
                    next.phase = Phase::DeclareDefendAlone;
                    next.turn = next_seat(maker);
                    next.passes = 0;
                } else {
                    next.phase = Phase::Play;
                    next.trick_leader = next.first_leader();
                    next.turn = next.trick_leader;
                }
                vec![Event::WentAlone { seat: maker }]
            }
            (Phase::DeclareDefendAlone, Action::GoAlone) => {
                next.defender_alone = Some(seat);
                next.phase = Phase::Play;
                next.passes = 0;
                next.trick_leader = next.first_leader();
                next.turn = next.trick_leader;
                vec![Event::DefendedAlone { seat }]
            }
            (Phase::DeclareDefendAlone, Action::Pass) => {
                next.passes += 1;
                if next.passes == 2 {
                    next.phase = Phase::Play;
                    next.passes = 0;
                    next.trick_leader = next.first_leader();
                    next.turn = next.trick_leader;
                } else {
                    next.turn = partner(seat);
                }
                vec![Event::DeclinedDefendAlone { seat }]
            }
            (Phase::DeclareAlone, Action::Pass) => {
                let maker = state.maker.ok_or(Error::IllegalAction)?;
                next.phase = Phase::Play;
                next.trick_leader = next.first_leader();
                next.turn = next.trick_leader;
                vec![Event::DeclinedAlone { seat: maker }]
            }
            (Phase::Play, Action::Play(card)) => {
                let trump = state.trump.ok_or(Error::IllegalAction)?;
                next_cards.move_card(*card, Zone::Hand(seat), Zone::Trick)?;
                next.trick.push((seat, *card));
                let mut events = vec![Event::Played { seat, card: *card }];
                if next.trick.len() == next.trick_size() {
                    let winner = trick_winner(&next.trick, trump);
                    let trick_cards: Vec<Card> = next.trick.iter().map(|(_, card)| *card).collect();
                    for trick_card in &trick_cards {
                        next_cards.move_card(*trick_card, Zone::Trick, Zone::Discard)?;
                    }
                    next.tricks[team_of(winner).index()] += 1;
                    next.tricks_played += 1;
                    next.trick.clear();
                    events.push(Event::TrickWon {
                        winner,
                        cards: trick_cards,
                    });
                    if next.tricks_played == 5 {
                        let maker = state.maker.ok_or(Error::IllegalAction)?;
                        let maker_tricks = next.tricks[team_of(maker).index()];
                        let points = score_hand(
                            team_of(maker),
                            maker_tricks,
                            next.alone.is_some(),
                            next.defender_alone.is_some(),
                        );
                        next.points = Some(points);
                        next.phase = Phase::Complete;
                        events.push(Event::HandScored {
                            maker,
                            maker_tricks,
                            points,
                        });
                    } else {
                        next.trick_leader = winner;
                        next.turn = winner;
                    }
                } else {
                    next.turn = next.next_playing(seat);
                }
                events
            }
            _ => return Err(Error::IllegalAction),
        };
        Ok(Transition {
            state: next,
            cards: next_cards,
            events,
        })
    }

    fn is_complete(&self, state: &Self::State) -> bool {
        state.phase == Phase::Complete
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::DeterministicEntropy;

    fn dealt_with_dealer(seed: u64, dealer: Seat) -> (State, HandCards) {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Euchre
            .deal_with_dealer(&Config::default(), 4, dealer, &mut entropy)
            .expect("four-seat deal");
        (dealt.transition.state, dealt.transition.cards)
    }

    fn dealt(seed: u64) -> (State, HandCards) {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Euchre
            .deal(&Config::default(), 4, &mut entropy)
            .expect("four-seat deal");
        (dealt.transition.state, dealt.transition.cards)
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-euchre");
    }

    #[test]
    fn deal_gives_five_cards_an_upcard_and_a_kitty() {
        let (state, cards) = dealt(7);
        assert_eq!(state.phase, Phase::BidRound1);
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert_eq!(cards.cards_in(Zone::Hand(seat)).len(), 5);
        }
        assert_eq!(cards.cards_in(Zone::Public).len(), 1);
        assert_eq!(cards.cards_in(Zone::Public)[0], state.upcard);
        assert_eq!(cards.cards_in(Zone::Kitty).len(), 3);
        assert_eq!(cards.drawn(), 24);
        assert_eq!(state.turn, next_seat(state.dealer));
    }

    #[test]
    fn deal_rejects_other_seat_counts_and_bad_configs() {
        let mut entropy = DeterministicEntropy::new(1);
        assert_eq!(
            Euchre
                .deal(&Config::default(), 3, &mut entropy)
                .unwrap_err(),
            Error::WrongSeatCount
        );
        let bad = Config {
            target_score: 0,
            ..Config::default()
        };
        assert_eq!(
            Euchre
                .deal_with_dealer(&bad, 4, Seat(1), &mut entropy)
                .unwrap_err(),
            Error::InvalidTargetScore
        );
        let defend_alone = Config {
            allow_defend_alone: true,
            ..Config::default()
        };
        assert!(
            Euchre
                .deal_with_dealer(&defend_alone, 4, Seat(1), &mut entropy)
                .is_ok(),
            "the defend-alone flip deals like any other config"
        );
    }

    #[test]
    fn trait_deal_with_dealer_pins_the_run_dealer() {
        // #79 service-flow wiring: the trait path the table flow's Deal
        // step calls deals the run's rotating dealer, ignoring the
        // chip stacks a score-only game does not use.
        let mut entropy = DeterministicEntropy::new(13);
        let dealt = GameModule::deal_with_dealer(
            &Euchre,
            &Config::default(),
            4,
            &[200, 200, 200, 200],
            Seat(3),
            &mut entropy,
        )
        .expect("deal with dealer");
        let state = dealt.transition.state;
        assert_eq!(state.dealer, Seat(3));
        assert_eq!(state.turn, Seat(4), "bidding starts left of the dealer");
        // A dealer outside the four seats refuses.
        assert_eq!(
            GameModule::deal_with_dealer(
                &Euchre,
                &Config::default(),
                4,
                &[200, 200, 200, 200],
                Seat(5),
                &mut entropy,
            )
            .unwrap_err(),
            Error::WrongSeatCount
        );
    }

    #[test]
    fn only_the_turn_seat_may_act() {
        let (state, cards) = dealt(3);
        let other = next_seat(next_seat(state.turn));
        assert!(Euchre.legal_actions(&state, &cards, other).is_empty());
        assert_eq!(
            Euchre.apply(&state, &cards, other, &Action::Pass),
            Err(Error::NotYourTurn(other))
        );
    }

    #[test]
    fn order_up_moves_to_the_dealer_discard() {
        let (state, cards) = dealt_with_dealer(11, Seat(4));
        assert_eq!(state.turn, Seat(1));
        let t = Euchre
            .apply(&state, &cards, Seat(1), &Action::OrderUp)
            .expect("seat 1 orders up");
        assert_eq!(t.state.phase, Phase::DealerDiscard);
        assert_eq!(t.state.trump, Some(state.upcard.suit()));
        assert_eq!(t.state.maker, Some(Seat(1)));
        assert_eq!(t.state.turn, Seat(4));
        assert_eq!(
            t.events,
            vec![Event::OrderedUp {
                seat: Seat(1),
                trump: state.upcard.suit(),
            }]
        );
        // The dealer discards one of six (five in hand plus the upcard).
        assert_eq!(Euchre.legal_actions(&t.state, &t.cards, Seat(4)).len(), 6);
        let Action::Discard(discard) = Euchre.legal_actions(&t.state, &t.cards, Seat(4))[0] else {
            unreachable!()
        };
        let t2 = Euchre
            .apply(&t.state, &t.cards, Seat(4), &Action::Discard(discard))
            .expect("dealer discards");
        assert_eq!(t2.state.phase, Phase::DeclareAlone);
        assert_eq!(t2.state.turn, Seat(1));
        assert_eq!(t2.cards.cards_in(Zone::Hand(Seat(4))).len(), 5);
        assert_eq!(t2.cards.cards_in(Zone::Discard).len(), 1);
    }

    /// Deal with dealer 4 under `config`, seat 1 orders up, the dealer
    /// discards, and the maker (seat 1) goes alone.
    fn maker_alone(config: &Config) -> Transition<State, Event> {
        let mut entropy = DeterministicEntropy::new(11);
        let dealt = Euchre
            .deal_with_dealer(config, 4, Seat(4), &mut entropy)
            .expect("four-seat deal");
        let (state, cards) = (dealt.transition.state, dealt.transition.cards);
        let t = Euchre
            .apply(&state, &cards, Seat(1), &Action::OrderUp)
            .expect("seat 1 orders up");
        let Action::Discard(discard) = Euchre.legal_actions(&t.state, &t.cards, Seat(4))[0] else {
            unreachable!()
        };
        let t = Euchre
            .apply(&t.state, &t.cards, Seat(4), &Action::Discard(discard))
            .expect("dealer discards");
        Euchre
            .apply(&t.state, &t.cards, Seat(1), &Action::GoAlone)
            .expect("maker goes alone")
    }

    fn defend_config() -> Config {
        Config {
            allow_defend_alone: true,
            ..Config::default()
        }
    }

    #[test]
    fn with_the_flip_off_a_lone_maker_goes_straight_to_play() {
        let t = maker_alone(&Config::default());
        assert_eq!(t.state.phase, Phase::Play);
        assert_eq!(t.state.defender_alone, None);
        // Seat 3 sits out; left of the dealer (seat 4) is the maker at
        // seat 1, who leads.
        assert_eq!(t.state.turn, Seat(1));
        assert_eq!(t.state.trick_size(), 3);
    }

    #[test]
    fn defenders_are_asked_in_turn_clockwise_from_the_maker() {
        let t = maker_alone(&defend_config());
        assert_eq!(t.state.phase, Phase::DeclareDefendAlone);
        assert_eq!(t.state.turn, Seat(2));
        assert_eq!(t.events, vec![Event::WentAlone { seat: Seat(1) }]);
        assert_eq!(
            Euchre.legal_actions(&t.state, &t.cards, Seat(2)),
            vec![Action::GoAlone, Action::Pass]
        );
        assert!(Euchre.legal_actions(&t.state, &t.cards, Seat(4)).is_empty());
        assert_eq!(
            Euchre.automatic_action(&t.state, &t.cards, Seat(2)),
            Some(Action::Pass),
            "a timeout declines to defend alone"
        );
        let moves = Euchre.legal_moves(&t.state, &t.cards, Seat(2));
        assert!(moves[0].explanation.starts_with("Defend alone"));
        assert_eq!(moves[1].explanation, "Play with your partner");

        let t2 = Euchre
            .apply(&t.state, &t.cards, Seat(2), &Action::Pass)
            .expect("seat 2 declines");
        assert_eq!(t2.state.phase, Phase::DeclareDefendAlone);
        assert_eq!(t2.state.turn, Seat(4));
        assert_eq!(
            t2.events,
            vec![Event::DeclinedDefendAlone { seat: Seat(2) }]
        );

        let t3 = Euchre
            .apply(&t2.state, &t2.cards, Seat(4), &Action::Pass)
            .expect("seat 4 declines");
        assert_eq!(t3.state.phase, Phase::Play);
        assert_eq!(t3.state.defender_alone, None);
        assert_eq!(t3.state.trick_size(), 3);
        assert_eq!(t3.state.turn, Seat(1));
        assert_eq!(t3.state.passes, 0);
    }

    #[test]
    fn a_lone_defender_plays_the_maker_one_on_one() {
        let t = maker_alone(&defend_config());
        let t2 = Euchre
            .apply(&t.state, &t.cards, Seat(2), &Action::Pass)
            .expect("seat 2 declines");
        let t3 = Euchre
            .apply(&t2.state, &t2.cards, Seat(4), &Action::GoAlone)
            .expect("seat 4 defends alone");
        assert_eq!(t3.events, vec![Event::DefendedAlone { seat: Seat(4) }]);
        assert_eq!(t3.state.phase, Phase::Play);
        assert_eq!(t3.state.defender_alone, Some(Seat(4)));
        assert!(t3.state.sits_out(Seat(3)));
        assert!(t3.state.sits_out(Seat(2)));
        assert!(!t3.state.sits_out(Seat(1)));
        assert!(!t3.state.sits_out(Seat(4)));
        assert_eq!(t3.state.trick_size(), 2);
        // Left of the dealer (seat 4) is seat 1, the lone maker.
        assert_eq!(t3.state.first_leader(), Seat(1));
        assert_eq!(t3.state.next_playing(Seat(1)), Seat(4));
        assert_eq!(t3.state.next_playing(Seat(4)), Seat(1));

        // Play the hand out: only seats 1 and 4 ever act, and the
        // score follows the lone-defender table.
        let (mut state, mut cards) = (t3.state, t3.cards);
        while state.phase != Phase::Complete {
            assert!(state.turn == Seat(1) || state.turn == Seat(4));
            let action = Euchre
                .automatic_action(&state, &cards, state.turn)
                .expect("a legal play");
            let next = Euchre
                .apply(&state, &cards, state.turn, &action)
                .expect("legal play applies");
            state = next.state;
            cards = next.cards;
        }
        assert_eq!(cards.cards_in(Zone::Hand(Seat(2))).len(), 5);
        assert_eq!(cards.cards_in(Zone::Hand(Seat(3))).len(), 5);
        let maker_tricks = state.tricks[0];
        assert_eq!(
            state.points,
            Some(score_hand(rules::Team::One, maker_tricks, true, true))
        );
    }

    #[test]
    fn the_first_defender_to_accept_ends_the_question() {
        let t = maker_alone(&defend_config());
        let t2 = Euchre
            .apply(&t.state, &t.cards, Seat(2), &Action::GoAlone)
            .expect("seat 2 defends alone");
        assert_eq!(t2.state.defender_alone, Some(Seat(2)));
        assert_eq!(t2.state.phase, Phase::Play);
        // Seats 3 and 4 sit out; seat 1 leads (left of dealer 4).
        assert_eq!(t2.state.turn, Seat(1));
        assert!(
            Euchre
                .legal_actions(&t2.state, &t2.cards, Seat(4))
                .is_empty()
        );
    }

    #[test]
    fn states_saved_before_the_flip_existed_still_load() {
        let (state, _) = dealt(5);
        let mut json = serde_json::to_value(&state).expect("serializes");
        json.as_object_mut()
            .expect("an object")
            .remove("defender_alone");
        let loaded: State = serde_json::from_value(json).expect("loads");
        assert_eq!(loaded, state);
    }
}
