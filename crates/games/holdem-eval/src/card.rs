//! Compact card, rank, suit, and error types for Texas Hold'em evaluation.

use core::fmt;
use core::str::FromStr;

/// Standard playing-card rank, ordered from Two (lowest) to Ace (highest).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
    Two = 0,
    Three = 1,
    Four = 2,
    Five = 3,
    Six = 4,
    Seven = 5,
    Eight = 6,
    Nine = 7,
    Ten = 8,
    Jack = 9,
    Queen = 10,
    King = 11,
    Ace = 12,
}

impl Rank {
    /// All 13 ranks in ascending order (`Two` through `Ace`).
    pub const ALL: [Self; 13] = [
        Self::Two,
        Self::Three,
        Self::Four,
        Self::Five,
        Self::Six,
        Self::Seven,
        Self::Eight,
        Self::Nine,
        Self::Ten,
        Self::Jack,
        Self::Queen,
        Self::King,
        Self::Ace,
    ];

    /// Converts an index in `0..13` (`0 = Two`, `12 = Ace`) to a [`Rank`].
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::Two),
            1 => Some(Self::Three),
            2 => Some(Self::Four),
            3 => Some(Self::Five),
            4 => Some(Self::Six),
            5 => Some(Self::Seven),
            6 => Some(Self::Eight),
            7 => Some(Self::Nine),
            8 => Some(Self::Ten),
            9 => Some(Self::Jack),
            10 => Some(Self::Queen),
            11 => Some(Self::King),
            12 => Some(Self::Ace),
            _ => None,
        }
    }

    /// Returns the zero-based rank index (`0 = Two`, `12 = Ace`).
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Returns the 13-bit mask with only this rank's bit set.
    #[must_use]
    pub const fn bit(self) -> u16 {
        1u16 << (self as u8)
    }

    /// Parses a single-character rank (`2`–`9`, `T`/`t`, `J`/`j`, `Q`/`q`, `K`/`k`, `A`/`a`).
    #[must_use]
    pub const fn from_char(c: char) -> Option<Self> {
        match c {
            '2' => Some(Self::Two),
            '3' => Some(Self::Three),
            '4' => Some(Self::Four),
            '5' => Some(Self::Five),
            '6' => Some(Self::Six),
            '7' => Some(Self::Seven),
            '8' => Some(Self::Eight),
            '9' => Some(Self::Nine),
            'T' | 't' => Some(Self::Ten),
            'J' | 'j' => Some(Self::Jack),
            'Q' | 'q' => Some(Self::Queen),
            'K' | 'k' => Some(Self::King),
            'A' | 'a' => Some(Self::Ace),
            _ => None,
        }
    }

    /// Returns the canonical uppercase character for this rank.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Two => '2',
            Self::Three => '3',
            Self::Four => '4',
            Self::Five => '5',
            Self::Six => '6',
            Self::Seven => '7',
            Self::Eight => '8',
            Self::Nine => '9',
            Self::Ten => 'T',
            Self::Jack => 'J',
            Self::Queen => 'Q',
            Self::King => 'K',
            Self::Ace => 'A',
        }
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Two => "2",
            Self::Three => "3",
            Self::Four => "4",
            Self::Five => "5",
            Self::Six => "6",
            Self::Seven => "7",
            Self::Eight => "8",
            Self::Nine => "9",
            Self::Ten => "T",
            Self::Jack => "J",
            Self::Queen => "Q",
            Self::King => "K",
            Self::Ace => "A",
        })
    }
}

/// Standard playing-card suit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Suit {
    Clubs = 0,
    Diamonds = 1,
    Hearts = 2,
    Spades = 3,
}

impl Suit {
    /// All four suits in index order (`Clubs`, `Diamonds`, `Hearts`, `Spades`).
    pub const ALL: [Self; 4] = [Self::Clubs, Self::Diamonds, Self::Hearts, Self::Spades];

    /// Converts an index in `0..4` to a [`Suit`].
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::Clubs),
            1 => Some(Self::Diamonds),
            2 => Some(Self::Hearts),
            3 => Some(Self::Spades),
            _ => None,
        }
    }

    /// Returns the zero-based suit index (`0..4`).
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Parses a single-character suit (`c`/`C`, `d`/`D`, `h`/`H`, `s`/`S`).
    #[must_use]
    pub const fn from_char(c: char) -> Option<Self> {
        match c {
            'c' | 'C' => Some(Self::Clubs),
            'd' | 'D' => Some(Self::Diamonds),
            'h' | 'H' => Some(Self::Hearts),
            's' | 'S' => Some(Self::Spades),
            _ => None,
        }
    }

    /// Returns the canonical lowercase character for this suit.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Clubs => 'c',
            Self::Diamonds => 'd',
            Self::Hearts => 'h',
            Self::Spades => 's',
        }
    }
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Clubs => "c",
            Self::Diamonds => "d",
            Self::Hearts => "h",
            Self::Spades => "s",
        })
    }
}

/// A single playing card from a standard 52-card deck, encoded compactly in one byte (`0..52`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card(u8);

impl Card {
    /// Creates a [`Card`] from a [`Rank`] and [`Suit`].
    #[must_use]
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Self((suit as u8) * 13 + (rank as u8))
    }

    /// Creates a [`Card`] from a deck index in `0..52`.
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Self> {
        if index < 52 { Some(Self(index)) } else { None }
    }

    /// Returns the deck index in `0..52`.
    #[must_use]
    pub const fn index(self) -> u8 {
        self.0
    }

    /// Returns the card's [`Rank`].
    #[must_use]
    pub const fn rank(self) -> Rank {
        match Rank::from_index(self.0 % 13) {
            Some(r) => r,
            None => unreachable!(),
        }
    }

    /// Returns the card's [`Suit`].
    #[must_use]
    pub const fn suit(self) -> Suit {
        match Suit::from_index(self.0 / 13) {
            Some(s) => s,
            None => unreachable!(),
        }
    }

    /// Returns the card's rank index (`0..13`).
    #[inline]
    pub(crate) const fn rank_index(self) -> u8 {
        self.0 % 13
    }

    /// Returns the card's suit index (`0..4`).
    #[inline]
    pub(crate) const fn suit_index(self) -> usize {
        (self.0 / 13) as usize
    }

    /// Parses a two-character card string such as `"As"`, `"Td"`, or `"2c"`.
    ///
    /// # Errors
    ///
    /// Returns [`EvalError::InvalidCardString`] if `s` is not a valid two-character card.
    pub fn parse(s: &str) -> Result<Self, EvalError> {
        let mut chars = s.chars();
        let (Some(r), Some(su), None) = (chars.next(), chars.next(), chars.next()) else {
            return Err(EvalError::InvalidCardString);
        };
        let (Some(rank), Some(suit)) = (Rank::from_char(r), Suit::from_char(su)) else {
            return Err(EvalError::InvalidCardString);
        };
        Ok(Self::new(rank, suit))
    }
}

impl FromStr for Card {
    type Err = EvalError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank(), self.suit())
    }
}

/// Errors returned by hand evaluation or card parsing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    /// Expected between 5 and 7 cards inclusive, received another count.
    InvalidCardCount(usize),
    /// The input contained the same card more than once.
    DuplicateCard(Card),
    /// The input string could not be parsed as a valid two-character card.
    InvalidCardString,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCardCount(n) => {
                write!(f, "expected 5 to 7 cards for evaluation, got {n}")
            }
            Self::DuplicateCard(card) => {
                write!(f, "duplicate card in hand: {card}")
            }
            Self::InvalidCardString => {
                write!(f, "invalid card string")
            }
        }
    }
}

impl std::error::Error for EvalError {}
