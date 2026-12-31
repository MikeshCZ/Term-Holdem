//! Vyhodnocení pokerových kombinací.

use crate::cards::Card;
use crate::lang::{Lang, Text};

/// Síla kombinace: kategorie v horních bitech, pod ní pět rozhodujících hodnot.
/// Vyšší číslo vždy poráží nižší, rovnost znamená dělený pot.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Score(u32);

const HIGH: u32 = 0;
const PAIR: u32 = 1;
const TWO_PAIR: u32 = 2;
const TRIPS: u32 = 3;
const STRAIGHT: u32 = 4;
const FLUSH: u32 = 5;
const FULL_HOUSE: u32 = 6;
const QUADS: u32 = 7;
const STRAIGHT_FLUSH: u32 = 8;

const SINGULAR: [Text; 13] = [
    ("dvojka", "two"),
    ("trojka", "three"),
    ("čtyřka", "four"),
    ("pětka", "five"),
    ("šestka", "six"),
    ("sedma", "seven"),
    ("osma", "eight"),
    ("devítka", "nine"),
    ("desítka", "ten"),
    ("kluk", "jack"),
    ("dáma", "queen"),
    ("král", "king"),
    ("eso", "ace"),
];
const PLURAL: [Text; 13] = [
    ("dvojky", "twos"),
    ("trojky", "threes"),
    ("čtyřky", "fours"),
    ("pětky", "fives"),
    ("šestky", "sixes"),
    ("sedmičky", "sevens"),
    ("osmičky", "eights"),
    ("devítky", "nines"),
    ("desítky", "tens"),
    ("kluci", "jacks"),
    ("dámy", "queens"),
    ("králové", "kings"),
    ("esa", "aces"),
];
/// Druhý pád („pár dam“), angličtina si vystačí s množným číslem.
const GENITIVE: [&str; 13] = [
    "dvojek", "trojek", "čtyřek", "pětek", "šestek", "sedmiček", "osmiček", "devítek", "desítek",
    "kluků", "dam", "králů", "es",
];

/// Kombinace vyložená na konci hry, připravená k popsání v kterémkoliv jazyce.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shown {
    score: Score,
    /// Místa vysokých karet, které rozhodly proti stejné kombinaci.
    deciding: Vec<usize>,
}

impl Shown {
    /// Podrobný popis; rozhodla-li až vysoká karta, tak i s její hodnotou.
    pub fn text(&self, lang: Lang) -> String {
        let detail = self.score.detail(lang);
        if self.deciding.is_empty() {
            return detail;
        }
        let ranks: Vec<&str> =
            self.deciding.iter().map(|&i| lang.of(SINGULAR[self.score.rank_at(i) - 2])).collect();
        let what = if matches!(self.score.category(), HIGH | FLUSH) {
            lang.tr("další", "next")
        } else {
            lang.tr("vysoká karta", "kicker")
        };
        format!("{detail}, {what} {}", ranks.join(", "))
    }
}

impl Score {
    fn new(category: u32, ranks: &[u8]) -> Self {
        let mut v = category;
        for i in 0..5 {
            v = v << 4 | ranks.get(i).copied().unwrap_or(0) as u32;
        }
        Score(v)
    }

    fn category(self) -> u32 {
        self.0 >> 20
    }

    /// Rozhodující hodnota na `i`-tém místě (0 = nejdůležitější).
    fn rank_at(self, i: usize) -> usize {
        (self.0 >> (16 - 4 * i) & 0xf) as usize
    }

    /// Kolik prvních hodnot popisuje samotnou kombinaci; zbytek jsou vysoké karty.
    fn made_len(self) -> usize {
        match self.category() {
            TWO_PAIR | FULL_HOUSE => 2,
            _ => 1,
        }
    }

    /// Porovná kombinaci s ostatními vyloženými a zjistí, které vysoké karty
    /// rozhodly mezi těmi stejnými.
    pub fn among(self, all: &[Score]) -> Shown {
        let made = self.made_len();
        let mut deciding: Vec<usize> = all
            .iter()
            .filter(|o| o.category() == self.category())
            .filter_map(|o| (0..5).find(|&i| o.rank_at(i) != self.rank_at(i)))
            .filter(|&i| i >= made)
            .collect();
        deciding.sort_unstable();
        deciding.dedup();
        Shown { score: self, deciding }
    }

    /// Popis včetně hodnot, např. „Dva páry: dámy a desítky“.
    pub fn detail(self, lang: Lang) -> String {
        let r = |i: usize| self.rank_at(i).saturating_sub(2);
        let short = self.describe(lang);
        match self.category() {
            TWO_PAIR => {
                let (a, b) = (lang.of(PLURAL[r(0)]), lang.of(PLURAL[r(1)]));
                format!("{short}: {a} {} {b}", lang.tr("a", "and"))
            }
            FULL_HOUSE => match lang {
                Lang::Cs => {
                    format!("{short}: trojice {} a pár {}", GENITIVE[r(0)], GENITIVE[r(1)])
                }
                Lang::En => format!("{short}: {} over {}", PLURAL[r(0)].1, PLURAL[r(1)].1),
            },
            STRAIGHT | FLUSH | STRAIGHT_FLUSH if !self.is_royal() => {
                let top = SINGULAR[r(0)];
                lang.tr(format!("{short}, nejvyšší {}", top.0), format!("{short}, {}-high", top.1))
            }
            _ => short,
        }
    }

    fn is_royal(self) -> bool {
        self.category() == STRAIGHT_FLUSH && self.rank_at(0) == 14
    }

    /// Krátký popis, např. „Pár dam“.
    pub fn describe(self, lang: Lang) -> String {
        let r = self.rank_at(0).saturating_sub(2);
        // „Pár dam“, ale „Three queens“.
        let of_kind = |cs: &str, en: &str| {
            lang.tr(format!("{cs} {}", GENITIVE[r]), format!("{en} {}", PLURAL[r].1))
        };
        match self.category() {
            HIGH => format!("{}: {}", lang.tr("Vysoká karta", "High card"), lang.of(SINGULAR[r])),
            PAIR => of_kind("Pár", "Pair of"),
            TWO_PAIR => lang.tr("Dva páry", "Two pair").into(),
            TRIPS => of_kind("Trojice", "Three"),
            STRAIGHT => lang.tr("Postupka", "Straight").into(),
            FLUSH => lang.tr("Barva", "Flush").into(),
            FULL_HOUSE => "Full house".into(),
            QUADS => of_kind("Čtveřice", "Four"),
            _ if self.is_royal() => lang.tr("Královská postupka", "Royal flush").into(),
            _ => lang.tr("Čistá postupka", "Straight flush").into(),
        }
    }
}

/// Nejvyšší karta postupky v bitové masce hodnot (bit `r` = hodnota `r`).
fn straight_high(mask: u16) -> Option<u8> {
    let mask = mask | (mask >> 14 & 1) << 1; // eso i jako jednička
    (5..=14).rev().find(|h| mask >> (h - 4) & 0x1f == 0x1f)
}

/// Nejvyšších `n` hodnot z masky.
fn top_ranks(mask: u16, n: usize) -> impl Iterator<Item = u8> {
    (2..=14).rev().filter(move |r| mask >> r & 1 == 1).take(n)
}

/// Ohodnotí nejlepší pětici z 2 až 7 karet.
pub fn evaluate(cards: &[Card]) -> Score {
    let mut counts = [0u8; 15];
    let mut suits = [0u16; 4];
    for c in cards {
        counts[c.rank as usize] += 1;
        suits[c.suit as usize] |= 1 << c.rank;
    }
    let all = suits.iter().fold(0, |a, b| a | b);

    let flush = suits.iter().copied().find(|m| m.count_ones() >= 5);
    if let Some(high) = flush.and_then(straight_high) {
        return Score::new(STRAIGHT_FLUSH, &[high]);
    }

    let mut quads = 0u8;
    let mut trips = [0u8; 2];
    let mut pairs = [0u8; 3];
    let (mut nt, mut np) = (0, 0);
    for r in (2..=14u8).rev() {
        match counts[r as usize] {
            4 => quads = r,
            3 => {
                trips[nt] = r;
                nt += 1;
            }
            2 => {
                pairs[np] = r;
                np += 1;
            }
            _ => {}
        }
    }

    let with_kickers = |category: u32, made: &[u8], n: usize| {
        let mask = made.iter().fold(all, |m, r| m & !(1 << r));
        let mut ranks = [0u8; 5];
        ranks[..made.len()].copy_from_slice(made);
        for (slot, r) in ranks[made.len()..].iter_mut().zip(top_ranks(mask, n)) {
            *slot = r;
        }
        Score::new(category, &ranks)
    };

    if quads > 0 {
        return with_kickers(QUADS, &[quads], 1);
    }
    if nt > 0 && (nt > 1 || np > 0) {
        return Score::new(FULL_HOUSE, &[trips[0], trips[1].max(pairs[0])]);
    }
    if let Some(mask) = flush {
        return with_kickers_from(mask);
    }
    if let Some(high) = straight_high(all) {
        return Score::new(STRAIGHT, &[high]);
    }
    if nt > 0 {
        return with_kickers(TRIPS, &trips[..1], 2);
    }
    if np > 1 {
        return with_kickers(TWO_PAIR, &pairs[..2], 1);
    }
    if np == 1 {
        return with_kickers(PAIR, &pairs[..1], 3);
    }
    with_kickers(HIGH, &[], 5)
}

fn with_kickers_from(mask: u16) -> Score {
    let mut ranks = [0u8; 5];
    for (slot, r) in ranks.iter_mut().zip(top_ranks(mask, 5)) {
        *slot = r;
    }
    Score::new(FLUSH, &ranks)
}

/// Konkrétní pětice, která tvoří nejlepší kombinaci (pro zvýraznění na stole).
pub fn best_five(cards: &[Card]) -> Vec<Card> {
    let target = evaluate(cards);
    (0u32..1 << cards.len())
        .filter(|m| m.count_ones() == 5)
        .map(|m| {
            (0..cards.len())
                .filter(|i| m >> i & 1 == 1)
                .map(|i| cards[i])
                .collect::<Vec<_>>()
        })
        .find(|five| evaluate(five) == target)
        .unwrap_or_else(|| cards.to_vec())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::cards::Suit;

    /// „As Kd 10h“ → karty.
    pub fn cards(s: &str) -> Vec<Card> {
        s.split_whitespace()
            .map(|t| {
                let (rank, suit) = t.split_at(t.len() - 1);
                let rank = match rank {
                    "J" => 11,
                    "Q" => 12,
                    "K" => 13,
                    "A" => 14,
                    n => n.parse().unwrap(),
                };
                let suit = match suit {
                    "s" => Suit::Spades,
                    "h" => Suit::Hearts,
                    "d" => Suit::Diamonds,
                    _ => Suit::Clubs,
                };
                Card::new(rank, suit)
            })
            .collect()
    }

    fn eval(s: &str) -> Score {
        evaluate(&cards(s))
    }

    #[test]
    fn categories_are_ordered() {
        let hands = [
            "As Kd 9h 7c 5s 3d 2h",
            "As Ad 9h 7c 5s 3d 2h",
            "As Ad 9h 9c 5s 3d 2h",
            "As Ad Ah 9c 5s 3d 2h",
            "As 2d 3h 4c 5s 9d 9h",
            "As Ks 9s 7s 5s 3d 2h",
            "As Ad Ah 9c 9s 3d 2h",
            "As Ad Ah Ac 9s 3d 2h",
            "5s 6s 7s 8s 9s Ad Ah",
            "10s Js Qs Ks As Ad Ah",
        ];
        for w in hands.windows(2) {
            assert!(eval(w[0]) < eval(w[1]), "{} !< {}", w[0], w[1]);
        }
    }

    #[test]
    fn tricky_cases() {
        // Kolo (A-5) je nejnižší postupka.
        assert!(eval("As 2d 3h 4c 5s") < eval("2d 3h 4c 5s 6d"));
        // Postupka nesmí „přetéct“ přes eso.
        assert!(eval("Qs Kd Ah 2c 3s").describe(Lang::Cs).starts_with("Vysoká"));
        // Dvě trojice dávají full house s vyšší trojicí nahoře.
        assert_eq!(eval("9s 9d 9h 4c 4s 4d 2h"), eval("9s 9d 9h 4c 4s"));
        // Tři páry: kicker je nejvyšší zbylá karta, i když je z třetího páru.
        assert_eq!(eval("As Ad Ks Kd Qs Qd 2h"), eval("As Ad Ks Kd Qs"));
        // Rozhoduje kicker.
        assert!(eval("As Ad Kh 7c 5s") > eval("Ah Ac Qh 7d 5d"));
        // Barva plus postupka v různých kartách není čistá postupka.
        assert_eq!(eval("5s 6s 7s 8s 9d Ks 2h").describe(Lang::Cs), "Barva");
        assert_eq!(eval("10h Jh Qh Kh Ah").describe(Lang::Cs), "Královská postupka");
    }

    #[test]
    fn detail_names_the_ranks() {
        let detail = |s| eval(s).detail(Lang::Cs);
        assert_eq!(detail("Qs Qd 9h 7c 5s 3d 2h"), "Pár dam");
        assert_eq!(detail("Qs Qd 10h 10c 5s 3d 2h"), "Dva páry: dámy a desítky");
        assert_eq!(detail("Qs Qd Qh 10c 10s 3d 2h"), "Full house: trojice dam a pár desítek");
        assert_eq!(detail("As 2d 3h 4c 5s 9d 9h"), "Postupka, nejvyšší pětka");
        assert_eq!(detail("As Ks 9s 7s 5s 3d 2h"), "Barva, nejvyšší eso");
        assert_eq!(detail("5s 6s 7s 8s 9s Ad Ah"), "Čistá postupka, nejvyšší devítka");
        assert_eq!(detail("10h Jh Qh Kh Ah"), "Královská postupka");
    }

    #[test]
    fn high_card_is_named_only_when_it_decides() {
        let among = |hands: &[&str]| -> Vec<String> {
            let all: Vec<Score> = hands.iter().map(|h| eval(h)).collect();
            all.iter().map(|s| s.among(&all).text(Lang::Cs)).collect()
        };
        assert_eq!(
            among(&["Qs Qd Kh 7c 5s", "Qh Qc Jh 7d 5d"]),
            ["Pár dam, vysoká karta král", "Pár dam, vysoká karta kluk"]
        );
        // První vysoká karta je společná, rozhodne až druhá.
        assert_eq!(
            among(&["Qs Qd Kh 9c 5s", "Qh Qc Kd 7d 5d"]),
            ["Pár dam, vysoká karta devítka", "Pár dam, vysoká karta sedma"]
        );
        // Každý rozdíl mezi třemi hráči je vidět.
        assert_eq!(
            among(&["Qs Qd Kh 9c 5s", "Qh Qc Kd 7d 5d", "Qs Qd Jh 9c 5s"]),
            [
                "Pár dam, vysoká karta král, devítka",
                "Pár dam, vysoká karta král, sedma",
                "Pár dam, vysoká karta kluk",
            ]
        );
        // Různé páry ani úplná shoda vysokou kartu nepotřebují.
        assert_eq!(among(&["Qs Qd Kh 7c 5s", "Jh Jc Kd 7d 5d"]), ["Pár dam", "Pár kluků"]);
        assert_eq!(among(&["Qs Qd Kh 7c 5s", "Qh Qc Kd 7d 5d"]), ["Pár dam", "Pár dam"]);
        assert_eq!(
            among(&["As Kd 9h 7c 5s", "Ah Qd 9d 7d 5d"]),
            ["Vysoká karta: eso, další král", "Vysoká karta: eso, další dáma"]
        );
    }

    #[test]
    fn english_descriptions() {
        let detail = |s| eval(s).detail(Lang::En);
        assert_eq!(detail("As Kd 9h 7c 5s"), "High card: ace");
        assert_eq!(detail("6s 6d 9h 7c 5s"), "Pair of sixes");
        assert_eq!(detail("Qs Qd 10h 10c 5s"), "Two pair: queens and tens");
        assert_eq!(detail("Qs Qd Qh 9c 5s"), "Three queens");
        assert_eq!(detail("As 2d 3h 4c 5s"), "Straight, five-high");
        assert_eq!(detail("As Ks 9s 7s 5s"), "Flush, ace-high");
        assert_eq!(detail("Qs Qd Qh 10c 10s"), "Full house: queens over tens");
        assert_eq!(detail("Qs Qd Qh Qc 10s"), "Four queens");
        assert_eq!(detail("5s 6s 7s 8s 9s"), "Straight flush, nine-high");
        assert_eq!(detail("10h Jh Qh Kh Ah"), "Royal flush");
        let (a, b) = (eval("Qs Qd Kh 7c 5s"), eval("Qh Qc Jh 7d 5d"));
        assert_eq!(a.among(&[a, b]).text(Lang::En), "Pair of queens, kicker king");
    }

    #[test]
    fn best_five_picks_the_combination() {
        let five = best_five(&cards("As 2d 3h 4c 5s Kd Kh"));
        assert_eq!(evaluate(&five).describe(Lang::Cs), "Postupka");
        assert_eq!(five.len(), 5);
    }
}
