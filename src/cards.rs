//! Karty a balíček.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

    pub fn symbol(self) -> char {
        match self {
            Suit::Spades => '♠',
            Suit::Hearts => '♥',
            Suit::Diamonds => '♦',
            Suit::Clubs => '♣',
        }
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Hearts | Suit::Diamonds)
    }
}

/// `rank` je 2..=14, kde 11 = J, 12 = Q, 13 = K, 14 = A.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Card {
    pub rank: u8,
    pub suit: Suit,
}

impl Card {
    pub fn new(rank: u8, suit: Suit) -> Self {
        Card { rank, suit }
    }

    /// Pořadí karty v balíčku, 0..52.
    pub fn index(self) -> usize {
        (self.rank as usize - 2) * 4 + self.suit as usize
    }

    pub fn from_index(i: usize) -> Self {
        Card::new((i / 4) as u8 + 2, Suit::ALL[i % 4])
    }

    pub fn rank_str(self) -> &'static str {
        const NAMES: [&str; 13] = [
            "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A",
        ];
        NAMES[self.rank as usize - 2]
    }
}

pub fn shuffled_deck(rng: &mut StdRng) -> Vec<Card> {
    let mut deck: Vec<Card> = (0..52).map(Card::from_index).collect();
    deck.shuffle(rng);
    deck
}
