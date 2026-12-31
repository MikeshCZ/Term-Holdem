//! Pravidla no-limit Texas Hold'emu. Nic tu neví o terminálu ani o čase.

use crate::cards::{Card, shuffled_deck};
use crate::eval::{Score, evaluate};
use rand::rngs::StdRng;

pub const HANDS_PER_LEVEL: u32 = 8;
/// Poslední úrovně jsou pro turnaje s nejvíc žetony, aby se nevlekly.
const LEVELS: [(u32, u32); 22] = [
    (10, 20),
    (15, 30),
    (25, 50),
    (50, 100),
    (75, 150),
    (100, 200),
    (150, 300),
    (200, 400),
    (300, 600),
    (500, 1000),
    (600, 1200),
    (800, 1600),
    (1000, 2000),
    (1500, 3000),
    (2000, 4000),
    (3000, 6000),
    (4000, 8000),
    (5000, 10_000),
    (6000, 12_000),
    (8000, 16_000),
    (10_000, 20_000),
    (15_000, 30_000),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Fold,
    CheckCall,
    /// Navýšit tak, aby celková sázka v tomto kole byla daná částka.
    RaiseTo(u32),
}

/// Co hráč naposledy udělal (pro zobrazení).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    Fold,
    Check,
    Call(u32),
    Bet(u32),
    Raise(u32),
    AllIn(u32),
}

pub struct Player {
    pub name: String,
    pub stack: u32,
    pub hole: Option<[Card; 2]>,
    pub folded: bool,
    /// Sázka v aktuálním kole.
    pub bet: u32,
    /// Celkem vloženo v této hře.
    pub committed: u32,
    pub acted: bool,
    pub label: Option<Label>,
    /// Odhad, jak velkou část rukou hráč podle svých akcí hraje (1 = cokoliv).
    /// Vychází jen z veřejných informací, používají ho AI soupeři.
    pub range: f32,
}

impl Player {
    pub fn in_hand(&self) -> bool {
        self.hole.is_some() && !self.folded
    }

    pub fn can_act(&self) -> bool {
        self.in_hand() && self.stack > 0
    }

    pub fn is_out(&self) -> bool {
        self.hole.is_none() && self.stack == 0
    }

    fn pay(&mut self, amount: u32) {
        let amount = amount.min(self.stack);
        self.stack -= amount;
        self.bet += amount;
        self.committed += amount;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Legal {
    pub to_call: u32,
    pub can_raise: bool,
    pub min_to: u32,
    pub max_to: u32,
}

#[derive(Clone, Debug)]
pub struct Win {
    pub player: usize,
    pub amount: u32,
    /// `None`, když všichni ostatní složili.
    pub score: Option<Score>,
}

pub struct Game {
    pub players: Vec<Player>,
    pub board: Vec<Card>,
    pub street: Street,
    pub button: usize,
    pub small_blind_seat: usize,
    pub big_blind_seat: usize,
    pub to_act: Option<usize>,
    pub current_bet: u32,
    pub min_raise: u32,
    /// Počet navýšení v aktuálním kole.
    pub raises: u32,
    /// Žetony už stažené doprostřed stolu.
    pub pot: u32,
    pub small_blind: u32,
    pub big_blind: u32,
    pub hand_no: u32,
    pub wins: Vec<Win>,
    deck: Vec<Card>,
}

impl Game {
    pub fn new(names: &[&str], stack: u32, button: usize) -> Self {
        Game {
            players: names
                .iter()
                .map(|n| Player {
                    name: n.to_string(),
                    stack,
                    hole: None,
                    folded: false,
                    bet: 0,
                    committed: 0,
                    acted: false,
                    label: None,
                    range: 1.0,
                })
                .collect(),
            board: Vec::new(),
            street: Street::Preflop,
            button,
            small_blind_seat: 0,
            big_blind_seat: 0,
            to_act: None,
            current_bet: 0,
            min_raise: 0,
            raises: 0,
            pot: 0,
            small_blind: LEVELS[0].0,
            big_blind: LEVELS[0].1,
            hand_no: 0,
            wins: Vec::new(),
            deck: Vec::new(),
        }
    }

    pub fn alive(&self) -> usize {
        self.players.iter().filter(|p| p.stack > 0).count()
    }

    pub fn live_count(&self) -> usize {
        self.players.iter().filter(|p| p.in_hand()).count()
    }

    /// Pot včetně sázek, které ještě leží před hráči.
    pub fn total_pot(&self) -> u32 {
        self.pot + self.players.iter().map(|p| p.bet).sum::<u32>()
    }

    fn next_seat(&self, from: usize, pred: impl Fn(usize) -> bool) -> Option<usize> {
        let n = self.players.len();
        (1..=n).map(|k| (from + k) % n).find(|&i| pred(i))
    }

    pub fn start_hand(&mut self, rng: &mut StdRng) {
        assert!(self.alive() >= 2, "ke hře jsou potřeba aspoň dva hráči");
        let level = (self.hand_no / HANDS_PER_LEVEL) as usize;
        (self.small_blind, self.big_blind) = LEVELS[level.min(LEVELS.len() - 1)];
        self.hand_no += 1;
        self.deck = shuffled_deck(rng);
        self.board.clear();
        self.wins.clear();
        self.pot = 0;
        self.street = Street::Preflop;

        for p in &mut self.players {
            p.hole = None;
            p.folded = false;
            p.bet = 0;
            p.committed = 0;
            p.acted = false;
            p.label = None;
            p.range = 1.0;
        }

        let next = |g: &Game, from| g.next_seat(from, |i| g.players[i].stack > 0).unwrap();
        self.button = next(self, self.button);
        // Ve dvou je malý blind na dealerovi.
        self.small_blind_seat = if self.alive() == 2 {
            self.button
        } else {
            next(self, self.button)
        };
        self.big_blind_seat = next(self, self.small_blind_seat);

        for i in 0..self.players.len() {
            if self.players[i].stack > 0 {
                self.players[i].hole = Some([self.draw(), self.draw()]);
            }
        }
        self.players[self.small_blind_seat].pay(self.small_blind);
        self.players[self.big_blind_seat].pay(self.big_blind);

        self.current_bet = self.big_blind;
        self.min_raise = self.big_blind;
        self.raises = 0;
        self.to_act = self.next_to_act(self.big_blind_seat);
    }

    fn draw(&mut self) -> Card {
        self.deck.pop().expect("balíček nemůže dojít")
    }

    fn needs_act(&self, i: usize) -> bool {
        let p = &self.players[i];
        let others = || {
            let it = self.players.iter().enumerate();
            it.filter(move |(j, o)| *j != i && o.in_hand()).map(|(_, o)| o)
        };
        if !p.can_act() {
            false
        } else if p.bet < self.current_bet {
            others().any(|o| o.stack > 0 || o.bet > p.bet)
        } else {
            !p.acted && others().any(|o| o.stack > 0)
        }
    }

    fn next_to_act(&self, from: usize) -> Option<usize> {
        if self.live_count() < 2 {
            return None;
        }
        self.next_seat(from, |i| self.needs_act(i))
    }

    /// Možnosti hráče na tahu.
    pub fn legal(&self, i: usize) -> Legal {
        let p = &self.players[i];
        let owed = self.current_bet.saturating_sub(p.bet);
        let max_to = p.bet + p.stack;
        let someone_can_answer = (0..self.players.len())
            .any(|j| j != i && self.players[j].can_act());
        Legal {
            to_call: owed.min(p.stack),
            // Neúplné all-in navýšení neotevírá sázení tomu, kdo už jednal.
            can_raise: max_to > self.current_bet
                && someone_can_answer
                && (!p.acted || owed >= self.min_raise),
            min_to: (self.current_bet + self.min_raise).min(max_to),
            max_to,
        }
    }

    pub fn apply(&mut self, action: Action) -> Label {
        let i = self.to_act.expect("nikdo není na tahu");
        let legal = self.legal(i);
        let action = match action {
            Action::RaiseTo(_) if !legal.can_raise => Action::CheckCall,
            a => a,
        };
        let preflop = self.street == Street::Preflop;
        let p = &mut self.players[i];
        p.acted = true;
        let label = match action {
            Action::Fold => {
                p.folded = true;
                Label::Fold
            }
            Action::CheckCall => {
                p.pay(legal.to_call);
                if legal.to_call == 0 {
                    Label::Check
                } else {
                    p.range = if preflop { p.range.min(0.5) } else { p.range * 0.85 };
                    if p.stack == 0 {
                        Label::AllIn(p.bet)
                    } else {
                        Label::Call(legal.to_call)
                    }
                }
            }
            Action::RaiseTo(to) => {
                let to = to.clamp(legal.min_to, legal.max_to);
                p.pay(to - p.bet);
                p.range = match (preflop, self.raises) {
                    (true, 0) => p.range.min(0.3),
                    (true, _) => p.range.min(0.12),
                    (false, _) => p.range * 0.7,
                };
                let opening = self.current_bet == 0;
                self.min_raise = self.min_raise.max(to - self.current_bet);
                self.current_bet = to;
                self.raises += 1;
                if p.stack == 0 {
                    Label::AllIn(to)
                } else if opening {
                    Label::Bet(to)
                } else {
                    Label::Raise(to)
                }
            }
        };
        p.range = p.range.max(0.06);
        p.label = Some(label);
        self.to_act = self.next_to_act(i);
        label
    }

    /// Kdo má před sebou žetony a kolik.
    pub fn bets(&self) -> Vec<(usize, u32)> {
        let all = self.players.iter().enumerate();
        all.filter(|(_, p)| p.bet > 0).map(|(i, p)| (i, p.bet)).collect()
    }

    /// Stáhne sázky do potu; nedorovnanou část vrátí tomu, kdo ji vsadil.
    pub fn collect(&mut self) {
        let mut bets: Vec<(u32, usize)> =
            self.players.iter().enumerate().map(|(i, p)| (p.bet, i)).collect();
        bets.sort_unstable_by(|a, b| b.cmp(a));
        let (top, who) = bets[0];
        let excess = top - bets[1].0;
        let p = &mut self.players[who];
        p.bet -= excess;
        p.committed -= excess;
        p.stack += excess;
        for p in &mut self.players {
            self.pot += p.bet;
            p.bet = 0;
        }
    }

    /// Vyloží karty další ulice a otevře nové kolo sázek.
    pub fn next_street(&mut self) {
        let (street, n) = match self.street {
            Street::Preflop => (Street::Flop, 3),
            Street::Flop => (Street::Turn, 1),
            Street::Turn => (Street::River, 1),
            Street::River => panic!("po riveru už žádná ulice není"),
        };
        self.street = street;
        for _ in 0..n {
            let c = self.draw();
            self.board.push(c);
        }
        for p in &mut self.players {
            p.acted = false;
            if p.can_act() {
                p.label = None;
            }
        }
        self.current_bet = 0;
        self.min_raise = self.big_blind;
        self.raises = 0;
        self.to_act = self.next_to_act(self.button);
    }

    pub fn score(&self, i: usize) -> Option<Score> {
        let hole = self.players[i].hole?;
        let mut cards = self.board.clone();
        cards.extend(hole);
        Some(evaluate(&cards))
    }

    /// Hlavní a vedlejší poty: (částka, kdo o ni hraje).
    fn pots(&self) -> Vec<(u32, Vec<usize>)> {
        let mut levels: Vec<u32> = self
            .players
            .iter()
            .filter(|p| p.in_hand())
            .map(|p| p.committed)
            .collect();
        levels.sort_unstable();
        levels.dedup();
        let mut pots = Vec::new();
        let mut prev = 0;
        for (k, &level) in levels.iter().enumerate() {
            // Do posledního potu patří i případný přebytek od složených hráčů.
            let cap = if k + 1 == levels.len() { u32::MAX } else { level };
            let amount = self
                .players
                .iter()
                .map(|p| p.committed.min(cap).saturating_sub(prev))
                .sum();
            let eligible = (0..self.players.len())
                .filter(|&i| self.players[i].in_hand() && self.players[i].committed >= level)
                .collect();
            pots.push((amount, eligible));
            prev = level;
        }
        pots
    }

    /// Rozdělí pot vítězům a výsledek uloží do `wins`.
    pub fn settle(&mut self) {
        let contested = self.live_count() > 1;
        let n = self.players.len();
        let mut won = vec![0u32; n];
        for (amount, eligible) in self.pots() {
            let best = eligible.iter().filter_map(|&i| self.score(i)).max();
            let mut winners: Vec<usize> = eligible
                .into_iter()
                .filter(|&i| !contested || self.score(i) == best)
                .collect();
            // Nedělitelné žetony dostávají hráči nejblíž nalevo od dealera.
            winners.sort_by_key(|&i| (i + n - self.button - 1) % n);
            let share = amount / winners.len() as u32;
            let odd = amount as usize % winners.len();
            for (k, &w) in winners.iter().enumerate() {
                won[w] += share + (k < odd) as u32;
            }
        }
        self.wins = (0..n)
            .filter(|&i| won[i] > 0)
            .map(|i| Win {
                player: i,
                amount: won[i],
                score: if contested { self.score(i) } else { None },
            })
            .collect();
        for w in &self.wins {
            self.players[w.player].stack += w.amount;
        }
        self.pot = 0;
    }

    /// 0 = mluví první, 1 = mluví poslední (na dealerovi).
    pub fn position(&self, i: usize) -> f32 {
        let n = self.players.len();
        let dist = |j: usize| (j + n - self.button - 1) % n;
        let live: Vec<usize> = (0..n).filter(|&j| self.players[j].in_hand()).collect();
        let before = live.iter().filter(|&&j| dist(j) < dist(i)).count();
        before as f32 / (live.len().max(2) - 1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::tests::cards;
    use rand::SeedableRng;

    fn game(stacks: &[u32]) -> Game {
        let names = vec!["x"; stacks.len()];
        let mut g = Game::new(&names, 0, stacks.len() - 1);
        for (p, s) in g.players.iter_mut().zip(stacks) {
            p.stack = *s;
        }
        g.start_hand(&mut StdRng::seed_from_u64(1)); // dealer = 0
        g
    }

    fn rig(g: &mut Game, holes: &[&str], board: &str) {
        for (p, h) in g.players.iter_mut().zip(holes) {
            let c = cards(h);
            p.hole = Some([c[0], c[1]]);
        }
        g.board = cards(board);
    }

    #[test]
    fn blinds_and_order() {
        let g = game(&[1000; 4]);
        assert_eq!((g.button, g.small_blind_seat, g.big_blind_seat), (0, 1, 2));
        assert_eq!(g.to_act, Some(3));
        assert_eq!(g.total_pot(), 30);

        // Ve dvou má dealer malý blind a před flopem mluví první.
        let g = game(&[1000; 2]);
        assert_eq!((g.button, g.small_blind_seat, g.to_act), (0, 0, Some(0)));
    }

    #[test]
    fn blinds_keep_going_up() {
        for pair in LEVELS.windows(2) {
            assert!(pair[0].0 < pair[1].0 && pair[1].0 <= pair[0].0 * 2, "{pair:?}");
        }
        assert!(LEVELS.iter().all(|(sb, bb)| sb * 2 == *bb));
        let mut g = game(&[100_000; 3]);
        g.hand_no = 10 * HANDS_PER_LEVEL;
        g.start_hand(&mut StdRng::seed_from_u64(1));
        assert_eq!((g.small_blind, g.big_blind), (600, 1200));
        g.hand_no = 1000;
        g.start_hand(&mut StdRng::seed_from_u64(1));
        assert_eq!((g.small_blind, g.big_blind), (15_000, 30_000));
    }

    #[test]
    fn big_blind_gets_an_option() {
        let mut g = game(&[1000; 3]);
        g.apply(Action::CheckCall);
        g.apply(Action::CheckCall);
        assert_eq!(g.to_act, Some(2));
        assert!(g.legal(2).can_raise);
        assert_eq!(g.apply(Action::CheckCall), Label::Check);
        assert_eq!(g.to_act, None);
        g.collect();
        g.next_street();
        assert_eq!(g.to_act, Some(1)); // po flopu začíná hráč nalevo od dealera
    }

    #[test]
    fn short_all_in_does_not_reopen_betting() {
        let mut g = game(&[1000, 1000, 150]);
        g.apply(Action::RaiseTo(100)); // 0
        g.apply(Action::CheckCall); // 1
        g.apply(Action::RaiseTo(150)); // 2: all-in, navýšení jen o 50
        assert_eq!(g.to_act, Some(0));
        let l = g.legal(0);
        assert_eq!(l.to_call, 50);
        assert!(!l.can_raise);
    }

    #[test]
    fn side_pots() {
        let mut g = game(&[100, 300, 1000, 1000]);
        while g.to_act.is_some() {
            g.apply(Action::RaiseTo(u32::MAX));
        }
        g.collect();
        assert_eq!(g.pot, 100 + 300 + 2000);
        rig(&mut g, &["As Ad", "Ks Kd", "Qs Qd", "Js Jd"], "2c 3c 7h 8h 9s");
        g.settle();
        let stacks: Vec<u32> = g.players.iter().map(|p| p.stack).collect();
        assert_eq!(stacks, [400, 600, 1400, 0]);
    }

    #[test]
    fn split_pot_and_uncalled_bet() {
        let mut g = game(&[1000, 200]);
        g.apply(Action::RaiseTo(1000));
        g.apply(Action::CheckCall);
        g.collect();
        assert_eq!((g.pot, g.players[0].stack), (400, 800)); // 800 se vrátilo
        rig(&mut g, &["As Kd", "Ah Kc"], "2c 3c 7h 8h 9s");
        g.settle();
        assert_eq!((g.players[0].stack, g.players[1].stack), (1000, 200));
    }

    #[test]
    fn everyone_folds() {
        let mut g = game(&[1000; 3]);
        g.apply(Action::Fold);
        g.apply(Action::Fold);
        assert_eq!(g.to_act, None);
        g.collect();
        g.settle();
        assert_eq!(g.wins.len(), 1);
        assert_eq!(g.players[2].stack, 1010);
    }
}
