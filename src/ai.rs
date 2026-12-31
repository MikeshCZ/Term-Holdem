//! Počítačoví soupeři.
//!
//! AI dostává jen `View` – vlastní karty a to, co je vidět na stole. Do cizích
//! karet ani do balíčku se nemá jak podívat.

use crate::cards::Card;
use crate::eval::evaluate;
use crate::game::{Action, Game, Legal};
use crate::lang::Text;
use rand::RngExt;
use rand::rngs::StdRng;
use std::sync::OnceLock;

/// Povaha hráče; všechno 0..1.
pub struct Style {
    /// Kolik rukou hraje.
    pub loose: f32,
    /// Jak rád sází a navyšuje místo dorovnávání.
    pub aggression: f32,
    pub bluff: f32,
    /// Jak nerad skládá.
    pub sticky: f32,
    /// Jak často se silnou rukou jen číhá.
    pub trap: f32,
}

pub enum Mood {
    Raise,
    Fold,
    Win,
    Lose,
}

pub struct Character {
    pub name: Text,
    pub bio: Text,
    pub color: (u8, u8, u8),
    pub style: Style,
    raise: [Text; 3],
    fold: [Text; 3],
    win: [Text; 3],
    lose: [Text; 3],
}

impl Character {
    pub fn line(&self, mood: Mood, rng: &mut StdRng) -> Text {
        let lines = match mood {
            Mood::Raise => &self.raise,
            Mood::Fold => &self.fold,
            Mood::Win => &self.win,
            Mood::Lose => &self.lose,
        };
        lines[rng.random_range(0..lines.len())]
    }
}

/// Hlášky se kreslí do rámečku hráče, musí mít nejvýš 19 znaků.
pub const CHARACTERS: [Character; 5] = [
    Character {
        name: ("Marie", "Marie"),
        bio: ("opatrná babička, sází jen s trumfy", "careful granny, bets only the goods"),
        color: (240, 150, 190),
        style: Style { loose: 0.17, aggression: 0.4, bluff: 0.04, sticky: 0.35, trap: 0.3 },
        raise: [
            ("Tak já si přisadím", "I'll bet a little"),
            ("Pozor, zlatíčko", "Careful, sweetie"),
            ("Tohle se mi líbí", "Oh, I like this"),
        ],
        fold: [
            ("To není nic pro mě", "Not for me, dear"),
            ("Radši počkám", "I'd rather wait"),
            ("Jdu uvařit čaj", "Off to make tea"),
        ],
        win: [
            ("Na vnoučata!", "For the grandkids!"),
            ("Děkuji, děti", "Thank you, kids"),
            ("Štěstí přeje babám", "Granny's lucky day"),
        ],
        lose: [
            ("No to snad ne", "Oh, come on now"),
            ("Ty jeden lumpe", "You little rascal"),
            ("Za mých časů...", "Back in my day..."),
        ],
    },
    Character {
        name: ("Karel", "Karel"),
        bio: ("notorický blafař, bojí se ho i zeď", "notorious bluffer, scares the walls"),
        color: (250, 120, 90),
        style: Style { loose: 0.46, aggression: 0.85, bluff: 0.38, sticky: 0.45, trap: 0.05 },
        raise: [
            ("Bojíš se?", "Scared yet?"),
            ("Přihoď, nebo zdrhej", "Pay up or run"),
            ("Mám to v kapse", "It's in the bag"),
        ],
        fold: [
            ("Nuda", "Boring"),
            ("Tentokrát máš klid", "You got lucky"),
            ("Stejně jsem blafl", "I was bluffing"),
        ],
        win: [
            ("Kdo je tu král?", "Who's the king?"),
            ("Hahaha!", "Hahaha!"),
            ("Čistej blaf!", "Pure bluff!"),
        ],
        lose: [
            ("Podvod!", "Cheater!"),
            ("To není možný", "No way!"),
            ("Chci odvetu!", "I want a rematch!"),
        ],
    },
    Character {
        name: ("Docent", "Prof"),
        bio: ("počítá pravděpodobnosti i ve spánku", "computes odds even while asleep"),
        color: (120, 190, 250),
        style: Style { loose: 0.24, aggression: 0.68, bluff: 0.14, sticky: 0.2, trap: 0.15 },
        raise: [
            ("Statisticky správně", "Statistically sound"),
            ("Kladná hodnota", "Positive value"),
            ("Q.E.D.", "Q.E.D."),
        ],
        fold: [
            ("Nevýhodné kurzy", "Unfavourable odds"),
            ("Záporná hodnota", "Negative value"),
            ("Nemá to smysl", "It makes no sense"),
        ],
        win: [
            ("Dle očekávání", "As expected"),
            ("Matematika vítězí", "Maths prevails"),
            ("Triviální", "Trivial"),
        ],
        lose: [
            ("Pouhá odchylka", "A mere deviation"),
            ("Dvě procenta!", "Two percent!"),
            ("Zajímavý vzorek", "Curious sample"),
        ],
    },
    Character {
        name: ("Joe", "Joe"),
        bio: ("kovboj, chce vidět každý flop", "cowboy, wants to see every flop"),
        color: (245, 190, 90),
        style: Style { loose: 0.5, aggression: 0.35, bluff: 0.12, sticky: 0.85, trap: 0.2 },
        raise: [
            ("Jíhá!", "Yeehaw!"),
            ("Tasím, parťáku", "Draw, partner"),
            ("Přilejem do ohně", "Fuel to the fire"),
        ],
        fold: [
            ("Kůň mi utíká", "My horse is loose"),
            ("Dneska ne, šerife", "Not today, sheriff"),
            ("Zahazuju", "I'm out"),
        ],
        win: [
            ("Zlatá žíla!", "Gold rush!"),
            ("Whisky pro všechny", "Whisky for all"),
            ("Jako za starejch", "Like the old days"),
        ],
        lose: [
            ("U všech kojotů!", "Darn coyotes!"),
            ("To bolelo", "That one hurt"),
            ("Rychlá ruka...", "Quick hand..."),
        ],
    },
    Character {
        name: ("R-7", "R-7"),
        bio: ("robot s vyváženou strategií", "robot with a balanced strategy"),
        color: (130, 235, 190),
        style: Style { loose: 0.3, aggression: 0.6, bluff: 0.22, sticky: 0.3, trap: 0.25 },
        raise: [
            ("ZVYŠUJI_SÁZKU", "RAISING_BET"),
            ("BLAF=NEPRAVDA", "BLUFF=FALSE"),
            ("VÝPOČET HOTOV", "COMPUTATION DONE"),
        ],
        fold: [
            ("CHYBA 404: KARTY", "ERROR 404: CARDS"),
            ("ÚSPORNÝ REŽIM", "POWER SAVING MODE"),
            ("UKONČUJI PROCES", "KILLING PROCESS"),
        ],
        win: [
            ("PÍP PÍP PÍP", "BEEP BEEP BEEP"),
            ("ŽETONY PŘIJATY", "CHIPS ACCEPTED"),
            ("LIDÉ: PORAŽENI", "HUMANS: DEFEATED"),
        ],
        lose: [
            ("SEGFAULT", "SEGFAULT"),
            ("NEOČEKÁVANÝ STAV", "UNEXPECTED STATE"),
            ("RESTARTUJI...", "REBOOTING..."),
        ],
    },
];

pub struct View {
    pub hole: [Card; 2],
    pub board: Vec<Card>,
    pub pot: u32,
    pub legal: Legal,
    pub my_bet: u32,
    pub stack: u32,
    pub current_bet: u32,
    pub big_blind: u32,
    pub raises: u32,
    pub position: f32,
    /// Odhad rozsahu rukou každého soupeře, který je ještě ve hře.
    pub ranges: Vec<f32>,
}

impl View {
    pub fn new(g: &Game, i: usize) -> Option<View> {
        let p = &g.players[i];
        Some(View {
            hole: p.hole?,
            board: g.board.clone(),
            pot: g.total_pot(),
            legal: g.legal(i),
            my_bet: p.bet,
            stack: p.stack,
            current_bet: g.current_bet,
            big_blind: g.big_blind,
            raises: g.raises,
            position: g.position(i),
            ranges: g
                .players
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && o.in_hand())
                .map(|(_, o)| o.range)
                .collect(),
        })
    }

    pub fn equity(&self, iterations: u32, rng: &mut StdRng) -> f32 {
        equity(self.hole, &self.board, &self.ranges, iterations, rng)
    }

    /// Jakou část potu tvoří dorovnání = kolik procent výher stačí.
    pub fn pot_odds(&self) -> f32 {
        let call = self.legal.to_call as f32;
        call / (self.pot as f32 + call).max(1.0)
    }
}

/// Pořadí startovní ruky: 0 = esa, 1 = nejhorší.
pub fn percentile(hole: [Card; 2]) -> f32 {
    static TABLE: OnceLock<[[f32; 15]; 15]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        // [vyšší][nižší] = stejná barva, [nižší][vyšší] = různá barva, úhlopříčka = páry
        let mut classes = Vec::new();
        for a in 2..=14usize {
            for b in 2..=14usize {
                let combos = if a == b { 6 } else if a > b { 4 } else { 12 };
                classes.push((chen(a.max(b), a.min(b), a > b), combos, a, b));
            }
        }
        classes.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut table = [[0.0; 15]; 15];
        let mut seen = 0;
        for (_, combos, a, b) in classes {
            table[a][b] = seen as f32 / 1326.0;
            seen += combos;
        }
        table
    });
    let [a, b] = hole;
    let (hi, lo) = (a.rank.max(b.rank) as usize, a.rank.min(b.rank) as usize);
    if a.suit == b.suit { table[hi][lo] } else { table[lo][hi] }
}

/// Chenův vzorec, doplněný o jemné rozlišení remíz podle výšky karet.
fn chen(hi: usize, lo: usize, suited: bool) -> f32 {
    let base = match hi {
        14 => 10.0,
        13 => 8.0,
        12 => 7.0,
        11 => 6.0,
        r => r as f32 / 2.0,
    };
    let tiebreak = (hi * 15 + lo) as f32 / 1000.0;
    if hi == lo {
        return (base * 2.0).max(5.0) + tiebreak;
    }
    let gap = hi - lo - 1;
    let penalty = [0.0, 1.0, 2.0, 4.0].get(gap).copied().unwrap_or(5.0);
    let connector = if gap <= 1 && hi < 12 { 1.0 } else { 0.0 };
    base - penalty + connector + if suited { 2.0 } else { 0.0 } + tiebreak
}

/// Odhad podílu na potu metodou Monte Carlo proti soupeřům s danými rozsahy.
pub fn equity(
    hole: [Card; 2],
    board: &[Card],
    ranges: &[f32],
    iterations: u32,
    rng: &mut StdRng,
) -> f32 {
    let known = hole.iter().chain(board).fold(0u64, |m, c| m | 1 << c.index());
    let draw = |used: &mut u64, rng: &mut StdRng| loop {
        let i = rng.random_range(0..52usize);
        if *used >> i & 1 == 0 {
            *used |= 1 << i;
            return Card::from_index(i);
        }
    };
    let mut total = 0.0;
    let mut cards = [hole[0]; 7];
    for _ in 0..iterations {
        let mut used = known;
        let mut villains = [[hole[0]; 2]; 8];
        for (v, range) in villains.iter_mut().zip(ranges) {
            for attempt in 0..25 {
                let before = used;
                *v = [draw(&mut used, rng), draw(&mut used, rng)];
                if percentile(*v) <= *range || attempt == 24 {
                    break;
                }
                used = before;
            }
        }
        cards[..board.len()].copy_from_slice(board);
        for c in &mut cards[board.len()..5] {
            *c = draw(&mut used, rng);
        }
        cards[5..].copy_from_slice(&hole);
        let mine = evaluate(&cards);
        let mut ties = 1;
        let mut beaten = false;
        for v in &villains[..ranges.len()] {
            cards[5..].copy_from_slice(v);
            let theirs = evaluate(&cards);
            if theirs > mine {
                beaten = true;
                break;
            }
            ties += (theirs == mine) as u32;
        }
        if !beaten {
            total += 1.0 / ties as f32;
        }
    }
    total / iterations as f32
}

/// Blafovat navýšením má smysl jen tam, kde navýšit jde a nestojí to celý stack.
/// (Nemožné navýšení by se jinak změnilo v dorovnání s bezcennými kartami.)
fn can_bluff_raise(v: &View) -> bool {
    v.legal.can_raise && v.legal.to_call * 6 < v.stack
}

/// `tilt` 0..1 – rozhozený hráč hraje volněji a agresivněji.
pub fn decide(v: &View, s: &Style, tilt: f32, rng: &mut StdRng) -> Action {
    let action = if v.board.is_empty() {
        preflop(v, s, tilt, rng)
    } else {
        postflop(v, s, tilt, rng)
    };
    match action {
        // Zadarmo se neskládá.
        Action::Fold if v.legal.to_call == 0 => Action::CheckCall,
        Action::RaiseTo(_) if !v.legal.can_raise => Action::CheckCall,
        Action::RaiseTo(to) => {
            // Zaokrouhlit na hezké částky a nenechávat si směšný zbytek.
            let unit = (v.big_blind / 2).max(5);
            let to = (to / unit * unit).clamp(v.legal.min_to, v.legal.max_to);
            let nearly_all = v.legal.max_to as f32 * 0.7;
            Action::RaiseTo(if to as f32 > nearly_all { v.legal.max_to } else { to })
        }
        a => a,
    }
}

fn preflop(v: &View, s: &Style, tilt: f32, rng: &mut StdRng) -> Action {
    let mut chance = |p: f32| rng.random::<f32>() < p;
    let jitter = if chance(0.5) { 0.02 } else { -0.02 };
    let pct = percentile(v.hole) + jitter;
    let opponents = v.ranges.len() as f32;
    let bb = v.big_blind as f32;
    let shorthanded = 1.0 + 0.3 * (5.0 - opponents).max(0.0);
    let range = ((s.loose + tilt * 0.2) * (0.7 + 0.6 * v.position) * shorthanded).min(0.9);

    // S krátkým stackem jen all-in, nebo nic.
    if (v.stack + v.my_bet) as f32 <= bb * 8.0 {
        let push = if v.raises == 0 { range.max(0.25) } else { range * 0.6 };
        let committed = v.pot_odds() < 0.2 && pct < 0.7;
        return if pct < push {
            Action::RaiseTo(v.legal.max_to)
        } else if committed {
            Action::CheckCall
        } else {
            Action::Fold
        };
    }

    if v.raises == 0 {
        let limpers = (v.pot as f32 / bb - 1.5).max(0.0);
        let open = Action::RaiseTo((bb * (2.5 + limpers)) as u32);
        return if pct < range {
            let eager = if pct < range * 0.35 { 0.92 } else { s.aggression };
            if chance(eager) { open } else { Action::CheckCall }
        } else if chance(s.bluff * 0.25 * v.position) {
            open
        } else if pct < range * 1.6 && v.legal.to_call * 2 <= v.big_blind {
            Action::CheckCall
        } else {
            Action::Fold
        };
    }

    let mut cont = range * 0.75 * 0.5f32.powi(v.raises as i32 - 1);
    cont *= 1.4 - v.pot_odds() + s.sticky * 0.3;
    if v.legal.to_call as f32 > v.stack as f32 * 0.3 {
        cont *= 0.5;
    }
    let reraise = Action::RaiseTo(v.current_bet * 3);
    if pct < cont.max(0.02) * 0.25 && v.raises < 4 {
        if chance(1.0 - s.trap) { reraise } else { Action::CheckCall }
    } else if pct < cont.max(0.03) {
        Action::CheckCall
    } else if v.raises == 1 && can_bluff_raise(v) && chance(s.bluff * 0.12) {
        reraise
    } else {
        Action::Fold
    }
}

fn postflop(v: &View, s: &Style, tilt: f32, rng: &mut StdRng) -> Action {
    let eq = v.equity(600, rng) + rng.random_range(-0.03..0.03) + tilt * 0.05;
    let sizing = rng.random_range(0.0..0.3);
    let mut chance = |p: f32| rng.random::<f32>() < p;
    let opponents = v.ranges.len();
    // Přepočet na „jako bych hrál proti jednomu“, ať jdou prahy srovnávat.
    let strength = eq.clamp(0.0, 1.0).powf(1.0 / opponents.max(1) as f32);
    let pot = v.pot as f32;
    let river = v.board.len() == 5;
    let bluff_spot = [1.0, 1.0, 0.4, 0.1][opponents.min(3)];

    if v.legal.to_call == 0 {
        let bet = |fraction: f32| Action::RaiseTo((pot * fraction) as u32);
        if strength > 0.9 && !river && chance(s.trap) {
            return Action::CheckCall;
        }
        if strength > 0.64 - s.aggression * 0.08 && chance(0.5 + s.aggression * 0.5) {
            return bet(0.35 + sizing + (strength - 0.6).max(0.0));
        }
        if chance(s.bluff * 0.8 * bluff_spot) {
            return bet(0.45 + sizing);
        }
        return Action::CheckCall;
    }

    let raise = Action::RaiseTo(v.current_bet + ((pot + v.legal.to_call as f32) * (0.6 + sizing)) as u32);
    if strength > 0.84 - s.aggression * 0.06 && v.raises < 4 && chance(0.35 + s.aggression * 0.6) {
        return raise;
    }
    let mut need = v.pot_odds() + 0.05 - s.sticky * 0.1;
    if !river {
        need -= 0.03; // po dalších kartách se dá ještě něco vyhrát
    }
    if v.legal.to_call as f32 > v.stack as f32 * 0.4 {
        need += 0.06;
    }
    if eq > need {
        Action::CheckCall
    } else if v.raises == 1 && can_bluff_raise(v) && chance(s.bluff * 0.15 * bluff_spot) {
        raise
    } else {
        Action::Fold
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::eval::tests::cards;
    use crate::game::{Label, Street};
    use rand::SeedableRng;

    const START_STACK: u32 = 2000;

    fn hole(s: &str) -> [Card; 2] {
        let c = cards(s);
        [c[0], c[1]]
    }

    #[test]
    fn percentiles_make_sense() {
        assert_eq!(percentile(hole("As Ad")), 0.0);
        assert!(percentile(hole("As Ks")) < percentile(hole("As Kd")));
        assert!(percentile(hole("Ks Qs")) < 0.1);
        assert!(percentile(hole("7s 2d")) > 0.85);
    }

    #[test]
    fn equity_matches_known_values() {
        let mut rng = StdRng::seed_from_u64(3);
        let aces = equity(hole("As Ad"), &[], &[1.0], 20_000, &mut rng);
        assert!((aces - 0.852).abs() < 0.015, "{aces}");
        let nuts = equity(hole("As Ks"), &cards("Qs Js 10s 2d 3h"), &[1.0; 5], 500, &mut rng);
        assert_eq!(nuts, 1.0);
    }

    #[test]
    fn lines_fit_the_seat() {
        for c in &CHARACTERS {
            for lang in [Lang::Cs, Lang::En] {
                assert!(lang.of(c.name).chars().count() <= 6);
                assert!(lang.of(c.bio).chars().count() <= 37);
                for l in [c.raise, c.fold, c.win, c.lose].concat() {
                    let l = lang.of(l);
                    assert!(l.chars().count() <= 19, "{l}");
                }
            }
        }
    }

    #[test]
    fn trash_never_calls_a_huge_shove() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut g = Game::new(&["a", "b", "c"], START_STACK, 2);
        g.start_hand(&mut rng);
        g.apply(Action::RaiseTo(START_STACK));
        let i = g.to_act.unwrap();
        g.players[i].hole = Some(hole("6d 3c"));
        let v = View::new(&g, i).unwrap();
        for c in &CHARACTERS {
            for _ in 0..500 {
                assert_eq!(decide(&v, &c.style, 0.5, &mut rng), Action::Fold, "{}", c.name.0);
            }
        }
    }

    /// Odehraje celé turnaje AI proti AI: žetony se nesmí ztratit ani přibýt,
    /// hra musí skončit a povahy se musí v chování opravdu lišit.
    #[test]
    fn tournaments_finish_and_conserve_chips() {
        let mut played = [0u32; 5];
        let mut dealt = [0u32; 5];
        for seed in 0..60 {
            let mut rng = StdRng::seed_from_u64(seed);
            let names: Vec<&str> = CHARACTERS.iter().map(|c| c.name.0).collect();
            let mut g = Game::new(&names, START_STACK, seed as usize % 5);
            let total = START_STACK * 5;
            while g.alive() > 1 {
                assert!(g.hand_no < 2000, "turnaj {seed} nekončí");
                g.start_hand(&mut rng);
                let mut voluntary = [false; 5];
                for i in 0..5 {
                    dealt[i] += g.players[i].in_hand() as u32;
                }
                loop {
                    let mut steps = 0;
                    while let Some(i) = g.to_act {
                        steps += 1;
                        assert!(steps < 200);
                        let v = View::new(&g, i).unwrap();
                        let free = v.legal.to_call == 0;
                        let label = g.apply(decide(&v, &CHARACTERS[i].style, 0.0, &mut rng));
                        assert!(!(free && label == Label::Fold));
                        voluntary[i] |= g.street == Street::Preflop
                            && !matches!(label, Label::Fold | Label::Check);
                    }
                    g.collect();
                    if g.live_count() == 1 || g.street == Street::River {
                        break;
                    }
                    g.next_street();
                }
                g.settle();
                for i in 0..5 {
                    played[i] += voluntary[i] as u32;
                }
                assert_eq!(g.players.iter().map(|p| p.stack).sum::<u32>(), total);
            }
        }
        let vpip: Vec<f32> = (0..5).map(|i| played[i] as f32 / dealt[i] as f32).collect();
        println!("VPIP {vpip:?}");
        assert!(vpip[0] < vpip[2] && vpip[2] < vpip[1], "{vpip:?}");
    }
}
